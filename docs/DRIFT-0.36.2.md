# DRIFT 0.36.2: the app states what it
already knows, and the standing context
actually rides

Three changes, one theme: the app already
knows things it was making the model (or a
run) rediscover, and one thing it prepared
for every run was never sent at all.

1. A workspace snapshot, taken app-side
   with no model involved, states the
   workspace state in one line.
2. The explore card on the home surface
   stops before a run starts when the
   snapshot says the workspace is empty.
3. The snapshot line rides in every Code
   run's environment.
4. The standing-context fix: identity,
   environment, and the skills index were
   charged against the run's assembly
   budget but never put in the sent
   messages. They now ride as the run's
   lead system message. This is the
   release's under-the-hood headline.

## 1. The workspace snapshot

New module file core/25-tools-workspace/
src/snapshot.rs. The snapshot is app-side:
no model call, just a bounded walk of the
workspace folder rooted the way the tools
root it.

The walk returns a WorkspaceSnapshot with
these fields:

- exists: whether the workspace folder
  exists at all.
- file_count: files counted in the whole
  tree, nested files included. Folders are
  not counted.
- total_bytes: the sum of the counted
  files' sizes, in bytes.
- top_names: the top-level entry names,
  sorted, folders carrying a trailing
  slash, capped at the names cap.
- truncated: whether the walk stopped at
  its entry budget before it finished, so
  the counts are a floor, not the whole
  tree.
- more_names: whether the workspace holds
  more top-level entries than top_names
  shows, because the names cap cut the
  list.

The walk is bounded by two new named
settings in core/01-config:

- workspace_snapshot_max_entries = 5000:
  the entry budget, files and folders
  together. Hitting it sets truncated.
- workspace_snapshot_names_cap = 8: how
  many top-level names the snapshot
  carries.

Symlinked folders are never followed, so
the walk cannot leave the workspace
through a link, and an entry that cannot
be read is skipped, never a panic. A
missing folder returns the missing
snapshot: exists false, every count zero.

The shell reaches it as
Core.nativeWorkspaceSnapshotJson, which
returns a JSON object with the keys
"exists", "file_count", "total_bytes",
"names", and "line". The line is the
one-line plain-words statement of the
snapshot, shaped by snapshot_line:

- Zero files counted (an empty folder, or
  a missing one): "Workspace: empty, no
  files yet".
- One file: "Workspace: 1 file: only.txt".
- More: "Workspace: 3 files: a.txt,
  b.txt, sub/", folders carrying the
  trailing slash. A truncated walk puts a
  plus sign on the count, so the count
  prints with a plus. A names list cut by
  the cap ends with ", and more".

## 2. The explore-card stop

David's preflight rule: the app must state
state it already knows before a run
starts, not let the model rediscover it.
An explore run against an empty workspace
is the case in point: the run would spend
itself finding out the folder is empty.

The home surface names the explore card's
text as HomeSurface.EXPLORE_SUGGESTION
("Explore my workspace and summarize
it"). The suggestion path, and only the
suggestion path, flags the intent with
MainActivity.EXTRA_FROM_EXPLORE_CARD. In
MainActivity, when the flag is set, the
send is a Code send, and the snapshot says
zero files, the run never starts: no
AgentRunner.start, no RunStore record, no
Work summary card, no model call. The
thread gets the card text as the user
message and one assistant message,
EXPLORE_EMPTY_STOP, with this exact
wording:

"Your workspace is empty, so there is
nothing to explore yet. Files the model
builds for you live in this folder, and
nothing has been built here yet. To get
started, turn on Write in the Tools
screen, then ask for something to be
built here, like the landing page card.
Repositories are separate: the GitHub
tools work on your repos, not in this
folder."

The snapshot check fails open: any
failure in taking the snapshot means the
run proceeds as before. The stop is a
courtesy built on a fact the app holds,
never a gate that can wedge a send.

Scope note, stated plainly because it is
by design: the stop is card-only. Typed
text that happens to read the same as the
card is not the card and is never stopped.
Chat mode is untouched, because plain
chat has no agent run to stop.

## 3. The snapshot line in every Code
run's environment

AgentRunner.buildBeginJson appends the
snapshot line to the environment string
for Code runs. The line is charged
against the existing environment budget
by the assembly, like the rest of the
environment text; it is not free text
riding outside the budget. So every Code
run now opens with the model already told
what is in the workspace: the file count
and the top-level names, or that the
folder is empty.

## 4. The standing context now actually
rides

The defect, found by this release's own
proof (below): AgentSession::begin took
identity, environment, and skills_index
as assembly budget inputs only. The
assembly charged the run for all three,
and then begin never put any of them in
the sent messages. In agent runs the
model never received the standing
identity, the environment facts, or the
skills index, even though the run paid
for them.

Begin now inserts the three as the lead
system message of the run: the non-empty
parts joined by a blank line, in that
order (identity, environment, skills
index). A dedupe guard keeps a resumed
run from gaining a second copy, so the
lead message appears exactly once in the
run's messages. The run's trail records
what rode, with this line's wording,
naming only the parts actually sent:

"standing context rides as the lead
system message: identity, environment,
skills index (about N tokens)"

One existing test updated: the checkpoint
message count went from 1 to 2, because
the checkpoint now carries the lead
message. Four new session tests pin the
shape: the lead message is present, its
parts are the three inputs joined as
described, a resumed run does not
duplicate it, and the trail line names
only the parts sent.

The consequence, named plainly: the
standing identity (including its rules)
and the skills index now actually reach
the model in agent runs for the first
time. Every agent run before this build
ran without them, whatever the budget
said. The plain Chat path was not audited
in this build; nothing here claims
anything about what plain chat sends.

## Gates

- cargo test --workspace: 1049 passed, 0
  failed (1038 at 0.36.1, plus the
  snapshot tests and the four session
  tests).
- cargo clippy --workspace --all-targets:
  no code warnings.
- cargo fmt --check: clean.
- readelf sweep of the finished APK:
  clean.
- No-secret grep over the diff: clean.
- Signer: SHA-256 begins 175b1863,
  unchanged.

## Proof

Emulator proof against the local stub
door, captures in
~/workspace/phone-agent-rust/app-captures/
captures/.

First run, captures 225 to 230. Drive 1
(empty workspace, explore card) passed:
the stop fired and the stub's POST count
was unchanged, so no model call was made.
Drives 2 and 3 failed: no "Workspace:"
text reached the stub at all. That failure
is what exposed item 4. A side note on
the rig itself: the stub originally
truncated logged request bodies at 800
bytes, which would have hidden the lead
system message even once it rode; the
proof crew patched the server-side stub
copy to log full bodies, with the original
backed up as stub8911.py.bak-0362. That
patched stub is still the running rig.

After the fix, re-run captures 231 to
236. Drive 1 passed again: the stub's
full-body count was 2 before and 2 after,
so the explore card on an empty workspace
still made no model call. Drive 2 (the
workspace seeded with index.html and
notes.md) passed: the request's lead
system message carried "Workspace: 2
files: index.html, notes.md" between the
identity text and the skills index, which
is items 3 and 4 visible in one message.
Drive 3 (a typed request, empty
workspace) passed with "Workspace: empty,
no files yet" in the same place, and, per
the scope note, the typed request was not
stopped. The coordinator viewed captures
231 and 232 personally.

## Honest gaps

- Emulator and stub proof only. David's
  phone is the closing proof.
- The plain Chat path was not audited in
  this build (see item 4). What standing
  context plain chat sends is an open
  question, not a settled one.
- The patched stub (full-body logging) is
  still the running rig on the server.
  The original sits beside it as
  stub8911.py.bak-0362.
- The snapshot line informs the model; it
  does not fence it. A model that still
  chooses to Glob after being told the
  folder is empty is making an informed
  choice, and no machinery in this build
  stops it. The stop in item 2 belongs to
  the app and the card, not to the model.

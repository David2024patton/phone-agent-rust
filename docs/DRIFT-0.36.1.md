# DRIFT 0.36.1: three fixes in the tool card
and run record surfaces

A narrow fix release. The 0.36.0 emulator
proof (its handoff is recorded as the
addendum in DRIFT-0.36.0.md) found three
defects in how tool calls are written into
result text, recorded in the run ledger, and
handed back out to the group sheet. Each fix
sits at the layer that owns the defect.
Nothing else changes: no new tools, no new
settings, no behavior change beyond the
three corrections.

## Fix 1: result paths print workspace
relative again

Glob, Read, Write, and Edit compose their
result text with relative_display in
core/25-tools-workspace/src/paths.rs, which
is supposed to print the workspace relative
path. It stripped the configured root off
the front of the path and, when the strip
missed, rebuilt the string from the path's
name components only. The strip missed on
every device call: resolve_in_workspace
builds the paths it returns on the
CANONICAL root, while the configured root
is the same folder spelled the way Android
hands it out (/data/data/<pkg>/...), and
canonicalize resolves that spelling to
/data/user/0/<pkg>/... . With the strip
missed, the fallback dropped the root
component, and results printed
data/data/net.itak.phoneagent/files/
workspace/alpha.txt: the absolute path with
its leading slash gone, reading as a
doubled prefix.

relative_display now tries the strip
against the root as given and against the
canonical root, so a path under either form
prints workspace relative. A path under
neither prints as given, the full path with
its leading slash intact, instead of the
mangled rebuild. Two tests pin the shapes:
one builds the device pairing on the host
(a symlinked root against canonical built
paths) and one pins the outside path
printing as given. Bash result text is the
command's own output and never passed
through this function; its paths are the
shell's, unchanged.

## Fix 2: one executed call, one ledger
event

In 0.36.0's Drive 1, the single Bash call
the user allowed was recorded in runs.json
twice, identical, both allowed_once, and
the UI received the event twice, so the
thread showed Bash both in the grouped
strip and as a full card while the group
count said Bash 1. The session layer emits
each tool event delta exactly once (out()
advances tool_events_sent, and the new
session test below pins that the deltas
across a parked and allowed run are
disjoint and complete). The duplication
was in the Java runner's application of an
action: every command method in
AgentRunner (pause, resume, stop,
approvePlan, rejectPlan, answerToolAsk)
calls onActionPrelude on its answer, and
when the answer is drivable the same
JSONObject is also stored in
injectedAction, so AgentDriver called
onActionPrelude on it a second time when
driving it. onActionPrelude is what
appends the action's tool_events to the
run record and fires them to the UI, so a
call that parked and was answered (the
Bash shape) landed twice, while calls that
never parked rode driver-only actions and
landed once.

onActionPrelude now applies each action
object's prelude exactly once: a field
holds the last action object applied, and
the guard at the top of the method returns
when the same object arrives again. The
check and set are one step under the
runner lock, because the command call runs
on the UI thread and the driver call on
the driver thread. The command methods
keep their own prelude calls, which
non-injected answers (pause, stop) rely
on. The fix is at the recording layer, so
it covers every tool family that shares
the path, not just the workspace tools.

The recording-layer pin is the session
test emitted_tool_event_deltas_never_
repeat_a_call in core/07-agent-loop: a
read-only call and a world-acting call in
one batch, the second parked and allowed,
and the assertion that the tool_events
arrays of every action the shell receives
(the report answer, the decision answer,
the finished answer) together hold exactly
one event per call, with no two events
equal.

## Fix 3: a folded group opens its own
records

RunRender.toolRows handed each group its
events through one positional cursor: for
each group it consumed events while the
event name matched the group name and
stopped at the first mismatch, never
advancing past it. In Drive 2 the ledger
held [Write, Write, Read] (the duplicated
Write of fix 2) against groups
[Write 1, Read 1]; the Write group took
the first event, the Read group met the
second Write, stopped with nothing, and
rendered as a folded "Read x1" card whose
sheet said "No call records were kept for
this group," while the Read record sat in
the ledger the whole time.

The lookup is per name now: the events
are indexed by name in order before the
group loop, and each group draws up to
its count from its own name's list, with
a per-name taken counter so repeated
groups of one name still consume
successive calls in order. A group opens
the records of the calls it folds even
when the ledger order and the group order
disagree, and a stray event of another
name can no longer starve a later group.
The rendering decisions are unchanged:
more than one drawn event folds into a
group card, a single drawn event renders
as its own card, and the no-groups path
renders one card per event as before.

## Gates

- cargo test --workspace: 1038 passed, 0
  failed (1035 at 0.36.0, plus the two
  relative_display tests and the session
  delta test).
- cargo clippy --workspace --all-targets:
  no code warnings (the per-crate manifest
  lint-inheritance notes predate this
  build).
- cargo fmt --check: clean.
- readelf sweep of the finished APK: six
  libraries (libggml-base, libggml-cpu,
  libggml, libllama, libmtmd,
  libphoneagent); NEEDED entries are
  sibling libraries and libc, libm, libdl
  only.
- Signer: SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- No-secret grep over the diff: no
  matches.
- APK: 103,933,930 bytes, 923,670 bytes
  under the 104,857,600 limit. (The byte
  count matches 0.36.0's exactly; the
  library and dex inside differ, verified
  by checksum and by the new field name
  present in the dex.)

## Emulator proof

Driven on the ubuntu-server emulator against
the local stub door, captures 215 to 224.

Drive A (215 to 220): the workspace Write
and Bash toggles on (215), the Bash ask
approved (216), the run finished (217), the
Glob result printing workspace relative
names (218), and the thread holding exactly
one Bash card, its sheet showing the
allowed-once record with the ls result
(219), under the closing work summary
(220). The single Bash card is the visible
half of fix 2; the recording half is the
session test above, which pins that the
deltas the shell receives hold exactly one
event per call.

Drive B (221 to 224): a Write approved
(221), the run finished (222), the Write
card reading "Wrote 71 bytes to hello.txt"
in the short path form of fix 1 (223), and
the Read sheet open with the Read record
inside it, its input and result matching
what was written (224): fix 3 on screen,
where 0.36.0's Drive 2 showed the empty
sheet.

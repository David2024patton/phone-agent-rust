# DRIFT 0.36.0: the workspace tool family, and the
release profile size fix

Two things ship in this build. One, a new tool
family gives the model hands inside a workspace
folder: Glob, Read, Write, Edit, and Bash, rooted
in the app's own files, fenced by the approvals
ladder, plus an honesty rule for tool calls a
model only announces as text. Two, the release
had a size problem (the finished APK was over
the update feed limit) and the fix for it is a
Cargo profile change, recorded below with its
before and after numbers.

## The workspace root choice

The root is the folder named `workspace` under
the app's files dir (on a device,
/data/data/net.itak.phoneagent/files/workspace).
The shell resolves it in app-core's
workspace_jni.rs (`workspace_root()` reads the
state's files_dir; before setup has run, a plain
relative `workspace` path stands in). The choice
buys three things: the folder is app-private, so
no storage permission is needed and no other app
can reach in; it is removed when the app is
removed, so nothing the model writes outlives
the app by accident; and it is one fixed place
every tool path is judged against. Every path a
call names must resolve inside that root after
normalization; a path that climbs out, or an
absolute path outside it, is refused with the
reason on the card. Symlink escapes are judged
on the canonical path as well (paths.rs).

## The name mapping table

The model calls the tools by the names in the
left column. The table is the single contract
(core/25-tools-workspace/src/contract.rs,
TOOL_SPECS); the settings keys are in
core/01-config, and app-core's workspace_jni is
the one place the two meet.

| Model name | Class        | Ships | Settings key                  | What it does |
|------------|--------------|-------|-------------------------------|--------------|
| Glob       | read_only    | on    | tool_workspace_glob_enabled   | List files in the workspace matching a glob pattern. |
| Read       | read_only    | on    | tool_workspace_read_enabled   | Read one text file in the workspace. |
| Write      | world_acting | off   | tool_workspace_write_enabled  | Create or replace one file in the workspace. |
| Edit       | world_acting | off   | tool_workspace_edit_enabled   | Replace one exact string in a file; the string must appear exactly once. |
| Bash       | world_acting | off   | tool_workspace_bash_enabled   | Run a shell command with the workspace as its working directory. |

The family registers under the name `workspace`
and charges a context estimate of 750 tokens
when loaded (workspace_family_token_estimate:
five tools at roughly 150 tokens of schema
each). The path argument is `file_path`; the
tools also accept `path` as a spelled-out alias
for it, because models reach for both.

## Toggle defaults and caps

Named settings, all in pa-config:

- tools_workspace_enabled = true. The master
  switch; the named opt-out is setting it false.
  When off, no workspace tool is offered to any
  brain.
- The read-only tools (Glob, Read) ship on. The
  world-acting tools (Write, Edit, Bash) ship
  off, the same rule as set_alarm and open_app:
  David turns them on in the Tools screen, and
  each call still rides the approvals ladder
  (at the default rung, Confirm risky actions,
  Write and Bash ask first; the proof captures
  show the Allow tap).
- workspace_read_max_bytes = 262,144 and
  workspace_write_max_bytes = 262,144: the most
  one Read returns or one Write accepts.
- workspace_glob_max_results = 200: the most
  paths one Glob call returns.
- workspace_bash_timeout_ms = 30,000: the
  longest one Bash call may run; a per-call
  timeout never goes above it.
- workspace_bash_max_output_bytes = 65,536:
  the cap on combined Bash output.
- workspace_shell_path = "/system/bin/sh":
  the shell Bash runs, as a setting so another
  build can point elsewhere.

No argument value from any call reaches a
diagnostic line, a pulse, or a log string;
diagnostics carry tool names, status words, and
plain sentences only (the workspace_jni header
states the rule for the whole file).

## The honesty rule for text-announced calls

David's phone showed the failure this fixes: a
run whose model ended its reply by announcing
tool calls as plain text (a "Tool call: Name"
heading with a JSON block under it) and the run
still closed as a clean success, when in truth
nothing had run. core/07-agent-loop gained
announce.rs: it detects that heading shape in
the final reply, collects the announced names
the run did not offer (exact-case comparison),
and rides one plain line on the finished action
instead of a clean success. The exact wording,
pinned by a test:

    The model asked for tools this app does not
    have (Grep), written as text in its reply
    instead of real tool calls, so that work did
    not run.

The names in the parentheses are the announced
unoffered names, deduplicated, in first-seen
order. The detector never tries to run a
text-form call; it only names what did not run.
Prose that merely mentions a tool does not
match; only the heading form counts.

## The Bash pre-run scan, stated honestly

Before a Bash command runs, it is scanned token
by token (bash.rs, scan_command): a ".." step
anywhere, or an absolute path outside the
workspace, refuses the call before anything
executes, with the reason in the refusal text.
The phone's own system prefixes (/system,
/vendor, /apex, /bin, /sbin) may be named, since
a shell needs them. The scan's own header says
the honest part out loud, and it belongs here
too: the scan is a guard rail, not a sandbox.
The command still runs as a normal shell
process in the app's own sandbox, which is why
Bash is world-acting, off by default, and asked
about at the approval rung like every other
action that changes the world.

## The size fix

The feature grew libphoneagent.so by 207,416
bytes over 0.35.0 (7,322,216 to 7,529,632,
stripped, as packaged), and the first finished
0.36.0 APK measured 104,880,106 bytes: 22,506
bytes over the update feed's 104,857,600 limit.
The previous coordinator stopped there, per its
brief, instead of publishing an APK the feed
would refuse.

The fix is a workspace-level release profile in
the root Cargo.toml:

    [profile.release]
    opt-level = 3
    lto = "fat"
    codegen-units = 1

opt-level stays at 3 on purpose: the app is
speed-sensitive on David's phone, and size is
not bought with speed here. Fat LTO and a
single codegen unit are what shrink the
library. The change covers app-core, the only
Rust library that grew; the engine libraries are
C++ and byte-identical before and after.

After the fix, rebuilt and re-measured:

- libphoneagent.so: 7,529,632 to 6,582,488
  bytes (947,144 smaller; also 739,728 smaller
  than 0.35.0's library).
- APK: 104,880,106 to 103,933,930 bytes
  (946,176 smaller), which is 923,670 bytes
  under the feed limit and 737,280 bytes
  smaller than the 0.35.0 APK.

## Emulator proof

One crew, the ubuntu-server emulator, the
shipped APK installed over 0.35.0, a local stub
door on localhost:8911 through adb reverse
serving one uncatalogued model (the 0.33.0
pattern), answering with structured tool calls.
The workspace was seeded with three real files:
alpha.txt ("Alpha seed line: the workspace
holds three seeded files."), notes.md ("# Seeded
notes" and "Notes seed line: remember the stub
proof."), and sub/inner.txt ("Inner seed line:
nested file in sub."). Write and Bash were
turned on in the Tools screen first (capture
203); the approval rung is the default, Confirm
risky actions.

- Drive 1, structured execution: the stub
  answered with a Glob call (**/*) and a Bash
  call (ls). The Glob card (capture 206) shows
  Executed with the result "3 file(s) in the
  workspace match **/*" listing exactly the
  three seeded paths. Capture 204 is the Bash
  approval prompt, 207 the Bash ls output, 205
  and 208 the finished run and its Work
  summary.
- Drive 2, Write then Read: the stub answered
  with a Write of hello.txt (content "Hello
  from the workspace write test. / Second line:
  stub round trip 036."), then a Read of the
  same file. Capture 209 is the Write approval
  prompt; capture 211 shows the Write card
  (Executed, "You allowed this once", "Wrote 71
  bytes") and the Read result carrying the exact
  written text. After the run, adb read the file
  back off the device: hello.txt, 71 bytes, the
  exact content, sitting in the workspace next
  to the three seeded files.
- Drive 3, the honesty case: the stub answered
  with prose containing a text-form block,
  "Tool call: Grep" with {"pattern": "TODO"}
  under it, and no structured calls. Capture
  212 shows the thread: the announcement as
  text, and directly under it the honesty line
  with (Grep) in it, word for word as pinned,
  above the Work summary. The run did not close
  as a clean success.
- Drive 4, the escape refusal: the stub answered
  with a Read of ../secret.txt. Captures 213
  and 214 show the Read card marked Refused
  with the reason on it: 'The path
  "../secret.txt" is outside the workspace
  folder; these tools only work inside the
  workspace folder.' Nothing executed.

## Gates

- cargo test --workspace: 1035 passed, 0 failed
  (992 at 0.35.0; the workspace crate adds 33,
  the rest are the session and config tests for
  this stage).
- cargo clippy --workspace --all-targets: no
  code warnings (the per-crate manifest
  lint-inheritance notes predate this build).
- cargo fmt --check: clean.
- Host smoke: pa-inference's pa-smoke, built in
  release under the new profile, loaded the real
  SOMPOA model through the Rust session and
  generated ("Hello there! How's your day
  going?"), SMOKE OK. The engine still loads
  and generates through the FFI path the profile
  change touches.
- readelf sweep of the finished APK: six
  libraries (libggml-base, libggml-cpu, libggml,
  libllama, libmtmd, libphoneagent); NEEDED
  entries are sibling libraries and libc, libm,
  libdl only.
- Signer: SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- No-secret grep over the diff: no matches. The
  broad hits are the word token in token counts
  and shell token parsing, and the path-escape
  test fixtures (../secret.txt, /etc/passwd)
  that exist to be refused.
- APK: 103,933,930 bytes, 923,670 bytes under
  the 104,857,600 limit.

## Honest gaps

- All proof is emulator-side against a stub
  door. The stub proves the app side end to end:
  calls execute, cards tell the truth, refusals
  refuse. A real model choosing these tools well
  on David's phone is the closing proof, the
  same standing gap as every stage.
- Edit was not driven on the emulator. It ships
  off, it is covered by the workspace crate's
  tests, and the Write and Read halves of its
  round trip are proven live; the Edit drive
  itself is still owed.
- The workspace is app-private storage. Files
  there are for the app and its model; other
  apps and a file manager cannot see them. That
  is the safety choice above, stated plainly so
  it is not mistaken for a shared folder.
- The Bash scan is a guard rail, not a sandbox
  (see its section). Bash ships off, and turning
  it on is David's call on his phone.
- The proof left the stub provider configured
  in the emulator's app and the Write and Bash
  toggles on there. The emulator is a test rig;
  nothing on David's phone was touched.

## Addendum (2026-12-22): three defects the
proof found, fixed in 0.36.1

The proof crew's full handoff arrived after
this note was committed. It carried three
findings in the tool card and run record
surfaces, all confirmed against the captures
and the run ledger, and all fixed in 0.36.1
(see DRIFT-0.36.1.md):

1. Doubled-looking path prefix in result text.
   Glob and Write results printed paths like
   data/data/net.itak.phoneagent/files/
   workspace/alpha.txt: the full absolute path
   with its leading slash dropped. The result
   paths are built on the canonical workspace
   root, while relative_display in paths.rs
   stripped the root as configured (on Android
   the files folder is spelled /data/data/...
   and canonicalizes to /data/user/0/...), so
   the strip missed and the fallback rebuilt
   the path from name components only, losing
   the root slash. Captures 205, 206, 210, 211.
2. One Bash call recorded twice. In Drive 1
   the run ledger holds the Bash event twice,
   identical, both allowed_once, and the UI
   received it twice (a grouped strip entry
   and a full card), while the group count
   says Bash 1. The session emits each event
   delta once; the Java runner applied the
   decision action's prelude twice, once in
   the command method that answered the ask
   and once in the driver when the same action
   object was injected and driven.
3. A folded group with no kept records. In
   Drive 2, the folded Read x1 group opened a
   sheet saying "No call records were kept for
   this group," while the Read record existed
   in the ledger. RunRender handed groups
   their events through one positional cursor
   that stops at the first event of a
   different name; the duplicated Write event
   from finding 2 sat ahead of the Read event
   and starved the Read group.

One staging fact from the same handoff,
recorded here so the next smoke run does not
rediscover it: PA_LLAMA_LIB_DIR must point at
a directory that also contains libmtmd.so, or
the host smoke build fails at link.

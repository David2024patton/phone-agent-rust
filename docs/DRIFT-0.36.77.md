# Drift ledger: v0.36.77, KG17 cancellation granularity

Successor to docs/DRIFT-0.36.51.md. This file records what
0.36.77 changed: a stop request now lands inside a running
step on every path the build covers, not only at the next
step boundary. The parity ledger row is KG17 ("Cancellation
granularity: our local stop lands only at a step boundary",
record DRIFT-0.15.0), and this release also closes the
DRIFT-0.36.11 remainder that sat in its neighborhood ("The
UI stop does not cut an in-flight Bash command").

## The original, studied first

In the original (source/androidharness):

- A local generate is cut mid stream: coroutine
  cancellation of the running turn calls
  LocalNative.cancel(handle) (LocalModelManager's watcher),
  and the turn ends there instead of at its natural end.
- Command cancellation kills the whole process tree:
  CommandCancellationDeviceTest proves the shell AND its
  child die on cancel, the next command runs normally,
  and an agent stop settles the run as cancelled after
  cleanup.
- Remote cancellation cancels the underlying HTTP call:
  Llm.kt's suspendCancellableCoroutine cancels the OkHttp
  call when the collector is cancelled.

## What shipped

Local path (the KG17 gap itself):

- core/04-inference gains a CancelToken (src/cancel.rs):
  one shared atomic latch per loaded session. The text
  generate loop checks it once per token and once per
  prompt decode chunk; the media generate loop checks it
  once per token. A landed cancel ends the generate at
  the next check, records last_generate_cancelled on the
  session, writes the step text "generate cancelled,
  stopped mid step", and returns false like a failed
  generate, so the step's listener settles and the agent
  session's own stop handling settles the run record as
  stopped (the late report after stop behavior the core
  has tested since 0.15.0). The token resets when a
  generate starts, so a stop pressed against a finished
  step can never poison the next one.
- app-core holds the session's token in a slot beside
  the session slot (state::GENERATE_CANCEL), installed
  by both load paths. It has to live outside the session
  lock: a generate holds that lock for its whole run, so
  a cancel that needed the lock would land only at the
  step boundary, which is the defect being fixed.
  LlamaBridge.nativeCancelGenerate sets it;
  nativeLastGenerateCancelled reads the settled fact
  back after a generate returns. Both exports are in
  the shipped libphoneagent.so (verified by symbol
  sweep).
- LocalProvider.cancel() calls the bridge cancel and
  pulses generate_cancel_requested; a generate that ends
  cancelled pulses generate_cancelled and writes a diag
  line. ChatEngine.cancelStep now cuts every provider
  kind, not only remote.

Remote path:

- RemoteProvider.cancel() already disconnected the in
  flight connection. The gap this release closes: a
  disconnect can end the stream read cleanly, and the
  generate then settled as a success with partial text.
  streamReply now checks the cancelled flag per chunk
  and once after the loop, and a set flag throws into
  the caller's cancelled handling, so a cancelled remote
  step settles as cancelled (lastErrorCode "cancelled")
  on all three roads that share streamReply (plain,
  Harness Zen, Harness pooled). cancel() also pulses
  generate_cancel_requested.

Bash path (the DRIFT-0.36.11 remainder, settled here):

- core/25-tools-workspace gains a run cancel latch
  (src/cancel.rs), set through Core.nativeRequestRunCancel
  from ChatEngine.cancelStep on every stop, and cleared
  at every agent begin (nativeAgentBegin) and when a
  step consumes it.
- Bash spawns its command in its own process group and
  its poll loop checks the latch on every poll, on the
  new named setting workspace_bash_poll_ms (default 10,
  in core/01-config, wired through app-core's
  workspace_jni into WorkspaceConfig.bash_poll_ms). A
  landed stop kills the whole process group (shell and
  children together, the original's shape), reaps the
  shell, and settles the step as an error outcome whose
  text ends "[stopped by the user]" with a diag notice
  on the outcome. The 0.36.11 slow-step shape (sleep 45
  running its full 45 seconds after a stop) is now cut
  at the first poll after the press.
- One defect the proof caught and this release fixed:
  the first cut of the mid run test set the shared latch
  from a test thread and killed a sibling test's long
  command (tests in one binary run in parallel). The
  Bash run now takes its latch as a parameter
  (run_with_latch); production passes the shared run
  latch, tests pass their own, and both tests pass in
  the same run. Filed as a dataset archive entry.

Telemetry and diagnostics: event names only, never
content, through the existing Beacon pulse path
(generate_cancel_requested, generate_cancelled), plus
plain diag lines at the cancel, the cancelled settle,
and the Bash group kill (through the outcome notice).

## Tests

New tests pinning the mid step stop:

- pa-inference cancel.rs: fresh token not cancelled,
  clones share the latch, reset clears, cancel is
  idempotent. session.rs: the cancelled step text is
  pinned.
- pa-tools-workspace bash.rs:
  run_stop_kills_a_long_command_mid_run starts sleep 30,
  lands the latch at 300 ms, and asserts the outcome is
  the stopped error, the post sleep text never printed,
  the latch was consumed, and the whole call settled in
  under 10 seconds (it settles in about 0.3 seconds).
  The pre-existing long_command_runs_past_the_old_timeout
  test passes in the same run, proving an uncancelled
  command is untouched.
- pa-config: the workspace_bash_poll_ms default (10) is
  pinned beside the other workspace defaults.

## Gates

Gate of record: the server run on the hash verified
identical tree (content manifest sha256
832140e9e522d57e8c4e5a4fe81622da67893303aad92d1dbeb90951b171f572,
1063 files, tree at /mnt/alphaflux-data/lulu/build-0.36.77-tree),
plus the local runs noted. The server was under extreme
campaign wide load the whole cycle (load average 250 to
475, dozens of lanes building at once): two full
workspace test attempts stalled in multi GB test binary
links (pa-documents, then pa-android-core) and were
replaced by the targeted runs below, which cover every
crate this release touches. The full workspace suite is
the one gate not completed in this cycle; the reason is
server contention, stated plainly, and the coordinator's
landing run should re-run it on a quieter server.
Pre-gate update (2026-12-27): the full workspace suite
is now queued as this release's pre-gate run on
ubuntu-server (gates-0.36.77-pregate.sh, summary at
/mnt/alphaflux-data/lulu/gates-0.36.77-pregate/summary.txt).
Until that summary lands, the gap above stands exactly
as written; this queued run is the release's first full
workspace test run.

- cargo test, server, targeted crates on the identical
  tree: pa-config 75 passed, pa-inference 18 passed,
  pa-tools-workspace 63 passed, 0 failed (log
  /mnt/alphaflux-data/lulu/gate-0.36.77.log). The same
  three crates run locally: 75, 18, 63, 0 failed,
  including both Bash tests in one run.
- cargo clippy, local, on the four touched crates
  (pa-config, pa-inference, pa-tools-workspace,
  pa-android-core) with --all-targets: exit 0. The only
  warnings are pre-existing (a dead format_prompt in
  pa-inference, manifest level notes). This also compiles
  pa-android-core's test targets, which is the compile
  gate for the app-core JNI changes beside the release
  build below.
- cargo fmt --check, local, whole workspace: clean
  (after one fmt pass over the new code).
- Full tree javac, local: exit 0, 389 classes, 8
  warnings (the pre-existing pattern), log
  scratch/javac-0.36.77.log read directly. The server
  release build's own javac step also ran clean with
  the same 8 warnings.
- Server release build (scratch/build-0.36.77.sh on the
  identical tree): APK 142,014,800 bytes, sha256
  9e0ad064180cfc6f7a82ab979e80df5d22b843392c9f64024f94e3fb6f11b75f,
  versionCode 120, versionName 0.36.77, signer SHA-256
  175b1863... unchanged, all 8 native libraries present
  and readelf verified ELF64 AArch64. Symbol sweep of
  the shipped libphoneagent.so shows the three new
  exports: nativeCancelGenerate,
  nativeLastGenerateCancelled, nativeRequestRunCancel.

## Emulator proof and PHONE-PROOF

Proven on the emulator (harness77 AVD clone on
ubuntu-server, port 6034, qcow2 overlay on the harness38
base so the base was never written): the 0.36.77 APK
installed clean (incremental install, Success) and
dumpsys verified versionCode=120 before any capture.
The app process starts and reaches OpeningActivity.

Not proven on the emulator: the mid generation stop
drive itself. The host was at load 300 to 475 for the
whole proof window and the emulator's own system
processes ANRed alongside the app (the ANR trace for
the app reads "Input dispatching timed out" for
OpeningActivity, and the same trace's critical event
log shows gms, messaging, and bluetooth ANRs and
crashes in the same minutes; System UI ANRed
repeatedly before the app was even launched). The
drive could not get a responsive surface to configure
the stub door on. This is recorded as PHONE-PROOF with
the exact end test:

1. On a responsive device or emulator with 0.36.77
   (versionCode 120) installed, serve the slow stub
   door: any OpenAI-shaped endpoint that answers
   POST /chat/completions with SSE chunks about one
   per 2 seconds for at least 2 minutes.
2. Add it as a provider (base URL http://10.0.2.2:PORT
   on an emulator, or the device reachable address),
   pick its model, and start a Code run that calls it.
3. While the reply is visibly streaming (run bar
   showing the step in flight), tap Stop.
4. Expected: the stream stops within a second or two
   (not at the reply's natural end minutes later), the
   run bar settles, and the run record reads stopped.
   The diag log shows "remote generate cancelled" for
   a remote door, or "generate cancelled, stopped mid
   step" for a local model, and the pulse log carries
   generate_cancel_requested then generate_cancelled.
5. Bash leg: in a Code run with workspace tools on,
   have the model run "sleep 45" through Bash, then tap
   Stop mid command. Expected: the step settles stopped
   within about a second with "[stopped by the user]"
   in the tool result, not after 45 seconds.

## Honest remainder

- The local media generate honors the same token, but
  no media step was driven on the emulator in this
  cycle; its cut is proven by the shared loop code and
  the text path proof shape, not by a media run.
- A cancel pressed while a remote request is still
  being built (before the connection exists) settles
  through the connect phase: the flag is set, the
  disconnect lands the moment the connection is in
  flight, and the stream check catches any remainder.
  There is no path where a cancelled remote step
  reports success.
- Plain chat (no agent run) has no stop button in this
  build, as before; cancelStep remains the agent run
  path's machinery, now effective on every provider.

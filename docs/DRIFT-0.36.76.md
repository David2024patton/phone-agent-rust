# DRIFT 0.36.76: ToolError feedback (KG16)

## What shipped

Parity item KG16, "ToolError feedback: the session-level
error class fails the run instead of feeding the error
back as that call's result", is CLOSED in this branch.
The ledger count moves 55 to 54 on this branch's base.

The original AndroidHarness shape, read from
app/src/main/java/com/androidharness/app/agent/
AgentEngine.kt and ToolFailurePolicy.kt: a tool call
never throws its way out of the run. Every failure in
the tool path (unknown tool, refused, bad arguments,
denied, the tool itself throwing) is caught at the call
site and returned as ToolResult(false, cause), which
the engine turns into that call's tool message with
isError set. The model reads the failure as the call's
result and decides what to do next.

Ours before this release already did that for calls
resolved through the registry (execute_tool_call feeds
an error outcome back as the tool message). The gap
was one level up: a step outcome reported by the shell
with a tool-worded error code is classified ToolError
by core/07-agent-loop/src/classify.rs, whose NextMove
was already FeedBack on paper, but the session's
advance_failure arm failed the whole run with it,
under a comment saying there was no tool to feed back
to. That arm is the change.

In core/07-agent-loop/src/session.rs:

- feed_back_tool_error: the error text the model
  reads is the real cause in plain words (the
  outcome's own error message when it carries one,
  else the classifier's plain-words message, the
  0.36.62 FailureText discipline). When the failed
  step carried tool calls, the assistant message and
  one tool message per call go into the history with
  that text as each call's result, each recorded as a
  tool event with is_error true and proof "error",
  and the shared tool queue tail continues the run to
  the next step. When the failed step carried no call
  to attach a result to, the error rides a harness
  feedback note in the history (the road the NG18
  ANSWER nudge takes) and the run still continues.
- The diag trail carries every feedback (step sorted
  as tool_error, then the fed-back line naming the
  cause), and the run pulses agent_tool_error_feedback
  (event name only, never content) on the Beacon
  channel like every other loop event.
- Repeat guard: the identical error (same code plus
  cause) fed back again and again is a loop, not a
  recovery. After agent_tool_error_feedback_limit
  identical repeats in a row the run stops, failed,
  with the cause named in the message. A step that
  lands resets the count.

Settings (core/01-config, named, nothing hard coded):
agent_tool_error_feedback_limit (default 3; 0 turns
the repeat guard off, and the step ceiling still
bounds the run).

One more change the emulator proof forced, in
core/16-cloud-brain/src/errors.rs: the door classifier
sorted a failed response by HTTP status alone and
threw the door's own error code away (a 400 became
"bad_request"), so a real door's tool error could
never reach the session's ToolError class at all. A
tool-worded door code now keeps the stable code
"tool_error" at that layer, with the door's own words
still carried through as the message. First proof run
below failed the run exactly this way; the fix is
pinned by a unit test beside the session tests.

Untouched on purpose:

- The approvals floor: a call the policy blocks is
  stopped before it runs in process_tool_queue and
  never reaches this path. This release is about tool
  execution errors, not permission.
- Every other failure class: Limit still reroutes
  once then fails, WindowOverflow still compacts,
  BadOutput still retries once, and a plain Failure
  still settles the run as failed. A test pins the
  last one beside the new feedback tests.

## Gates

- Local: cargo test -p pa-agent-loop -p pa-config,
  334 passed, 0 failed, including the 4 new KG16
  session tests (feedback with a call, feedback
  without a call, the identical-repeat limit, and a
  non-ToolError failure still failing the run). After
  the cloud-brain fix: cargo test -p pa-cloud-brain
  -p pa-agent-loop -p pa-config, 571 passed,
  0 failed, including the new door-code test.
- Server (gate of record for the full workspace):
  per-crate execution of every workspace crate on the
  hash-verified identical tree at
  /mnt/alphaflux-data/lulu/build-0.36.76-tree (key
  files sha256 matched local), all 35 crates OK,
  1,695 passed, 0 failed; after the cloud-brain fix
  the three affected crates (pa-cloud-brain,
  pa-agent-loop, pa-android-core) ran again on the
  re-verified tree, all OK. Log:
  /mnt/alphaflux-data/lulu/percrate-0.36.76.log.
  A single cargo test --workspace invocation never
  completed in this environment: it was killed at the
  final giant test-binary link by memory pressure
  from about 20 parallel campaign lanes (server load
  average 250 to 790), and the local full run was
  OOM-killed the same way. Zero test failures in any
  partial run.
- clippy --workspace --all-targets: exit 0, local
  and server. fmt --check: clean, local and server.
- Full-tree javac: exit 0, 389 classes, log read
  directly (scratch/javac-0.36.76.log).
- Server release build: APK 142,018,896 bytes,
  sha256 of the proof build
  493cbd893789801587e383411ff78302c61da693f437001a670ed80ba4a711f0,
  versionCode 119, versionName 0.36.76, signer
  SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged, all 8 native libraries present, readelf
  sweep clean (only the bundled libraries plus
  libm, libdl, libc).

## Proof (emulator harness76, port 6024, ubuntu-server)

dumpsys verified versionCode 119, versionName
0.36.76 before captures. The stub door
(scratch/stub76.py, port 18276 over adb reverse)
answers the first chat request with HTTP 400 and
the body {"error": {"message": "tool execution
failed: the weather service is unreachable",
"type": "tool_error", "code": "tool_call_failed"}}
and answers any later request carrying the feedback
note with a streamed text answer.

- First attempt (pre-fix build): the run failed with
  "The step failed. It reported: tool execution
  failed..." because the door classifier had rewritten
  the code to bad_request. That failure is what found
  the cloud-brain gap above.
- After the fix: the stub log holds exactly 2
  requests. Request 0 is the plain first step.
  Request 1 carries the harness feedback note
  ("[Tool error feedback] The last tool step failed:
  tool execution failed: the weather service is
  unreachable..."), so the model saw the error as
  that step's result. The run then finished: the
  answer "Recovered from the tool error and finished
  the run." shows in the chat with a green Work
  summary (2 of 2 steps) and no Run failed line.
  Capture 5-kg16-recovery.png in
  ~/workspace/phone-agent-rust/app-captures/captures.
- The plain Assistant chat path is unchanged by
  design: the same door failure there still shows
  "Provider could not answer" with the cause, because
  a plain chat has no run to feed back into.

## Honest gaps

- The with-calls variant (a failed step that also
  carried tool calls, answered per call) is pinned by
  unit tests only. The shell today never attaches
  tool calls to a failed step outcome, so no live
  door can produce that shape yet; the live proof
  covers the no-call harness-note variant, which is
  the shape real doors produce. If a future shell
  change starts attaching calls to failed outcomes,
  the per-call road is already in place and tested.
- PHONE-PROOF (David's phone, end test): install the
  landed build, point a Code chat at any provider,
  and ask for something that makes the door answer
  with a tool-worded error (or briefly point the
  Custom endpoint at a dead tool door). Expected: the
  run continues and the model reacts to the error
  text instead of the run ending as failed. The
  emulator's software GPU and the shared server's
  load made two app-not-responding dialogs during
  driving; both cleared and are environment, not app
  behavior.

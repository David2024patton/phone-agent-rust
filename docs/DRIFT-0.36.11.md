# DRIFT 0.36.11: run survival, the updater surface, the
progress bar, the livelock guard, and the PR landing

Shipped 2026-12-23 as versionName 0.36.11, versionCode
55, through pull request #1, the first release landed
under the PR flow David ordered on 2026-12-23. Branch
release/0.36.11 off phase1-chat-apk at c78a233 (the
0.36.10 release commit). Five parts, in the order the
brief named them.

## Part 1: run survival

The record is the run. The audit first: the existing
record layer (RunStore JSON files, AgentSession
checkpoints, the plan ledger) already carried most of
the shape, and the build extended it in place; no
second system was added.

What landed:

- Step heartbeat. AgentDriver writes currentStep,
  stepStartedMs, and heartbeatMs into the run record
  before each model call; an AgentRunner timer at the
  named setting run_heartbeat_ms (default 5000)
  refreshes heartbeatMs while a run is active.
- Sight instead of clocks. The run bar reads
  "Working, step N, for Xs" from the record fields.
- Four honest endings. completeRecord always writes
  stepsUsed from the tracked count; settleFinished
  always writes a report (the action report, else the
  final reply text). No record settles done without a
  terminal report in its own record.
- Startup ownership sweep. RunStore.sweepInterrupted
  marks ownerless running and waiting_approval records
  interrupted, copying currentStep into lastStep and
  writing interruptedNote ("The app stopped during
  step N."). Paused records are deliberately NOT
  swept: a paused run is parked and its checkpoint
  resume offer still applies; the choice is stated in
  a code comment.
- Resume. The checkpoint now carries the full tool
  event ledger, plan proof words, and the compaction
  no-progress count. prepare_resume passes all three
  through; begin() seeds the ledger, rebuilds the
  seen set, and restores the count. Effecting steps
  are never re-executed on resume: the ledger's
  executed events are the completion marks.
- Children. Records carry children (empty array) and
  parentRun (absent unless set). A second sweep pass
  writes childrenNote on a parent whose listed child
  is interrupted without a report, and settleFinished
  settles a parent FAILED with failClass
  child_unaccounted when any listed child is
  non-terminal or interrupted without a report.
- Interrupted rendering. RunRender.interruptedCard
  plus MainActivity render a stored interrupted record
  when its thread reopens, with the resume offer.

Proof (emulator, captures 312 to 342, report at
scratch/proof-0.36.11.md): the kill test passed. A
two-step Code run was killed mid-step-2; the record
came back interrupted with lastStep 2 and the note
naming step 2 (captures 318, 319, 321). A clean
repeat showed Write executed exactly once across the
run pair per the stub log, the step 1 file exact at
60 bytes, the step 2 file created after resume, and
the resumed record carrying resumedFromRun pointing
at the interrupted record (captures 324 to 326).

Two defects the proof caught, both fixed and
re-proven (see Fix rounds below): the first resume
attempt ran without its tool families, and the failed
record's compaction count disagreed with its own
message.

Honest gaps in this part:

- No child-spawning mechanism exists in the app yet,
  so children and parentRun ship unpopulated. The
  parent gate and the childrenNote sweep are proven
  by compile and code read only, never by a run.
- The UI stop does not cut an in-flight Bash command.
  In the slow-step drive the stopped run's Bash sleep
  ran its full 45 seconds (durationMs 45093, exit code
  0) before the record settled stopped. The record
  tells the truth; cutting the command needs a stop
  token plumbed from the UI through the driver into
  the workspace engine's poll loop. That contract
  change is recorded here as a named remainder for
  David to pull forward, not rushed into this release.
- On resume, the guard's progress evaluation mark
  starts past the seeded ledger, so events after the
  last pre-kill compaction are not re-judged; the seen
  set does cover them. A judgment call, recorded by
  the builder.
- No live code path marks a plan step Proven today
  (Plan::prove has no caller outside tests), so the
  proven carry is proven by test with a "proven"
  checkpoint word.

## Part 2: the updater offer surface

David's live defect of 2026-12-22: offered 0.36.9 on
0.36.8, he tapped Update now repeatedly and the popup
sat unchanged while the download progressed in the
background; rotating re-offered the same update.

What landed: a persisted UpdateState record in the
update_checks preferences (phases offering,
downloading, verifying, ready, refused, failed, plus
version and total; done bytes are derived from the
part file length at read time, never stored per
tick). Updater.check() dedupes and reattaches: a
re-check for an in-flight version rebinds to the live
download instead of restarting it, which also closes
the orphaned-thread double-download and the
install-through-a-dead-activity hazards. A distinct
verifying phase is published before verifyUpdateFile
runs. UpdatePrompt is now a state surface driven by
that record, and the Settings Updates row mirrors it.

Scope honesty: the download did NOT move into a
foreground service in this release. After a process
death the surfaces label the state truthfully as
paused at the part file's byte count, with Resume as
the action.

## Part 3: the progress bar

David's words, 2026-12-22: "Well then we need a
progress bar." The update popup carries a real bar
with percent and MB of total; the Settings Updates
row mirrors it; both read the persisted download
state from part 2, advancing through downloading,
then verifying, to the installer handoff.

Proof (captures 334 to 342): against a throttled
local feed serving a scratch build 56, capture 335
shows the popup at "20% downloaded: 28 of 133 MB"
with the Settings row mirroring "20%, 27 of 133 MB"
in the same frame; capture 337 landscape at 10%,
then after adb emu rotate, capture 338 portrait shows
the same download in flight at 19% with the bar
advanced. The system installer prompt was captured
(341) and cancelled; build 56 was not installed.
feed_url was restored and the app reported up to date
(capture 342). Honest gap: no frame titled Verifying
was caught mid-flight; verification rests on the diag
pair "update download: complete" then "update ready"
plus the installer handoff.

## Part 4: the compaction livelock guard

The rule from plan commit 120d82d: progress means new
tool results and new writes since the last compaction
only. The guard lives in AgentSession
(core/07-agent-loop/src/session.rs). A seen-fingerprint
set (name, arguments, result) is kept; evaluation
hooks into compaction_landed at the two landing points
inside report_compaction, the one funnel all three
trigger paths deliver through. Only proof == "executed"
events are candidates; Write and Edit count as
progress in themselves; any other executed event
counts only when its fingerprint is new. The count
and the named setting compaction_no_progress_limit
(default 3, 0 disables) live in the run record and
core/01-config. At the limit the run fails through
fail() with class compaction_no_progress and a plain
message naming the count and the setting.

Proof: drive 4 on the emulator, record
r1798043917554-9, state failed, failClass
compaction_no_progress, message quoting 3 compactions
in a row with no progress at the default limit
(capture 332). Attempts 1 and 4 were stopped by the
per-turn token budget and attempt 2 by the circle
guard before the guard could trip; all documented in
the proof report. The re-proof after fix round 1
(drive 4R, record r1798046607784-2) shows the record's
compactionNoProgressCount field reading 3, agreeing
with its message (capture 355).

## Part 5: the PR landing flow

This release is the first under the flow David
ordered on 2026-12-23: branch release/0.36.11, draft
PR #1 opened at branch start, build and gates on the
branch, a manual judge verdict posted on the PR with
receipts, squash merge on a fresh passing verdict,
branch deleted, feed published from the merged
result.

## The timeout audit

David's ruling (2026-12-22): no clock in the harness
kills a tool call or a run. A call runs until it
finishes or the user stops it. Connect timeouts and
single-read bounds stay. Output caps are size limits
and stay. Notice thresholds write a plain diag line
and nothing more. Twenty rows were audited; the full
table with file and setting names is in the build
record (scratch/timeout-dispositions-0.36.11.md).
Summary of the kills removed:

| Where | What it bounded | Disposition |
|---|---|---|
| Workspace Bash | Total run time of one Bash command; child killed at the deadline | Killing removed; command runs until it exits or the run stop ends it. Setting renamed workspace_bash_timeout_ms to workspace_bash_notice_ms (default 30,000); at the threshold the outcome carries one notice line written to diag when the call returns |
| ToolHost (Java) | Timed wait for main-thread tool work; result discarded on timeout | Timed wait removed; the host waits for the work. Setting renamed to tool_host_notice_ms (default 10,000) |
| Read URL fetch | ureq global timeout | Global dropped; connect, read, write bounds kept at read_url_timeout_ms |
| Six forge connectors | ureq global timeout per request | Global dropped in all six; connect, read, write bounds kept. The six do not share a helper; the same minimal change was made six times, duplication pre-existing |
| Router first token | Watchdog cancelled the provider at 6,000 ms | Cancel removed; the watchdog is a notice thread writing one diag line. Door switching now on provider errors and user stop only. Setting renamed router_first_token_notice_ms |
| Voice transcription | Hard-coded 30 s global timeout | Global removed; named settings transcription_connect_timeout_ms and transcription_read_timeout_ms (30,000 each) |
| RemoteProvider stream | 120 s idle with no chunk killed the generate | Idle kill removed; read timeout 0, connect kept. Setting provider_stream_idle_timeout_ms deleted. Flagged: a silently dead stream now waits for the user's stop; cancel still cuts it at once |

Kept, with reasons: downloader transport connect and
read only (verified no global timeout exists there);
provider probe and catalog fetch (checks, not runs);
telemetry poster; virtual display idle 600 s (bounds
an idle session, not a run); approval ask expiry
180 s (verified: expiry only refuses a call that
never started, the refusal is recorded, the run
continues); device-code lifetime 900 s (server
issued); Perception OS callback waits 5,000 and
3,000 ms (kept, hard-coded; they bound system
callbacks that may never fire, expiry becomes a
recorded tool error, no run is killed; naming them in
01-config was judged disproportionate plumbing and is
stated plainly here); poll intervals and retry
sleeps; all SIZE caps. Example and live-proof program
timeouts are not shipped behavior. Local inference
has no clock anywhere; it is bounded by token count.

Slow-step proof: three Bash sleep 45 runs each ran
the full 45 seconds past the removed 30 second
deadline; run bars captured mid-step at 40, 35, and
30 seconds still showing "Working, step 1" (captures
327 to 329); the stopped run settled state "stopped"
(capture 330).

## Fix rounds

Fix round 1 (from the first proof): commit 696ed1c,
prepare_resume reinstates tool families in the core
for every tool named in the seeded ledger, resolved
through the registry's existing predicates, no family
special-cased; commit 09342c5, AgentSession::fail adds
a top-level compaction_no_progress_count on failed
actions of that class, and AgentRunner copies it into
the record.

Fix round 2: commit b21703a, the Java half.
reinstateResumeFamilies() in AgentRunner reads the
thread's latest interrupted record (the same lookup
that stamps resumedFromRun), collects tool names from
its toolEvents, and activates each family whose own
definitions name one of those tools, resolving through
the same definitions JSON the driver already uses.
Fresh begins are untouched. Once a flag is set, the
existing selected path reads the stored credential
from the vault exactly as a fresh selection does; no
separate credential handling was added. Honest limit:
the actions, memory, and skills families have no
driver-side definitions source, so their Java-side
reinstatement rides on the core reinstatement from
round 1, which covers all twelve families.

Re-proof (captures 343 to 355, report at
scratch/reproof-0.36.11.md): drive 1R passed in the
originally failing shape. Resume sent as the bare word
"continue"; the resumed run was offered the workspace
tools, executed the pending Bash step, wrote no file
twice (step 1 file exact at 60 bytes, step 2 file
created), and settled done with resumedFromRun set
(captures 348 to 353). Drive 4R passed: the failed
record's compactionNoProgressCount reads 3, agreeing
with its message (capture 355).

## Gates and build

- cargo test --workspace: 1,133 passed, 0 failed.
- cargo fmt clean; clippy clean of new findings (one
  pre-existing style warning in core/15-pals
  knowledge.rs, untouched by this branch; the 29
  manifest lints warnings are the known law-audit
  state).
- Secret scan clean; no em dashes in the branch diff.
- Java: full-tree javac (138 sources plus generated
  R.java against android-34) exit 0, proven by both
  Java builders; fix round 2's tree compiled the same
  way, 335 class files, exit 0.
- This VM OOM-kills the fat-LTO release link, so the
  APK was built on ubuntu-server from the same tree:
  signer SHA-256 begins 175b1863 (unchanged), readelf
  sweep clean on all six libraries (NEEDED entries
  only sibling or Android system libraries).
- Proof build: 133,834,730 bytes against the
  146,800,640 cap (140 MiB, raised by David
  2026-12-23), sha256 begins a28f1ba1. The published
  build's bytes and hash are in STATUS.md; packaging
  bytes differ between invocations of the same tree.

# DRIFT 0.36.86: Subagents as tools (KG26) plus the subagent model override (U6)

## What shipped

Parity items KG26 and U6 are CLOSED in this branch. The
ledger count moves 55 to 53 on this branch's base,
recomputed from the rows (55 OPEN rows before, 53
after, the KG26 and U6 rows alone differing).

The original's shape, read from the study clone:
tools/SubagentTools.kt (the task tool, engine
intercepted, spawning itself read-only), tools/
SubagentControlTools.kt (subagent_status,
subagent_wait, subagent_stop, session scoped),
agent/SubagentRuns.kt (persisted child run records,
atomic rename with fsync, retention live plus last
39 finished per session, interrupted on load, last
6 step lines at 240 chars redacted, preview 360,
output capped 32,000 redacted, background
parallelism 2), agent/AgentEngine.kt runSubagent
(no step cap and no time limit by the user's
decision in the original; the child tool set is the
parent registry filtered to read-only unless action
tools, minus ask_user, task, remember, and the
subagent tools), and agent/SubagentConfiguration.kt
plus agent/SubagentModelResolver.kt for U6 (a
configured provider and model win for every
subagent; else a per-task model resolved exact,
then case-insensitive, then unique vendor suffix;
else the parent connection).

Ours, in the new crate core/31-subagents
(pa-subagents), one module folder per job:

- contract.rs: the family word "subagents" and the
  four tool specs (task, subagent_status,
  subagent_wait, subagent_stop), all class read_only
  (spawning and controlling are reads on the run
  records; the child's own calls carry their own
  classes), plus the child exclusion set (the four
  subagent tools, ask_user, remember) and the child
  read-only class set.
- config.rs: every cap and wording as a named field
  fed from core/01-config settings (name 40 chars,
  output 32,000, report prompt 1,000, report output
  16,000, step line 240, steps kept 6, preview 360,
  finished kept 39, status list 20, wait default 15
  and max 30 seconds, background parallelism 2,
  catalog list 25), plus the child system prompts.
- diag.rs: Beacon event names and counts only
  (subagents.task, subagents.task_background,
  subagents.status, subagents.wait, subagents.stop,
  subagents.refused). No prompt or reply content
  ever rides a diag line.
- redact.rs: Bearer and sk- token masking for step
  lines, previews, and outputs, as the original
  redacts its records.
- model.rs (U6): match_model in the original's
  order (exact, case-insensitive with the catalog
  casing winning, unique vendor suffix for an
  unqualified name) and choose_model with the
  override-wins order; the ModelResolver memoizes
  its first successful catalog fetch, and a failed
  fetch is not cached.
- runs.rs: the child run record (id, parent_run_id,
  name, prompt, model, provider_id, background,
  status queued/running/completed/failed/stopped/
  interrupted, created/started/finished millis,
  steps, preview, output, delivered) behind a
  RunStore trait with a file store (atomic temp,
  fsync, rename; a per-path process lock) and a
  memory store for tests. Retention is live runs
  plus the last finished_kept per parent; loading
  sweeps active runs to interrupted with the
  original's wording. Stop flags and the
  pending/acknowledge pair ride the manager.
- door.rs: the ChatDoor trait (one completion
  returning text plus tool calls, and a catalog
  fetch) and the wire message builders.
- child.rs: the child loop. No step cap and no run
  time limit: the loop ends when the child answers,
  fails structurally, or its stop flag is set
  between steps. One empty-reply nudge, as the
  parent loop does. The offered tools are the
  parent's schemas filtered by the name exclusions
  and the class rule for this call (read-only
  classes unless action tools are on for a
  foreground call; background is always read-only).
- tools.rs: the four tool definitions (the task
  description in the original's words, adapted) and
  the run_tool dispatch. A foreground task runs the
  child on the calling thread; a background task
  takes one of the capped background slots and
  returns its task id at once. Status, wait (its
  seconds budget caps the wait call only, never the
  run), and stop read and write the same records,
  scoped to this parent: an id from another parent
  never resolves.

app-core wiring: subagent_jni.rs carries the
config mapping, the process-wide runs store over
files/subagent_runs.json, an HttpDoor (ureq, the
chat completions wire with stream off, Bearer when
a key is set, the provider timeout settings), and
the SubagentRegistry, plus the JNI exports
nativeSubagentToolsJson, nativeSubagentSettingsJson,
nativeSaveSubagentSettings, and
nativeSubagentRunsJson. agent_jni.rs wraps the
composite in a RootRegistry: subagent names route
to the subagent registry, everything else to the
parent MultiRegistry, and the child executor is the
MultiRegistry itself, so a child holds exactly the
parent's tools minus the exclusions and never
more. The family installs at begin under the
subagent_tools flag with the FAMILY_BEGIN_SHAPES
row (charge name subagents, extra keys
subagent_door_base_url and subagent_door_api_key)
and the resume row; pals known_families gained
subagents.

Shell wiring: AgentRunner selects the family by
delegation keywords or the active Pal's tool set,
fills the door keys at begin from the U6 override
provider when one is set (otherwise the run's own
provider; the key rides the begin only, never
logged), offers the family tools beside the others,
applies the Pal restriction deselect, and stamps
task tool events into the parent run record: the
child id joins the record's children array, and
every child on the record gets a RunStore record
upserted from the core's runs export (see the gate
note below). Core.java carries the four natives.
ToolsActivity gains a Subagents section: the
master, background, and action switches, the
per-tool switches, the U6 override provider and
model fields, and the child runs list.

All values are named settings in core/01-config
(subagents_enabled, the four tool toggles,
subagent_background_allowed,
subagent_action_tools_allowed, the U6 override
pair, subagents_family_token_estimate at 600, and
the caps named above). 42 tests in the new crate
cover the parent link on the child record, the
result returning as the tool call result, the
model matcher and chooser, retention, the
interrupted sweep, the class and name filtering,
stop, wait, and the refusal wordings.

## The parent gate fix found by the proof drive

The run record law in this tree was written before
any child spawner existed: AgentDriver's parent
gate refuses to call a parent finished when a child
named on its record has no RunStore record of its
own, or one without its ending written. The first
emulator drive proved the gap end to end: the task
tool ran, the child answered, and the parent then
failed the gate, because the child lived only in
the subagent store. The fix is the upsert described
above (commit e3cfe19): each child named on a
parent record holds a RunStore record with the
child id as runId, the parent link as parentRun,
and its status mapped onto the run record states
with the ending written (a completed child's final
answer as its report, a failed child's reason as
its failMessage). The second drive settled the
parent as done with the child accounted for.

## Proof (harness86, emulator port 6124)

Server release build under the gate discipline
(tree of e3cfe19, CARGO_BUILD_JOBS=2): APK
142,358,864 bytes (cap 146,800,640), sha256
822e8940a16d6a0e..., signer SHA-256
175b186342955d25... unchanged, aapt2 badging
versionCode 129 versionName 0.36.86, all 8 native
libraries present with a clean readelf sweep, and
the strings sweep found zero hits for AndroidHarness
and zero for Sanuu7. The same receipts for the
first build of 0373864 read sha256 d8c06613d69d...
at the same byte count; the rebuild differs only
in the Java gate fix.

The drive: harness86 (an android-34 clone of
harness81) on port 6124, verified free before boot;
dumpsys package read versionCode 129 before the
drive. scratch/stub_03686.py served the door on
18286 through adb reverse (SSE for the streaming
parent run, one JSON body for the child's
stream-off door), seeded as provider p-stub86 with
model stub/file-model. In a Code thread, the
message "Please delegate this to a subagent
DELEGATE-PROOF" produced, on the wire,
parent-turn-1 (the stub answered with a task call),
child-turn (the child door answered CHILD ANSWER
86), and parent-turn-2. The records then read:

- files/subagent_runs.json: child sub-1798385440081-1,
  parent_run_id t1798385436713 (the parent thread),
  name "Proof delegate", status completed, output
  "CHILD ANSWER 86".
- files/runs.json: the child record
  sub-1798385440081-1, state done, parentRun
  r1798385436985-1, report "CHILD ANSWER 86"; the
  parent record r1798385436985-1, state done,
  children [sub-1798385440081-1], report "Parent
  received the delegate answer: CHILD ANSWER 86".
- The screen (capture 3-parent-reply-fixed) shows
  the Proof delegate card with CHILD ANSWER 86, the
  work summary at 2 of 2 steps, and no failure line.

Gates on this branch: cargo test --workspace exit
0 (1745 passed, 0 failed, 112 suites), clippy
--workspace --all-targets exit 0, fmt --check exit
0, full-tree javac exit 0 (394 classes; re-run
clean after the gate fix).

## Honest gaps and deliberate differences

- The child door speaks the chat completions wire
  only. The original's provider layer also covers
  its other wires; a child whose provider record
  names another wire is not served in this build,
  and the door keys at begin come from the one
  provider record the run resolved.
- A child cannot park an approval question: it has
  no user to ask (ask_user is excluded by name, as
  in the original). Its inner calls pass through
  the parent registry's own policy and approvals
  path with the class filter on top; an inner call
  the parent's ladder would park for the user
  cannot be answered from inside a child and comes
  back as that call's error. The original lets
  inner action tools use their own gates the same
  way; the visible difference is that our ladder's
  parked asks surface as errors inside a child
  instead of prompts.
- Background results are delivered in this build
  through subagent_status and subagent_wait: the
  parent model reads the finished child's report
  when it asks. The runs manager carries the
  original's pending/acknowledge pair for a
  between-requests delivery pass, but that pass is
  not wired into the parent loop yet, so a
  background child's answer is not pushed into the
  parent conversation unasked. The Tools screen's
  child runs list and the subagent_status tool both
  show it.
- The task tool's `agent` argument (a named
  profile in the original) is accepted and carried
  on the record's name line only; it does not
  change the child's tool set or prompt in this
  build.
- The child run's parent link is the parent
  thread id in the subagent store (parent_run_id)
  and the parent run id in the RunStore record
  (parentRun); the two stores name the link at the
  grain each already used.
- The floating deck and any dedicated subagent
  screens from the original are not built; the
  family's surfaces are the Tools section, the
  delegate card in the run view, and the run
  records, which is where this tree already puts
  its other families.

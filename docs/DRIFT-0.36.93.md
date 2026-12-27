# DRIFT 0.36.93: scheduled automations as saved workflows

Parity item KG35: "Scheduled automations as saved
workflows absent." Built on the phase1-chat-apk head at
0.36.52 (3fa9d74). This release closes KG35 in the
ledger (open count 55 to 54) and records the U21
reading without closing U21.

## The original, read this cycle

Sources: the original's repowiki 62-scheduled-automations,
the automation package file list, and our
MAPPING-LEDGER 1.4 and Part 2.

- A saved automation is one AutomationTask: title, ONE
  prompt, project, provider and model, an optional
  checkCommand, maxAttempts (coerced 1..20), a schedule,
  an enabled flag, nextRunAt, last status and message,
  an optional GitHub push preset, a target chat, an
  unmetered-only flag, the in-flight AutomationRun, and
  lastFinishedOccurrence. It is not a multi-step
  workflow: the body is a single agent prompt run, or
  the push preset instead of the prompt, followed by
  the optional verification loop (check command through
  ShellTool, 600 second timeout, failed checks retry
  with the output tail as feedback, pass is PASSED,
  exhaustion is BLOCKED).
- Schedules are exactly MANUAL, ONCE, HOURLY, DAILY.
  No cron and no arbitrary interval; the original's own
  wiki flags its "cron-like" feature wording as a gap.
  HOURLY is a one hour periodic WorkManager job, DAILY
  a 24 hour periodic job at a local hour and minute,
  ONCE a one-time job at a set instant, MANUAL nothing.
  Run now is a separate work name with KEEP so a double
  tap cannot enqueue twice.
- Runs are occurrence-safe: one at a time under a
  mutex, the run record persisted before any agent
  call, one history row per occurrence (capped at 200),
  recovery after restart decided from the persisted run
  plus the chat record (START, RESUME, FINISHED,
  CANCELLED, REVIEW), a busy target chat retries instead
  of competing, and failures land as BLOCKED with a
  plain message. The editor is an Automations screen
  (Tasks and History, project filter, summary card)
  plus a composer schedule sheet and an AI planner that
  drafts a task from plain words.

## U21 disposition

Whether the original's automations can invoke a named
skill as a step: NO, and there is nothing to port. A
full-text search of the original's automation package
(all seven Kotlin files) finds no skill reference at
all. The step vocabulary is exactly the agent prompt,
the GitHub push preset, and the check command. The
ledger row stays OPEN as a KNOWN GAP with this reading
recorded in the row. Our Playbook step (below) is a
deliberate extension of ours, not a port, and it does
not close U21.

## What shipped

- New crate core/29-automations (pa-automations), one
  job per file: model.rs (Workflow, Step, AutoSchedule,
  WorkflowRun with per-step StepRun records, the act
  log), timecalc.rs (local-time calendar math),
  store.rs (the JSON store in the standing jobs
  pattern: temp file plus rename, drop-with-a-note
  loads), schedule.rs (schedule words, the due rule,
  next-due reads), runplan.rs (the run state machine:
  begin, step prompts, step outcomes, the check retry
  loop, blocked-start recording), lib.rs (create,
  update, pause, resume, delete, validation, the state
  JSON, Beacon event names).
- A workflow is a name, an ordered list of steps, and
  one schedule attachment. Steps: Prompt (the original's
  task prompt), Check (the original's checkCommand with
  max attempts, coerced to 1..= the named cap; a failed
  check with attempts left relaunches the step with the
  failure as feedback), and Playbook (invoke a named
  playbook from the skills catalog; ours alone, see
  U21). Schedules: Manual, Once, Hourly (anchored at
  the armed instant, the original's save-plus-one-hour
  rule carried in the record), Daily, and Weekly.
  Daily and Weekly are the standing jobs shapes.
- Validation mirrors the original's save: blank name,
  blank prompt or command, a step-less workflow, an
  out-of-range time, a weekly schedule with no days,
  and an enabled once workflow in the past are all
  refused in plain words. Edits and deletes are refused
  while that workflow's run is in flight. One workflow
  run at a time in the whole store; a start refused for
  a reason about the workflow itself is recorded as a
  blocked run in the history with its reason, never
  dropped silently.
- A run is a sequence of ordinary agent runs: the shell
  driver (Automations.java) opens each step as a fresh
  Code thread under the active Pro through MainActivity
  EXTRA_RUN_TEXT, the exact path a typed Code message
  takes, so every step rides the approvals ladder and
  produces an ordinary run record. The store holds no
  approval state; a step whose run waits for approval
  reads "Waiting for approval" and stays the current
  step until its record settles. The driver advances
  the run from Home and Automations resumes. No
  background execution is promised: due checks happen
  when the app opens, a late run says so in its record,
  and no run carries a time limit kill switch.
- New named settings in core/01-config:
  automations_enabled (true), automations_max_workflows
  (50), automations_max_steps (20),
  automations_name_max_chars (80),
  automations_step_text_max_chars (2000),
  automations_check_attempts_cap (20),
  automations_history_max (200),
  automations_check_interval_ms (60000).
- JNI surface in app-core/src/automations_jni.rs
  (state, save, pause, resume, delete, start run,
  launch due, record step link, step outcome), declared
  in Core.java. Diag lines from this surface are generic
  and carry no workflow names or step text.
- Shell: AutomationsActivity (the workflow list with
  steps, schedule words, last outcome, and next due;
  the run history with per-step outcomes and step-run
  thread links; Run now, Edit, Pause or Resume, Delete
  with confirmation; a New workflow editor that walks
  name, steps added one at a time as Prompt, Playbook
  from the catalog, or Check with attempts, then the
  schedule), Automations.java (the due launcher and the
  step driver), the Home tools "Scheduled tasks" row
  now opens this surface instead of the Phase 6 slot
  page, and Home resume advances any in-flight run and
  checks for a due workflow.

## The 0.36.53 join (the landing finisher wires this)

0.36.53 (standing jobs and the schedule store) is not
in this branch's base, by design. The join is:

1. One scheduler: a workflow's Daily and Weekly
   schedule attachments serialize byte-identically to
   pa-standing-jobs Schedule (a store test pins the
   JSON), the due rule is the same rule, and the due
   check cadence is a named interval on both sides
   (automations_check_interval_ms here,
   standing_jobs_check_interval_ms there). At landing,
   HomeActivity.onResume calls
   StandingJobs.launchDueIfAny and
   Automations.launchDueIfAny side by side (standing
   jobs first), plus Automations.advanceIfAny; both
   drivers already refuse to launch while their own
   step or job launch is in flight, and the automations
   driver skips its due launch while a workflow run is
   active. No second scheduler, timer, or service is
   introduced by either side.
2. Once, Hourly, and Manual have no standing-jobs
   counterpart yet; they stay in the automations
   attachment and its due check until the standing jobs
   Schedule grows them. That is a deliberate, recorded
   difference, not a second engine: the due rule and
   the launch path are shared.
3. One run path: both features launch ordinary agent
   runs through MainActivity EXTRA_RUN_TEXT on fresh
   Code threads. Nothing in this release adds an
   execution engine.

## Deliberate differences from the original

- Step list instead of a single prompt body: the
  ledger item itself names the target "saved
  workflows", and David's Phase 21 shape is workflows
  of steps. The original's one task maps to a one-step
  workflow with no loss; its check command maps to a
  Check step; its GitHub push preset has no step kind
  here (a prompt step can ask for a push through the
  normal tools and ladder; a dedicated push step is
  not built, recorded as a gap below).
- The check step runs as an agent step whose prompt
  carries the command, rather than a direct ShellTool
  call with a 600 second timeout after the run: our
  shell has no device-shell seam outside a run, and
  routing the check through a run keeps it under the
  same approvals ladder. The retry shape (attempts,
  feedback on retry) is the original's.
- No WorkManager, no foreground service, no
  background execution: ours runs due work on the next
  app opening, the standing jobs rule, stated plainly
  on the surface. The original's occurrence safety is
  kept (armed-from plus last-covered instants, the run
  record written before any step launches, one run at
  a time); its WorkManager retry and network
  (unmetered-only) machinery is not ported.
- No AI planner and no composer schedule sheet in
  this release: the editor is manual, in the MyCo
  dialog shape the other surfaces use. The original's
  automation_create, automation_list, and
  automation_manage agent tools are not built here;
  workflows are managed on the surface. Recorded as
  gaps below.
- Weekly exists here and not in the original (it
  reaches weekly only as a daily repeat); kept because
  standing jobs already speak it and the join needs
  one vocabulary.

## Gates

- Local, this VM: pa-automations 23 tests and pa-config
  76 tests pass; clippy on pa-automations clean; cargo
  fmt clean; full-tree javac exit 0 with 396 classes,
  log read directly. The local full workspace test run
  could not finish: this VM's home disk hit its quota
  (os error 122) under the parallel campaign lanes
  (221G of 250G used, almost all other lanes' target
  dirs), so the full gate set runs on the server
  against a hash-verified identical tree, the accepted
  gate of record for this campaign.
- Server gates (gate of record, tree hash-verified
  identical to commit 44336e7: 1,085 files, sorted
  sha256 manifest
  405a9c9aa87ba1960f0ff99c1094f182b68fc1c545adc9b3b0
  cc5e76564f25e9): cargo test --workspace exit 0,
  1,722 passed, 0 failed, 112 suites; cargo clippy
  --workspace --all-targets exit 0; cargo fmt --all
  -- --check exit 0; full-tree javac exit 0, 396
  classes.
- Server release build from the same tree: APK
  142,285,136 bytes (cap 146,800,640), sha256
  058e2ed6181f57eb31da6ac2aa85ca777e49439e15fb36f8
  48ab2eb27e0fce87, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b843
  8f8bd45ec85cb7d unchanged, readelf sweep clean on
  all 8 native libraries, strings sweep zero hits
  for AndroidHarness and Sanuu7 across classes.dex
  and every .so.

## Proof

Emulator harness93 on ubuntu-server, adb port 6194,
APK installed over the cloned AVD and verified by
dumpsys before any capture: versionCode 136,
versionName 0.36.93. Captures in
app-captures/captures/kg35-*.png.

- The Scheduled tasks row in the Home tools list
  opens the Scheduled automations surface
  (kg35-01: explanation text, New workflow button,
  empty state).
- A workflow was created end to end in the real
  editor: name "Morning", step 1 a prompt step
  ("Note"), step 2 a check step ("ls", 3 attempts),
  schedule Daily at 8:00 AM. The saved workflow is
  listed with its schedule words, its numbered
  steps, "Last run: Not run yet", "Next due:
  tomorrow at 8:00 AM", and Run now, Edit, Pause,
  Delete actions (kg35-02).
- Run now launched step 1 as an ordinary Code
  thread through MainActivity (kg35-04: the step
  thread, provider "stub/crew"). The run record was
  written before the step launched and the Run
  history shows it step by step: "Morning - Running
  - Dec 27, 8:12 PM (by hand)", "1. Prompt: Note:
  running", "2. Check: ls: pending", and the card's
  Last run reads Running (kg35-03).

PHONE-PROOF remainder: the emulator's stub provider
answers "Model failed to load." and never settles
the step's run record, so the settled step outcome
(Finished, Failed, or Blocked), the second step
launching after the first settles, and a scheduled
(daily) start could not be proven on the emulator.
End test on the phone, with a working model:
1. Open Tools, then Scheduled tasks. Confirm the
   surface and the New workflow button.
2. Create a workflow with two prompt steps and a
   Daily schedule one minute ahead of the next app
   opening; save it and confirm it lists with its
   schedule and next due.
3. Tap Run now. Confirm step 1 opens as a Code
   thread, finishes, and step 2 then opens on its
   own. Back on Scheduled automations, confirm the
   Run history shows both steps Finished and the
   run Finished.
4. Close the app, wait past the daily time, reopen,
   and confirm the scheduled run started on opening
   and its record says it ran late.
5. Run a workflow whose step needs approval and
   confirm the step waits for approval on the same
   ladder as a live run, and the history shows it
   waiting, then settles after the decision.

## Honest gaps

- The GitHub push preset step kind is not built (see
  Deliberate differences).
- The agent tools from the original's Part 2 group
  (automation_create, automation_list,
  automation_manage, and the reminder, alarm, and timer
  names) are not built in this release; KG35's row is
  the saved-workflow feature, and the tools group rides
  the tools sweep. The ledger row for those names is
  MAPPING-LEDGER Part 2, not KG35.
- The AI planner and the composer schedule sheet are
  not built.
- A workflow run whose step is waiting for approval
  advances only when the app next resumes to a surface
  that runs the driver (Home or Automations); there is
  no background watcher, by the no-background rule.
- Steps run one thread each, sequentially; a step
  cannot target an existing chat the way the original's
  targetSessionId can.

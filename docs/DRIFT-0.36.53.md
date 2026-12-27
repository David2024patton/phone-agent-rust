# DRIFT 0.36.53: standing jobs and the schedule store

Phase 21 step 3 (docs/PHASE-21-ASSISTANT.md), built on the
phase1-chat-apk head at 0.36.33 (6d89955). This release
closes no parity ledger item and does not touch the
ledger. The morning brief lane (0.36.52) is a separate
branch; this store is the real fill behind the brief's
standing job interface, and the two combine at landing.

## What shipped

- New crate core/29-standing-jobs (pa-standing-jobs),
  one job per file: model.rs (Job, Schedule, LastRun,
  the act log, plain-words schedule rendering),
  timecalc.rs (pure local-time calendar math from an
  epoch instant plus a UTC offset), store.rs (the JSON
  store, load and save in the approvals store pattern),
  parse.rs (the plain-words creation grammar and the
  playbook slug), due.rs (the due rule, launch marking,
  outcome recording, the run prompts, the brief line,
  the list state shape), lib.rs (the module rules, the
  Beacon event names, create, pause, resume, delete).
- The store holds exactly what the step allows: job
  name, playbook reference (name and source), schedule
  (daily or weekly, a time, weekday list where weekly),
  enabled flag, last-run pointer (due instant, start,
  late flag, thread id, run id, outcome), plus the act
  log the step requires (created, paused, resumed,
  deleted, launched, each with its time). A job body is
  an existing core/13-skills playbook; there is no
  second job format. The module holds no approval
  state of any kind.
- New named settings in core/01-config:
  standing_jobs_enabled (true),
  standing_jobs_check_interval_ms (60000),
  standing_jobs_max_jobs (50),
  standing_jobs_name_max_chars (80),
  standing_jobs_task_max_chars (500).
- JNI surface in app-core/src/jobs_jni.rs (state,
  parse, create from words, create for a playbook,
  pause, resume, delete, launch next, record link,
  record outcome, brief JSON), declared in Core.java.
  Diag lines from this surface are generic and carry
  no job names or task words.
- Shell: JobsActivity (the Standing jobs surface:
  plain-words creation card that writes the task as a
  playbook through the existing save and points the
  job at it, a Pick a playbook flow over the existing
  catalog with a day and time pick, the jobs list with
  schedule in plain words, last outcome with a late
  note, next due, and Pause, Resume, Delete, and Open
  last run), StandingJobs (the due check and launch,
  and the outcome sync), a Jobs door in the home
  drawer, and a due check on HomeActivity resume.
- A due job starts as an ordinary agent run: a fresh
  thread under the active Pal, marked as a Code
  thread, which is the marking that routes the send
  through AgentRunner, the agent loop, and the
  approvals ladder (the plain chat runner writes no
  run record and runs no tools). The run prompt names
  the job and playbook and states the due time; the
  late variant states the job came due while the app
  was closed and is running now, on the next opening.
  No background execution is promised or claimed
  anywhere: the empty state and the module docs say
  jobs run only while the app runs.
- The brief wire: nativeJobsBriefJson returns the
  brief line for the next due or due-now job plus the
  names of jobs due now, in the shape the morning
  brief interface reads.

## Gates

- Server gates on ubuntu-server, run against the
  identical tree (rsync verified), because this VM sat
  at load average 57 to 68 from the parallel campaign
  lanes and the local workspace test run could not
  finish here; the local targeted runs for the new
  crate and config passed (pa-standing-jobs 18 tests,
  pa-config 61 tests). Server: cargo test --workspace
  exit 0, 1504 passed, 0 failed; cargo clippy
  --workspace --all-targets exit 0; cargo fmt --all --
  --check exit 0. Logs: scratch/test-0.36.53-server.log,
  clippy-0.36.53-server.log, fmt-0.36.53-server.log.
  The first server test attempt failed at link time on
  broken llama host library symlinks in an old scratch
  dir; this lane's own copy (smoke-libs-53) fixed it
  and the rerun passed in full.
- Full-tree javac on this VM, log read directly:
  exit 0, 369 classes, 8 pre-existing warnings.
  Re-run after the final shell change: exit 0 again.
- Server release build on ubuntu-server (the build
  tree lives on the RAID offload area; the server root
  disk filled to 100 percent twice during the campaign
  from all lanes' trees, which killed two early build
  attempts before the move): APK 140,228,867 bytes,
  under the 146,800,640 feed cap, sha256
  6a7634361452875bd86b8cd7af3a47396342e491ae30745e9c4d31cab9a8a1d7,
  versionCode 97, versionName 0.36.53, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged. Readelf sweep: all 8 native libraries
  present, ELF64 AArch64, every NEEDED entry a system
  library or a shipped library.

## Emulator proof (harness53, adb port 5700)

dumpsys verified versionCode 97, versionName 0.36.53
before captures. A local stub provider (scratch/
stub_03653.py, model stub/file-model, reached through
adb reverse) powered the runs; receipts in
scratch/proof-0.36.53/ (final standing_jobs.json,
runs.json, the stub wire log) and captures
jobs53-01 through jobs53-12 in app-captures/captures/.

- Creation in plain words: "every day at 10:42, check
  my week and tell me what is waiting" listed as Daily
  at 10:42 AM with the right next due, its task written
  as the playbook check-my-week-and-tell-me. A weekly
  job read "Every Monday at 8:00 AM", next due Monday,
  December 28. The Pick a playbook flow created a job
  on the bundled app-calendar playbook, Every Friday
  at 8:00 AM (store schedule days [4], minute 480).
- Due launch: three daily jobs crossed their due
  times and launched as ordinary agent runs, each
  producing an ordinary run record (state done), and
  each job's last outcome synced back to Finished
  with its run id in the store.
- On time: the 11:00 job launched at 11:00:29, inside
  one check interval, late flag false, and its run
  prompt reads "This job came due Saturday, December
  26 at 11:00 AM."
- Late, app closed: the 11:06 job was force-stopped
  past, the emulator clock was jumped to 11:12, and
  on the next opening the job launched at once, late
  flag true, and its run prompt and thread record
  read "came due Saturday, December 26 at 11:06 AM
  while the app was closed, so it is running now, on
  the next opening, later than its schedule" (capture
  jobs53-11-late-run.png).
- Fenced action: the drive-fenced job's run called
  set_alarm; the run record shows the step classified
  world_acting at rung 1 with approval blocked and
  proof refused, so the job stopped at exactly the
  ladder rung a live run stops at, and the run then
  completed on the refusal. The job store holds no
  approval of its own.
- Pause, resume, delete: driven on the Monday job;
  the store act log records paused, resumed, and
  deleted in order, and the row showed Paused while
  paused (capture jobs53-07-paused.png).

## Honest gaps

- If a launched run cannot start at all, the job's
  last outcome stays "Running". Found in proof: the
  first due job launched while the adb reverse to the
  stub had dropped, the model load failed, no run
  record was ever written, and the outcome sync,
  which reads run records only, had nothing to sync.
  The fix needs a start-failure hook in the launch
  path; it is not in this release.
- The ladder drive proves the block at rung 1 from
  the run record; the set_alarm tool is also absent
  from this surface's active tool set, so a separate
  drive of a user granting the card and the action
  then running was not exercised here.
- The picker creation flow offers Every day or one
  weekday; a job on several weekdays is created
  through the plain-words flow (the store and parser
  carry the full weekday list).
- The morning brief combination is unproven at this
  base: the 0.36.52 branch did not exist here, so the
  brief line is proven through the native brief JSON
  and the state shape only.
- The dictated-words creation flow (speaking the job
  into the creation field) is a phone proof for
  David's end test, not driven here.
- Local full cargo gates were not run to completion
  on this VM (campaign load, above); the server gates
  on the identical tree stand in for them.

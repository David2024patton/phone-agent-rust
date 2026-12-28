# DRIFT 0.36.52: Phase 21 step 2, the morning brief

## What shipped

Phase 21 step 2 from docs/PHASE-21-ASSISTANT.md: once
a day, at the time held in the named setting
assistant_brief_time, the Assistant home shows a
brief card as its first card. This release closes no
parity ledger item; docs/PARITY-LEDGER.md is
untouched.

The brief, in core/29-brief (new crate pa-brief, tiny
one job files):

- model.rs: the input facts (run facts, waiting asks,
  the active Pro's name and starters, playbook names)
  and the brief shape (date, Pro name, lines, speech
  text, starters, the empty flag, assembled time).
- schedule.rs: the StandingJobs interface plus the
  pre step 3 source. PlaybookSchedule reads the
  playbook list and reports none scheduled, with the
  playbook count so the line is checkable. The step 3
  schedule store swaps in behind the same interface;
  no schedule store is built here.
- assemble.rs: the due check (switch on and the brief
  time reached), the since the last brief filter (a
  run that ended at the watermark is not repeated),
  outcome naming (finished, failed, stopped,
  interrupted; an interrupted run is named with its
  last step), waiting approvals counted and named by
  kind with the kind word validated against
  core/12-approvals action classes, the caps, and the
  speech text. An empty store produces the honest
  empty brief: "Nothing new since the last brief, and
  nothing is waiting." Unit tests cover both spec
  gates: the seeded brief naming runs and the waiting
  count, and the honest empty brief.
- store.rs: the one small brief store: the last
  brief, its date, and the watermark. A stored brief
  for today is served as stored; reassembly is the
  named Rebuild brief action, never a silent refresh.

Settings (core/01-config, all named, nothing hard
coded): assistant_brief_enabled (default on),
assistant_brief_time (default "07:30"),
assistant_brief_max_runs (8),
assistant_brief_max_approval_kinds (6).

Waiting asks: the persisted open ask surface is a run
record parked in waiting_approval. AgentDriver stamps
waitingKind (the action class word from
core/12-approvals, or "plan") and waitingTool on the
record when an ask parks; app-core brief_jni counts
those records as the waiting approvals and names them
by kind. Older records without the stamp read as a
plain approval ask.

Shell wiring:

- app-core brief_jni.rs: nativeBriefJson (the stored
  brief for today, else assemble when due),
  nativeBriefRebuildJson (the named reassembly
  action; it still honors the switch and the brief
  time), and the brief settings accessors. The wire
  fails closed and quiet: bad input, the switch off,
  or the time not reached answers show:false with a
  plain words reason on the diag channel.
- BriefInput.java gathers the facts from existing
  stores only: run records from RunStore, the active
  Pro's name and starters from Pals, playbook names
  from the skills catalog. The local date and minutes
  of day ride in because the core is clock free.
- BriefCard.java renders the card: title with the
  brief's date, the Pro line, the brief lines,
  "Read it to me" speaking the speech text through
  TtsSpeaker (the shell side of core/06-voice-out,
  the same path the reply speak button uses; an
  unavailable speaker answers with its plain words
  reason in a popup), "Rebuild brief", and the active
  Pro's starters under the brief. HomeActivity adds
  the card first in Assistant mode. VoiceActivity
  carries the settings card (the switch plus the
  brief time).
- Telemetry: brief_shown, brief_rebuilt, brief_spoken
  pulses, event names only, through Core.nativePulse
  to the Beacon collector. No brief text ever rides a
  pulse. Diag notes from the crate ride the app diag
  channel.

## Gates

- cargo test --workspace (server tree, identical
  code): 1,494 passed, 0 failed, exit 0. Log:
  /home/server/workspace/phone-agent-rust/test-0.36.52.log
  read directly. New coverage includes the two spec
  gate unit tests in core/29-brief (seeded brief,
  honest empty brief), the schedule source test, the
  store tests, and the config defaults test.
- cargo clippy --workspace --all-targets (server
  tree): exit 0. cargo fmt --check (server tree):
  exit 0.
- Full tree javac (local, log read directly at
  scratch/javac-0.36.52.log): exit 0, 372 classes, 8
  warnings, all pre-existing kinds (bootstrap class
  path plus the androidx annotation scope warnings).
- The local cargo test --workspace run on this VM did
  not finish under the parallel campaign load; the
  server run on the identical tree is the gate of
  record, the same shape as 0.36.38, 0.36.39, and
  0.36.51. The local clippy and fmt runs were queued
  behind the same shared cargo lock and likewise rest
  on the server pass.

## Server release build

- build-0.36.52.sh on ubuntu-server (the
  build-0.36.39.sh pattern). The first two attempts
  failed on the server root disk filling to 100
  percent (a tract-linalg compile, then the zipalign
  step); the build tree was moved to the RAID at
  /mnt/alphaflux-data/lulu/pa52/tree with the target
  dir and temp dir on the RAID, and the build then
  ran clean. The root tree copy was removed; other
  lanes' trees were not touched.
- APK 140,151,043 bytes, sha256
  9a57820aefb4413f273f0949d13a1dec44d6ee1d4bac15220208b6cb074e3cd2.
- versionCode 96, versionName 0.36.52 (aapt badging
  and dumpsys after install).
- Signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.
- All 8 native libraries present; readelf sweep
  clean: every NEEDED entry is one of the shipped
  libraries or a system library (libm, libdl, libc).

## Emulator proof (harness52, port 5690, ubuntu-server)

Own AVD clone harness52 at /mnt/alphaflux-data/lulu/emu52,
left running. The APK installed clean; dumpsys read
versionCode 96 before any capture. The emulator clock
read 10:17 UTC on 2026-12-26, past the 07:30 default
brief time, so the brief was due on open.

- Seeded drive (captures 52-1 and 52-2): runs.json
  seeded with a finished run (seed-run-alpha), an
  interrupted run (seed-run-beta, last step 4), and a
  record parked in waiting_approval (seed-run-wait,
  waitingKind world_acting, waitingTool send_message).
  First open (capture 52-1): the startup sweep, which
  is pre-existing harness law from 0.36.11, had swept
  the parked record to interrupted because its process
  was dead, and the card named it so, with
  "Approvals: nothing is waiting." The waiting record
  was then restored into the store while the app
  process stayed alive and the card's own Rebuild
  brief action reassembled the brief (capture 52-2):
  "Run seed-run-beta was interrupted at step 4.",
  "Run seed-run-alpha finished.", "Approvals: 1
  waiting: world acting (send_message).", and
  "Standing jobs: none scheduled. 11 playbooks are
  saved, and playbooks carry no schedule yet." The
  card is titled "Morning brief, 2026-12-26" and reads
  "From Alpha83, your Assistant." (the clone has no
  named active Pro, so the brief used the crate's
  designed fallback name), with the Read it to me and
  Rebuild brief actions showing.
- Empty drive (capture 52-3): runs.json and
  brief.json removed, Rebuild brief tapped. The card
  shows the honest empty brief: "Nothing new since
  the last brief, and nothing is waiting.", "Runs:
  nothing finished or was interrupted since the last
  brief.", "Approvals: nothing is waiting for your
  answer.", and the same standing jobs line. No
  padding.
- Captures are committed in
  app-captures/captures/52-1..52-3.

## Honest gaps

- The spoken form is David's phone proof, per the
  spec gate: "Read it to me" is wired through
  core/06-voice-out's shell speaker, but no speech
  was produced or claimed on the emulator, where the
  voice door is not real.
- A waiting approval only reads as waiting while the
  process that parked it is alive. A parked record
  left by a dead process is swept to interrupted at
  startup by the pre-existing sweep, and the brief
  then names it as an interrupted run. That is the
  harness's standing rule, surfaced by the seeded
  drive and recorded here, not changed in this
  release.
- The brief assembles in the Assistant home drawer
  surface, which is where HomeActivity builds the
  Assistant body in this build; the captures show it
  there, as the first card of that body.

Parked as a draft for the coordinator. No ready, no
merge, no publish.

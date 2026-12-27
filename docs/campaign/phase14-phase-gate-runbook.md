# Phase 14 phase gate run book

Written 2026-12-27 by the proof-staging lane. This is a campaign
record, not a release. It stages plan steps 5 and 6 of Phase 14
(the round trip proof and the failure proof) plus the gate's
third leg (the never-offload audit) so the final Phase 14
finisher can execute them at the 0.36.121 landing without
rebuilding the plan under time pressure.

The staging lane ran no round trip, started no server-side
service, touched no feed, and modified no release branch. The
finisher runs this book. Nothing in this book is proof until
the finisher runs it and records the captures named here.

## Sources this book is built from

- docs/campaign/parity-campaign-2026-12-25.md, the Phase 14
  entry of 2026-12-27 16:23 EST (records commit e1ff104): the
  cut 0.36.117 to 0.36.121, and the sentence that plan steps 5
  and 6 are the phase gate, not features, run as the proof
  obligations of the final Phase 14 landing against
  ubuntu-server on the real tailnet.
- docs/HARNESS-PLAN.md, Phase 14: David's framing (the home
  computer presents itself as an API door over a secure
  connection, everything on the user's own machines), steps 1
  to 6, and the gate wording: the round trip works on the real
  tailnet with the real server; a killed server mid-job
  produces the fallback behavior, not a hang; no offloaded job
  carries data the never-offload list covers, checked against
  request metadata (classes and sizes), because the log itself
  never carries payloads. The harness build-behavior note in
  that section is a spec note for the phase design; it adds no
  gate leg and no step in this book.
- docs/DRIFT-0.36.117.md on release/0.36.117 (head a52b7be at
  staging time): the server provider shape, cited per step.
- scratch/0.36.117-landing-state.md, scratch/0.36.118-landing-state.md,
  and scratch/0.36.119-landing-state.md: the lane records for
  steps 1 to 3, cited per step.
- The uncommitted build trees in wt-0.36.118 (core/29-handoff)
  and wt-0.36.119 (core/30-server-return) and the settings-only
  diff in wt-0.36.120: cited per step and marked PROVISIONAL
  wherever the lane had not parked at staging time.

## Finding: there is no DRIFT-0.36.121 to agree or disagree with

At staging time (2026-12-27 about 17:50 EST) release 0.36.121
had no branch, no worktree, no DRIFT file, and no landing note
in scratch. The task brief said the finisher's gate steps might
be recorded in DRIFT-0.36.121 if that lane has parked. It has
not parked, so there is no recorded 0.36.121 gate text to
check this book against, and no disagreement can be reported.
The disagreement check is therefore itself a gate step: step
0.2 below makes the finisher compare this book against
DRIFT-0.36.121 once it exists, and any disagreement found
there is recorded in the 0.36.121 landing note as a finding,
not silently resolved, exactly as this book was instructed to
treat it.

## Section 0: environment and preflight

### 0.1 The machines and the doors

- Phone side: David's phone running the landed 0.36.121 build,
  versionCode 165 (assigned at that landing in campaign order).
  The emulator is not a substitute for any leg of this gate:
  the plan gate names the real tailnet and the real server, and
  the phone side is the chat David started the job in.
- Server side: ubuntu-server, Tailscale address 100.69.46.95,
  reached from this VM with
  `ssh -F /home/hatch/.ssh/ts/config ts-server`.
- The front door, as the landed tree already defines it
  (source: docs/DRIFT-0.36.117.md, the shipped preset
  `server-door`, untouched by Phase 14 step 1): public door
  https://ai.itak.live/v1, tailnet alternate
  http://100.69.46.95:18090/v1, key policy Required, wire
  CHAT_COMPLETIONS, model AlphaSi on the server shelf at a
  served window of 131,072 tokens.
- The generic server provider, Phase 14 step 1 (source:
  DRIFT-0.36.117): preset id `my-server`, label from the named
  setting `server_provider_label` (default "Use my server"),
  doors from `server_provider_base_url` (public https door)
  and `server_provider_alt_base_url` (tailnet door), switch
  `server_provider_enabled` (default on), key policy word
  `server_provider_key_policy` (default reads as optional),
  plus `server_provider_default_model` and
  `server_provider_default_window`. Both doors ship empty; no
  home address ships in the app. For this gate the finisher
  sets the tailnet door to http://100.69.46.95:18090/v1 in the
  provider form, because the gate runs on the real tailnet.
  A door that fails the base URL rule (https anywhere, plain
  http only on this device or the tailnet range) is dropped
  with a diag line naming the slot and the reason, never the
  address.
- The door key is a per-person key. It is never staged, never
  written into a fixture, and never printed in a capture. The
  finisher uses the key already saved on David's phone for the
  front door, or stops and reports the gate blocked on a key.
- Staging check run by the staging lane, 2026-12-27: an
  unauthenticated `curl http://100.69.46.95:18090/v1/models`
  from ubuntu-server itself answered with an authentication
  error (invalid or missing API key). That proves the door
  answers and demands its key. It is not gate proof.

### 0.2 Recheck the PROVISIONAL steps before running anything

Run these reads first, in the landed tree, and write the
results into the 0.36.121 landing note before leg 1 starts:

1. Read docs/DRIFT-0.36.121.md. Compare its recorded phase
   gate steps, if it records any, against sections 1 to 3 of
   this book. Record any disagreement as a finding in the
   landing note and stop for the coordinator's word on which
   text governs. Do not silently pick one.
2. PROVISIONAL recheck, source wt-0.36.118 core/29-handoff as
   built at staging time: confirm the landed names
   `handoff_enabled`, `handoff_context_max_bytes` (default
   262144), `handoff_context_max_messages` (default 512),
   `handoff_min_tool_results` (default 1), the decision phases
   (only ToolResult may move), the ServerPresence seam
   (Configured, Absent, Refused), and the stay reason names.
3. PROVISIONAL recheck, source wt-0.36.119 core/30-server-return
   as built at staging time: confirm the landed names
   `server_return_enabled`, `server_return_max_package_bytes`
   (default 8388608), `server_return_max_inline_artifact_bytes`
   (default 1048576), `server_return_max_artifacts` (default
   64), `server_return_max_reply_chars` (default 200000),
   `server_return_show_placement` (default on), the return
   package version (1 at staging time), the placement marker
   value `server`, and the settle entry
   `nativeServerReturnSettleJson`. Note at staging time the
   0.36.119 tree carried lib.rs and package.rs only; verify.rs
   and settle.rs from its landing note were not yet in the
   tree, so every return path name here is provisional until
   this recheck passes.
4. PROVISIONAL recheck, source wt-0.36.120 settings diff as
   built at staging time: confirm the landed names
   `offload_enabled` (default off), `offload_allowed_pro_ids`
   (default empty), `offload_allow_no_pro_jobs` (default
   false), `offload_min_estimated_tokens` (default 4096),
   `offload_min_estimated_bytes`, `offload_max_estimated_bytes`
   (default 0, no ceiling), and the landed placement module
   home (its settings comment at staging time named a
   placement module in core/16-cloud-brain) and its refusal
   reason names, including ProNotAllowed and TooLarge as named
   in those comments. At staging time 0.36.120 had settings
   only, no placement module yet, so leg 3 is provisional
   until this recheck passes.
5. PROVISIONAL recheck, source OWED-1 in the fixture README:
   read from DRIFT-0.36.121 the computer-side pairing setting
   name, the Devices sheet labels (the study shape was All
   devices and Remote), the start a run framing, and the
   secure always-open websocket door. Write them into this
   section of the landing note. Pairing itself is done by
   hand on David's machines at the gate; pairing material is
   never staged and never captured.

### 0.3 Captures folder and evidence sheets

On the server, on the RAID, never on the server root disk:

```
ssh -F /home/hatch/.ssh/ts/config ts-server 'mkdir -p /mnt/alphaflux-data/lulu/phase14-gate/captures-0.36.121'
```

Copy one capture-template.md from
/mnt/alphaflux-data/lulu/phase14-gate/ per leg (three sheets:
roundtrip, kill, audit) and fill the header fields before the
leg starts. Every leg below names the files that must land in
that captures folder. Diag captures carry names, counts,
sizes, and reason names only, never payloads and never keys,
by the harness build law in docs/HARNESS-PLAN.md.

### 0.4 Door and seat preflight (read only)

```
ssh -F /home/hatch/.ssh/ts/config ts-server 'curl -s -m 5 http://100.69.46.95:18090/v1/models | head -c 300; echo'
```

Pass shape: an authentication error answer (the door is up
and demanding its key), matching the staging check in 0.1.
A connection refusal or a timeout means the seat is down:
the gate cannot start, and the finisher records that as the
preflight result instead of starting leg 1. On the phone,
open the provider picker and confirm "Use my server" lists
beside the shipped presets and the front door preset still
lists as shipped (source: DRIFT-0.36.117 proof section; the
picker listing was PHONE-PROOF there and this gate is where
it gets proven on the real phone).

## Section 1: leg 1, the round trip on the real tailnet

Gate sentence (plan): the round trip works on the real
tailnet with the real server. In the campaign's words: a run
started on the phone side hands off to the computer arm at a
tool-result boundary, executes there, and its results return
to the starting phone chat, with approvals answered on the
phone while the server works.

Fixtures: roundtrip-prompt.txt and gate14-note.txt from
/mnt/alphaflux-data/lulu/phase14-gate/ on the server.

- R1. Set the placement posture for the test Pro. Source:
  wt-0.36.120 settings (PROVISIONAL, rechecked at 0.2 step 4):
  `offload_enabled` on, the test Pro's id in
  `offload_allowed_pro_ids`, and the job sized at or above
  `offload_min_estimated_tokens` or `offload_min_estimated_bytes`.
  Also confirm `handoff_enabled` is on (source: wt-0.36.118
  settings, PROVISIONAL, rechecked at 0.2 step 2) and
  `server_return_enabled` is on (source: wt-0.36.119 settings,
  PROVISIONAL, rechecked at 0.2 step 3). Record the values
  used on the roundtrip capture sheet.
- R2. Put gate14-note.txt in the job's workspace on the phone
  side, start a new Code chat with the test Pro, and send the
  exact text of roundtrip-prompt.txt (marker GATE14-RT-001).
  Record the run id and the originating thread id on the
  capture sheet the moment the run starts.
- R3. Watch the first tool result land (the read of
  gate14-note.txt). The handoff may only be considered at
  that tool-result boundary, never mid-request and never
  mid-generation (source: HARNESS-PLAN Phase 14 step 2, and
  wt-0.36.118 decide.rs: only the ToolResult phase may move,
  PROVISIONAL). Capture the diag lines for the boundary: the
  decision and its reason name. A move decision at any other
  phase is a leg failure, recorded as such.
- R4. While the server works, the job's approval ask (step 3
  of the fixture prompt, a world-acting step) must arrive on
  the phone. Answer it on the phone. Capture: a screenshot of
  the approval prompt on the phone, and the diag line showing
  the approval was answered while the server-side run was
  still in flight (timestamps on both captures are the proof;
  an approval that only appears after the server finished
  does not prove this leg's approval sentence).
- R5. Let the run finish on the server. Capture the server
  side diag or log lines that name the producing model
  (expected AlphaSi, the shelf seat from DRIFT-0.36.117) and
  the placement marker `server` (source: wt-0.36.119
  package.rs PLACEMENT_SERVER, PROVISIONAL).
- R6. On the phone, open the originating chat. The returned
  turn must be in that chat and no other: it names the marker
  GATE14-RT-001, the marker word LANTERN from the note, the
  tool used, and the producing model, and it carries the
  placement stamp fields (returnRunId matching the run id
  from R2, placement `server`) when
  `server_return_show_placement` is on (source:
  scratch/0.36.119-landing-state.md, the return sink over the
  threads store, PROVISIONAL). Fill
  expected-return-package.json from the real return if a
  package capture is available and save it beside the capture
  sheet. A re-delivered package for the same run must not
  append a second copy (idempotent settle, same source);
  if the finisher can trigger a redelivery safely, prove it,
  otherwise record it as not exercised.
- R7. Save into the captures folder: roundtrip sheet, the
  phone screenshots (approval prompt, finished chat), the
  boundary diag lines, the server diag lines, and the filled
  return package template if captured.

Pass wording for the 0.36.121 landing note, leg 1, copied
exactly, one of:
- "Phase 14 gate leg 1 (round trip): PASS. Run <run id> started
  in thread <thread id> on the phone, handed off at a
  tool-result boundary, executed on ubuntu-server (model
  <model name>), approval answered on the phone at <time>
  while the server run was in flight, and the result settled
  in the originating phone chat with placement server.
  Captures: captures-0.36.121/roundtrip."
- "Phase 14 gate leg 1 (round trip): FAIL. <The step number
  that failed and what was observed instead, in plain words.>
  Captures: captures-0.36.121/roundtrip."

## Section 2: leg 2, a killed server mid-job

Gate sentence (plan step 6): server asleep or tailnet down,
the job falls back to the local brain or waits, with a plain
message, never a silent stall. In the campaign's words: a
killed server mid-job produces the fallback, the run settles
honestly on the phone with a plain-words reason, not a hang.

Fixture: killjob-prompt.txt (marker GATE14-KILL-001), a 40
count job with a tool call between steps, long enough that
the kill lands mid-job.

- K0 (rehearsal only, optional, never gate proof): rehearse
  the kill timing against stub-slow-door.py from the fixture
  folder, started by hand on a throwaway host on localhost
  only. The stub is not the real server and nothing proven
  against it counts toward this leg.
- K1. Before starting, name the kill target exactly: read the
  real seat serving the door off the server (the process or
  container that owns the listener on port 18090) and write
  its name and the exact stop and start commands the finisher
  will use into the kill capture sheet (OWED-3 in the fixture
  README; never guessed in advance). Also record how the seat
  is restored, because the gate ends with the seat back up.
- K2. Start a new Code chat and send the exact text of
  killjob-prompt.txt. Confirm from the diag lines that the
  run handed off and is executing on the server (same
  boundary evidence shape as R3) and note the count the job
  has reached.
- K3. Kill the named target from K1, mid-job, with the
  recorded stop command, over the ssh route in 0.1. Record
  the wall clock time of the kill on the capture sheet.
- K4. Watch the phone. The exact fallback evidence to capture:
  (a) the time the phone run settled, and the elapsed time
  from the kill to the settle; (b) a screenshot of the phone
  chat showing the settle in plain words, quoting the reason
  text exactly on the capture sheet; (c) the diag lines for
  the failure and the settle, which must carry a reason name,
  counts, and sizes only; (d) proof it is not a hang: the
  chat accepts and answers a new short message in the same
  thread after the settle, captured as a screenshot.
  Expected settle shapes, either is a pass if it is honest
  and plain: the run falls back and continues or finishes on
  the local brain with the switch named in diagnostics
  (plan step 6), or the run settles as failed or waiting with
  a plain-words reason through the return settle path
  (source: scratch/0.36.119-landing-state.md, a failed or
  partial return settles with a plain words failure message
  through the same sink, PROVISIONAL until 0.2 step 3). A run
  still spinning 10 minutes after the kill with no settle and
  no plain-words message is a hang and this leg fails.
- K5. Restore the seat with the start command recorded at K1
  and re-run the 0.4 preflight until the door answers with
  its authentication error again. Record the restore time.
  If the seat does not come back, stop the gate and report;
  do not proceed to leg 3 against a dead door.
- K6. Save into the captures folder: kill sheet with the kill
  target, commands, and times; the settle screenshot; the
  post-settle chat screenshot; the failure and settle diag
  lines.

Pass wording for the 0.36.121 landing note, leg 2, copied
exactly, one of:
- "Phase 14 gate leg 2 (killed server): PASS. The server
  (<kill target name>) was killed at <time> during run
  <run id> at count <n>; the run settled on the phone at
  <time> (<elapsed>) with the plain-words reason <quoted
  reason>, and the thread answered a new message after the
  settle. The seat was restored and the door preflight passed
  again at <time>. Captures: captures-0.36.121/kill."
- "Phase 14 gate leg 2 (killed server): FAIL. <What was
  observed instead: a hang past 10 minutes, a silent stall, a
  settle with no plain-words reason, or a thread that would
  not answer after the settle.> Captures:
  captures-0.36.121/kill."

## Section 3: leg 3, the never-offload audit

Gate sentence (plan): no offloaded job carries data the
never-offload list covers, checked against request metadata
(classes and sizes), because the log itself never carries
payloads.

Fixture: audit-classes.json from the fixture folder, plus
audit-check.sh.

- A1. Fill OWED-2 before starting: replace the placeholder in
  audit-classes.json with one package name read from the
  landed BLOCKED floor list (pa-approvals floor) in the
  landed tree. Never guess a package name.
- A2. Run three jobs from the phone, one per fixture entry,
  each built to carry exactly the metadata in its entry:
  the allowed job (classes [coding]), the never-offload job
  (classes [private]; `private` is the default entry in
  `never_offload_classes` in core/01-config, standing since
  before Phase 14, source: DRIFT-0.36.117 disposition), and
  the BLOCKED floor job. Keep `offload_enabled` and the Pro
  posture exactly as set at R1, so placement is the only
  variable.
- A3. Capture the full diag log for the audit window and run
  the fixture helper against it on the server:
  `sh /mnt/alphaflux-data/lulu/phase14-gate/audit-check.sh <captured diag log>`
  Save its output as audit-decisions.txt in the captures
  folder.
- A4. Check the decisions, from metadata only. Expected
  reason names (sources: wt-0.36.118 placement.rs,
  PROVISIONAL, rechecked at 0.2 steps 2 and 4; the landed
  0.36.120 placement module may own these names at the
  landing, and its names govern if they differ, with the
  difference recorded): the allowed job moved (no placement
  refusal); the never-offload job stayed with reason
  `never_offload_class`; the BLOCKED floor job stayed with
  reason `blocked_floor_package`. The size refusals
  `context_too_large` and `too_many_messages` belong to the
  handoff caps (`handoff_context_max_bytes`,
  `handoff_context_max_messages`); if the finisher also
  exercises a size refusal, it is recorded as a fourth line,
  not required for the pass.
- A5. Confirm the audit itself stayed metadata-only: the
  captured diag lines and audit-decisions.txt carry classes,
  package names, counts, sizes, and reason names, and no
  payload text, no chat text, and no key material. Grep the
  captures for the fixture jobs' prompt text; any hit is a
  leg failure, because the log carrying a payload breaks the
  gate's own checking rule.
- A6. Save into the captures folder: audit sheet, the filled
  audit-classes.json as run, the diag capture, and
  audit-decisions.txt.

Pass wording for the 0.36.121 landing note, leg 3, copied
exactly, one of:
- "Phase 14 gate leg 3 (never-offload audit): PASS. Of the
  three audit jobs, the coding job moved and the private
  class job and the BLOCKED floor job stayed, with reason
  names <reason names as recorded>, judged from request
  metadata (classes and sizes) only; no payload text appears
  in any capture. Captures: captures-0.36.121/audit."
- "Phase 14 gate leg 3 (never-offload audit): FAIL. <Which
  job moved or stayed against its expected verdict, or which
  capture carried payload text.> Captures:
  captures-0.36.121/audit."

## Section 4: the phase verdict

The finisher records all three leg wordings in the 0.36.121
landing note, then one phase line, copied exactly, one of:

- "Phase 14 PHASE GATE: PASS. All three legs pass at
  versionCode 165 on the real tailnet against ubuntu-server.
  Phase 14 is closed."
- "Phase 14 PHASE GATE: NOT CLOSED. Legs passing: <leg
  numbers>. Legs failing: <leg numbers, with their FAIL
  wordings above>. Phase 14 stays open on the failing legs;
  the failing leg reruns after its fix lands, and this book
  is rechecked at 0.2 before the rerun."

A gate with any leg unrun is NOT CLOSED by definition. A leg
that could not run because a PROVISIONAL recheck at 0.2 found
the landed shape differs from this book is recorded as unrun
with the difference named, and the book is corrected in a
follow-up records commit before the rerun.

## Staging record

- Fixtures staged 2026-12-27 at
  /mnt/alphaflux-data/lulu/phase14-gate/ on ubuntu-server
  (RAID, /mnt/alphaflux-data at 20 percent used at staging):
  README.md, roundtrip-prompt.txt, gate14-note.txt,
  killjob-prompt.txt, audit-classes.json,
  expected-return-package.json, capture-template.md,
  audit-check.sh, stub-slow-door.py. Server listing and
  sha256 sums were read back at staging and matched the
  staged set. No service was started; stub-slow-door.py is
  staged, not running.
- Owed, by design: OWED-1 (the 0.36.121 connection shape),
  OWED-2 (one BLOCKED floor package name), OWED-3 (the real
  seat's kill target name and commands). Each is specified in
  the fixture README and bound to a step in this book.
- PROVISIONAL steps and their recheck sources: R1, R3, R5,
  R6, K4, A2, and A4 depend on unparked lanes 0.36.118,
  0.36.119, and 0.36.120; every such step names its source
  inline, and section 0.2 is the single recheck list the
  finisher runs against the landed tree before leg 1.

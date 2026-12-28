# DRIFT 0.36.121: Phase 14 connection release (the Antigravity release)

## What was ordered

Phase 14's last feature release, from the campaign
cut filed at records commit e1ff104 (campaign note
2026-12-27 16:23 EST entry) and the Antigravity study
notes (docs/campaign/study-antigravity-2026-12-27.md):

- QR pairing between the phone and the user's
  computer, gated by a named on/off setting on the
  computer side.
- The Devices sheet shape: All devices / Remote,
  listing paired machines with their real connection
  state.
- The "start a run" framing, composing with the
  handoff rule (0.36.118) and the placement settings
  (0.36.120), never bypassing them.
- The secure always-open line: the websocket
  connection shape the earlier steps ride on, with
  honest reconnect behavior.

David's framing for the phase (HARNESS-PLAN Phase 14,
records f8e1b43): the user's home computer presents
itself to their own harness as an API door over a
secure connection, and it all stays local, on the
user's own machines, with no vendor cloud in the
middle.

This release closes no parity ledger item.
docs/PARITY-LEDGER.md carries no Phase 14 row (checked
on the base tree at a82c7ea), so no row flips and the
ledger count is untouched.

## What was built

### Named settings (core/01-config)

Fourteen `device_link_*` settings in the house
pattern, each with its named opt-out or cap read from
the settings file: `device_link_enabled` (master,
default on), `device_link_sheet_label` ("Devices"),
`device_link_all_label` ("All devices"),
`device_link_remote_label` ("Remote"),
`device_link_empty_text` ("No devices connected"),
`device_link_connect_label` ("Connect a Computer..."),
`device_link_pairing_hint` (the study's pairing
words), `device_link_pairing_payload_max_chars`
(2,048), `device_link_device_name_max_chars` (60),
`device_link_max_devices` (16),
`device_link_reconnect_base_delay_ms` (2,000),
`device_link_reconnect_max_delay_ms` (30,000),
`device_link_reconnect_max_attempts` (3), and
`device_link_run_frame_label` ("Started on"). Nothing
in the new module is hard coded; every value arrives
through `LinkConfig`.

The computer-side pairing setting itself is NOT one
of these, and that is deliberate: the Remote Control
on/off setting lives on the computer side, in that
side's own surface, and its safe posture is off until
the user turns it on there. What this release owns is
the phone-side enforcement of that posture, below.

### The new module: core/30-device-link (pa-device-link)

One job per file, debugging, linting, and telemetry
hooks from birth (every refusal and outcome carries a
plain words reason and a stable reason name; the
`events` module names the Beacon events, which carry
event names, counts, device counts, and reason names
only):

- `pairing.rs`: the shared pairing payload shape
  (`{v, device_id, name, door, remote_control,
  token}`) and the gate. Checks in order: master
  switch, payload size cap, JSON shape, version, the
  computer-side gate, required fields, name cap. THE
  PAIRING GATE: a payload that does not affirmatively
  carry `remote_control: true` is refused with reason
  `remote_control_off`; absent reads as off, which is
  the safe posture (off until the user turns it on,
  recorded here as the binding default). Proven by
  tests at this seam: off refuses, absent refuses, on
  pairs. Pairing material is credential material:
  `PairingToken` formats as `[redacted]` in both
  Debug and Display, the registry shape has no token
  field at all, and tests pin that neither the token
  nor the word token appears in the registry JSON, a
  frame Debug, or any refusal text.
- `registry.rs`: the paired device registry (JSON
  store shape; a corrupt document reads as empty plus
  a note, the house store pattern) and the Devices
  sheet model. Device states are `paired`,
  `connected`, and `unreachable`, moved only by real
  outcomes (pairing, line open, line drop, reconnect
  settle); the sheet reads state and never invents
  one. The sheet model carries the filter rows (All
  devices / Remote, the active one checked), a search
  match, device rows, the honest empty row only when
  the registry holds nothing at all, and exactly one
  connect row, always last.
- `line.rs`: the line shape. Frame kinds `hello`,
  `handoff`, `result`, `ping`, `pong`, `bye`, one JSON
  object per websocket message. The hello frame
  presents the pairing token to the computer side; the
  encoder drops a token set on any other frame kind
  rather than leaking it onto the line, and the Debug
  impl redacts it. The reconnect state machine: a
  drop marks the device unreachable in the registry
  at once and fails every in-flight run through the
  `HandoffFailureSink` seam with reason name
  `line_dropped` (settled runs are not failed after
  the fact), so a handoff settles through the existing
  failure text path instead of hanging. A handoff
  noted against a line that is not open is refused,
  never queued. Reconnect delays double from the
  named base, cap at the named max, and stop at the
  named attempt cap (defaults 2,000 ms, 30,000 ms,
  3 tries), at which point the line settles as
  unreachable. No silent retry loop.
- `runframe.rs`: the "start a run" framing.
  `frame_run` asks the `PlacementGate` seam first,
  with job metadata only (size class, Pro id, content
  class names; never payloads), then requires the
  device to exist and read `connected` from the
  registry's real state. The frame carries the run id,
  the originating thread id (the return path settles
  into that thread at its seam), the device id and
  name, the placement marker `remote` (the same marker
  word the return path stamps), the user-visible label
  from the named setting plus the device name, and the
  approvals rung string exactly as given. A test pins
  that a placement refusal (`never_offload` in the
  test) stops the frame with the gate's own reason
  name even for a connected device, and that the rung
  passes through unchanged: framing never lowers the
  ladder, and this module holds no approval state.

### The wire and the surface

- `app-core/src/device_link_jni.rs`: the thin Core
  wire following the drafts wire pattern. A slot holds
  the registry (persisted as `devices.json` under the
  app files dir) and the in-memory lines.
  `nativeDeviceLinkSheetJson(filter, search)` returns
  the sheet; `nativeDeviceLinkCommand` runs `pair`,
  `remove`, `line_open`, `line_drop`, `note_handoff`,
  `note_settled`, `reconnect_failed`, `reconnected`,
  and `start_run`. Results and diag lines carry device
  ids, counts, states, and reason names only; the
  pairing payload never appears in either. One honest
  adaptation: `start_run` receives the placement
  decision as command fields (`placement_allow`,
  `placement_reason`) adapted to the core
  `PlacementGate` trait, because 0.36.120 had not
  landed when this wire was built (see the seams
  section). The gate is still asked on every frame.
- `DevicesActivity.java`: the sheet surface. Search
  field, filter rows, device rows, the connect row
  opening the pairing surface (the hint first, then a
  field for the scanned code's text), device actions
  (open the line, remove), refusals in a plain popup
  box, and command events pulsed through the existing
  Beacon path (`Core.nativePulse`, event names only).
  Registered in AndroidManifest.xml; the two native
  declarations are in Core.java.

## Honest gaps

1. THE COMPUTER-SIDE SPLIT. The counterpart that
   lives on the user's computer (the program that
   holds the Remote Control setting, shows the QR,
   accepts the hello frame, and speaks the line from
   its side) is that side's own module and is not in
   this repo. This release owns the phone side plus
   the shared shapes: the pairing payload, the frame
   kinds, the state words, and the failure reason
   names. The pairing gate is proven at the phone
   seam: a payload whose computer-side setting is off
   (or not shown on) never pairs. The computer side's
   own surface honoring its setting is that side's
   proof, not this release's.
2. NO LIVE WEBSOCKET TRANSPORT SHIPS. `line.rs` is
   transport-free on purpose (the agent loop's own
   split: decide in the core, carry in the shell), so
   the whole line behavior is test-proven without a
   network. What does not exist yet is the websocket
   client that moves bytes between this state machine
   and a real computer, and with it the live hello
   presentation of the token. That wiring is a
   follow-on piece; nothing in this release claims a
   live line.
3. NO CAMERA SCANNER. The pairing surface takes the
   scanned code's text through a field, which is the
   seam a camera scanner plugs into and the path the
   emulator proof uses (a clone has no camera pointed
   at a real screen). The QR shape, gate, and registry
   are the release; the scanner is not.
4. THE DEVICES SHEET IS NOT WIRED INTO A HOME OR
   QUICK MENU ROW in this release. DevicesActivity
   stands as its own surface; joining it to the home
   rows is surface wiring for a later lane, recorded
   here rather than half-done.
5. START A RUN IS FRAMED, NOT YET DRIVEN FROM THE
   SHEET. DevicesActivity deliberately never starts a
   run by itself; run surfaces frame through the
   `start_run` command. The end-to-end drive (start on
   the phone, heavy turns on the computer, result back
   in the phone chat) is the phase gate below, not
   this park.
6. THE HARNESS BUILD BEHAVIOR NOTE (records 980b18c:
   compiler cache reuse, warm build trees, changed-only
   check suites, cache on the drive with room, all as
   named settings) is a Phase 14 design note that
   lands with the phase's design work. This release
   does not build it; it is recorded here so the phase
   record shows it still open, not forgotten.

## Seams to 0.36.117 to 0.36.120 (pre-gate verification)

State at this lane's build time, checked directly:
0.36.117 parked on its branch (head a52b7be, note at
scratch/0.36.117-landing-state.md); 0.36.118's branch
existed at the base with no note yet; 0.36.119's
worktree stood stacked on 0.36.117 with its note
describing the build; 0.36.120 had no branch or note.
This release therefore built against the plan spec,
the study notes, and the base tree (a82c7ea), as
briefed. The pre-gate lane verifies, after those
lanes land, in this order:

1. 0.36.117 (server provider shape): the framed run's
   target should resolve through the landed server
   provider (preset id `my-server`, the
   `server_provider_*` settings). This release's
   registry door and that provider's door settings
   must not become two sources of truth for the same
   computer: the pre-gate lane states which one a
   paired device feeds, and reconciles if they
   disagree.
2. 0.36.118 (handoff rule): the `handoff` frame kind
   and the `HandoffFailureSink` seam must match the
   landed handoff shape (work moves at tool-result
   boundaries only; a line drop fails an in-flight
   handoff through that release's failure text path
   with reason name `line_dropped`). If the landed
   shape names the boundary or the failure differently,
   the pre-gate lane renames at this seam, not in the
   handoff module.
3. 0.36.119 (return path): the placement marker word
   `remote` in `runframe.rs` and the originating
   thread id on the frame must match the landed
   return package's marker and thread fields, so a
   framed run and its returned result read as one
   story in diagnostics.
4. 0.36.120 (placement settings): replace the wire's
   `placement_allow` / `placement_reason` field pair
   with the landed placement module's own gate call
   behind the `PlacementGate` trait, and confirm the
   reason names (`never_offload`,
   `placement_by_hand_off`, `placement_size_off`,
   `placement_pro_off`) match the landed vocabulary;
   unknown words already fall back to
   `placement_refused` rather than inventing a name.

## Gates

Green on the final tree (build commit 9df52a4),
server run on ubuntu-server through the gate queue
(the local full run was stopped by this VM's disk
quota, os error 122, mid-compile; the lane switched
to the server route, the brief's own speed-up
package, with the gate environment values set
explicitly in the gate script). Tree synced by git
archive of the committed HEAD: 1,223 files, with
sha256 of core/30-device-link/src/pairing.rs and,
after the format fix, src/line.rs verified equal to
the worktree copies. Summary read directly from
/mnt/alphaflux-data/lulu/gates-0.36.121/summary.txt,
an ALLDONE line with per-gate exits:

- cargo test --workspace: exit 0, 1,838 passed,
  0 failed, 126 suites. The new crate's 22 tests are
  inside that count (pairing gate on and off, token
  redaction, registry and sheet shape, line drop and
  reconnect pacing, run framing and placement
  refusal).
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0 (a first run
  caught format diffs in the new files only; they
  were formatted, the commit amended, the tree
  re-synced, and the full gate set re-ran green on
  the final tree).
- Full-tree javac (canonical classpath including the
  Shizuku jars, log read directly): exit 0, 432
  classes, 8 pre-existing warnings.
- Cargo.lock parses: cargo metadata --locked exit 0
  on the worktree before the gate runs.

Wall clock: first server gate run about 6 minutes
(queue wait about 2 minutes at others=3, then the
run), the post-format rerun about 1 minute on the
warm server target dir and shared cache.

## The Phase 14 phase gate, stated exactly for the final landing

This release is the last Phase 14 feature release,
so its landing is the final Phase 14 landing, and
plan steps 5 and 6 are that landing's proof
obligations (they were never feature work). The
finisher runs them exactly as follows, against
ubuntu-server on the real tailnet, with David's
server as the proving ground:

Step 5, the round trip (plan Phase 14 step 5):
1. On ubuntu-server, stand the computer-side
   counterpart (or its proving stand-in speaking the
   shared shapes in this DRIFT) with its Remote
   Control setting turned ON, and confirm the server
   brain door answers on the tailnet (the RustingStrata
   seat at 100.69.46.95:18090/v1, verified live at the
   time, not from memory).
2. Pair from the phone build (the landed APK on the
   harness121 emulator clone at minimum, David's
   phone for the full proof): scan or enter the
   pairing payload, confirm the device joins the
   registry and the Devices sheet lists it under All
   devices and Remote with its real state.
3. With the computer-side Remote Control setting
   turned OFF, attempt pairing again and confirm the
   refusal (`remote_control_off`) on the phone.
4. Start a long job on the phone framed against the
   paired computer (`start_run` through the placement
   gate, with the job inside the placement settings'
   allowed set), watch the server take the heavy
   turns, approve one step from the phone while the
   server works (the approvals ladder, rung in force
   unchanged), and read the result in the phone chat
   thread that started the job, with the server turns
   marked in diagnostics by brain.

Step 6, the failure case (plan Phase 14 step 6):
5. Kill the server side mid-job (stop the counterpart
   or the brain door on ubuntu-server while a framed
   run is in flight). Confirm: the line drop marks
   the device unreachable on the sheet, the in-flight
   handoff fails through the failure text path with
   its reason (no hang, no silent stall), the job
   falls back to the local brain or waits with a
   plain message, and reconnect pacing runs the named
   settings and settles (reconnect success, or
   unreachable at the attempt cap).
6. The never-offload audit: run one job whose
   metadata carries a never-offload class and confirm
   it never leaves the phone, checked against request
   metadata (classes and sizes) only, because the log
   itself never carries payloads. Confirm no offloaded
   job in the whole proof carried a class the
   never-offload list covers.

Gate verdict rule (from the plan): the round trip
works on the real tailnet with the real server; a
killed server mid-job produces the fallback behavior,
not a hang; no offloaded job carries data the
never-offload list covers. All three must hold on
receipts (captures, diag lines, and the server side's
own log), not on a code read, before the Phase 14
landing verdict is written.

## Proof at this park

The core seams are test-proven (see Gates). The
emulator drive of the sheet surface and the live
tailnet round trip are NOT this park's proof: the
round trip is the phase gate above, and the sheet
drive on harness121 (adb port 6474) is recorded as a
finisher step in the landing note if it has not run
by park time.

## Pre-gate addendum (2026-12-27)

Rebased onto main b3faa25 (0.36.68, versionCode 112).
Conflicts resolved as unions: CHANGELOG (this entry on
top, exactly once), VERSION (0.36.121, placeholder code
164; lands at 165), Cargo.toml (30-projects,
30-provider-chatgpt, 30-device-link all present once).
All 14 device_link_* settings exactly once; Cargo.lock
parses (cargo metadata --locked exit 0); ledger diff
vs main is zero.

Seam verdicts (full text in
scratch/0.36.121-landing-state.md):
1. 0.36.117: reconciled. The my-server preset is the
   brain door (model-turn API); this release's
   registry door is the per-device line address. Not
   two sources of truth; pairing does not
   auto-populate the preset (named remainder).
2. 0.36.118: match with named adapter state. That
   crate ships no frame kinds and no failure sink;
   HandoffFailureSink and the line_dropped reason are
   this release's own seam names, uncontradicted;
   the tool-result boundary rule matches.
3. 0.36.119: thread keys match (run_id, thread_id);
   marker mismatch found and fixed here: the return
   package stamps "server" (PLACEMENT_SERVER), so
   runframe's marker is now PLACEMENT_SERVER =
   "server" (was "remote"). The sheet's Remote filter
   word is a UI filter, unchanged.
4. 0.36.120: gate order and metadata-only shape
   match; reason vocabulary mismatch found and fixed
   here: the wire now passes the landed PolicyGate
   names (never_offload_class, manual_local,
   master_off, pro_not_allowed, no_pro_context,
   too_large, below_size_floor) through unchanged and
   translates the legacy plan word never_offload to
   never_offload_class. Replacing the wire field pair
   with a direct PolicyGate adapter is finisher
   obligation (d) in the landing note, at landing
   when 0.36.120 is in the tree.

Pairing safety seams re-verified on the rebased tree
(remote_control_off with absent reading as off, token
[redacted] in Debug and Display and absent from
registry JSON, frame Debug, and refusal text, encoder
drops tokens on non-hello frames, drop marks
unreachable and fails in-flight runs with
line_dropped, handoff on a non-open line refused
never queued, reconnect doubling 2,000 ms base,
30,000 ms cap, attempt cap 3).

Gates on the rebased tree (ubuntu-server, gate queue):
cargo test exit 0, 1,936 passed, 0 failed, 133
suites; clippy exit 0; fmt exit 0; javac exit 0, 482
classes. First run's test link failed on a stale
PA_LLAMA_LIB_DIR (the 0.36.67 host-libs dir was
cleaned); pointed at the server smoke-libs and the
full set re-ran green. READY-TO-LAND. Finisher
obligations (a) to (d) are restated in full in the
landing note.

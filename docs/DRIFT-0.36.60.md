# DRIFT 0.36.60: the built-in privilege bridge, part 2 (the start flow)

## What was ordered

David, 2026-12-26: "can we just take what it does and
build it into 83", about Shizuku. Part 1 (0.36.59)
created Alpha83's own privileged server and retargeted
the control path to it. This release is the start flow
that makes it usable with no computer and no separate
app: pair from inside Alpha83 with the phone's own
wireless debugging, connect, and run the starter that
launches the server with shell identity. Root start is
the second road, where root exists.

## David's overrule of the one-tap design (2026-12-26)

The brief for this lane designed a one-tap start and a
one-tap restart after reboot. David overruled that
design the same day, from his own phone test, in his
words: "Negative. I want that tap to be auto triggered
when 83 starts. With a tiny check to verify it's on."

So the normal path in this release is no tap at all:

- When Alpha83 starts, the server auto-starts from
  the persisted wireless debugging pairing.
  Alpha83PrivilegeAutoStart.onAppLaunch(Context) is
  the launch entry, invoked from App.onCreate, no UI.
- On start the app runs the tiny verification
  (Alpha83PrivilegeAutoStart.checkJson): is the
  server actually up, and at what privilege level.
  The state shows the result honestly: on at ADB
  level, on at root level, or off with the reason.
- The manual flow (pairing, connect, starter) is the
  recovery path only, used when the auto-start check
  fails, and the Privilege bridge settings surface
  says so in those words.
- The server still dies on reboot, but the next
  Alpha83 start re-raises it automatically from the
  persisted pairing. A new pairing is needed only
  when the pairing itself is gone or refused, and
  the surface says exactly that.

## The failure notice refinement (David, 2026-12-26 11:52 EST)

David refined the manual start the same day, in his
words: "For the manual start... if that makes the
user hit a button... It needs to notify the user it
didn't start and give them a button. I would rather
it all be auto though."

So, folded into this release:

- Auto-start stays the primary and preferred path.
  When it works there is no prompt, no button, and
  no interruption at all.
- When the auto-start verification check fails, the
  app does not fail silently and does not bury it in
  a small inline line: a plain popup box
  (PrivilegeLaunchNotice) says the hands server did
  not start, with the reason from the check, and
  presents one button that runs the manual start.
  When no pairing is stored, the button instead
  opens the Privilege bridge screen, where pairing
  is the recovery step. When the manual start also
  fails, the popup returns with the new reason.
- The button is the recovery path only: it appears
  only when the check has failed, never as a normal
  step in the launch path. The popup shows once per
  failed launch; App's resume hook offers it to the
  first screen that comes forward when the check
  landed while no screen was up.

The 0.36.59 DRIFT names this same seam from its side
(the launch entry, the checkJson shape, the
"privilege-bridge" prefs file, the start token, the
server_started_once flag); this release wires the
shell-identity raise from the persisted pairing into
that entry and reads that check shape for its
verification. The check JSON is the pinned shape:
up, level (NONE, APP, ADB_SHELL, SYSTEM, ROOT,
UNKNOWN), server_uid, permission_granted, down_reason
(NO_BINDER, BINDER_DEAD, APP_LEVEL_ONLY,
PERMISSION_DENIED, NEVER_STARTED, empty when up),
user_line. The last level and reason persist as
last_level and last_down_reason in the same prefs
file.

## The flow

- Pairing (PrivilegePairing, PrivilegeSpake2,
  PrivilegeEd25519): the road the Shizuku manager
  uses on Android 11+. The user turns on wireless
  debugging in system settings, opens its pair
  screen, and types the pairing code into Alpha83.
  The exchange follows the public AOSP protocol
  record (pairing_connection and pairing_auth):
  a TLS 1.3 session to the pairing port (ALPN
  "adb", our self-signed certificate presented),
  64 bytes of TLS keying material exported under
  the label "adb-label" through Conscrypt by
  reflection (the public Java API has no exporter),
  SPAKE2 over edwards25519 (BoringSSL variant; role
  names "adb pair client" and "adb pair server" with
  their trailing NULs; the password is the code
  bytes followed by the exported material), then
  the PeerInfo exchange under AES-128-GCM (key from
  HKDF-SHA256, info "adb pairing_auth aes-128-gcm
  key", nonce a little endian message counter
  starting at 0). Our PeerInfo carries Alpha83's
  own ADB public key (PrivilegeAdbKey, an RSA pair
  generated and kept in the app's private files),
  in the Android ADB public key format.
- Connect (PrivilegeConnect): an ADB wire client to
  this phone's wireless debugging connect port:
  CNXN, the A_STLS upgrade to TLS 1.3 with the ADB
  key's certificate, CNXN again, the AUTH answer
  (the token signed with the paired key), then the
  shell stream the starter runs on. The framing and
  checksum are the ones the core's connect module
  pins in tests. Ports come from mDNS discovery
  (PrivilegeDiscovery: _adb-tls-connect._tcp and
  _adb-tls-pairing._tcp), with the typed port and
  the named fallback port behind it.
- Starter (core flow/starter.rs, PrivilegeStarter):
  the command shape 0.36.59's Alpha83PrivilegeStarter
  pins: CLASSPATH=<apk> app_process /system/bin
  --nice-name=<process name> <server entry> <token>,
  run detached on the shell channel with a marker
  word the output must carry, then verified against
  the probe. The root road runs the same command
  under su. The entry class and process name are
  the named settings privilege_server_main_class
  (default net.itak.phoneagent.Alpha83PrivilegeServer)
  and privilege_server_process_name (default
  alpha83_privilege_server), and the token is one
  fresh start token per start, generated by the
  shell and persisted as start_token in the
  "privilege-bridge" prefs.
- Restart: there is no restart tap in the normal
  path. After a reboot the server is down, the
  pairing persists, and the next app start raises
  the server again on its own. The policy still
  names the state (StoppedByReboot) so the surface
  can say a restart is owed and why, and the manual
  start on the settings screen is the recovery road
  when the automatic raise fails.

## The core module and the 0.36.59 join

This release creates core/29-privilege-bridge with
the flow policy: config.rs, contract.rs, host.rs,
diag.rs, policy.rs, and the flow area (flow/pairing
.rs, flow/connect.rs, flow/starter.rs,
flow/restart.rs), plus the app-core wires in
privilege_jni.rs (nativePrivilegeStep,
nativePrivilegeConfigJson, nativePrivilegeStarterJson).

0.36.59's branch creates the same crate number with
its server half: config.rs, level.rs, transport.rs,
starter.rs, client.rs, diag.rs, launch.rs, and its
own named settings. The two halves were built in
parallel off the same base, so the landing finisher
joins them in one crate:

- config.rs: the two PrivilegeConfig shapes merge;
  every field is a named setting on one side or the
  other, no values disagree (this lane's
  privilege_server_main_class carries the same value
  as 0.36.59's privilege_server_entry, and
  privilege_server_process_name exists on both sides
  with the same default).
- diag.rs: event names are privilege_* on both
  sides; this lane's launch names (privilege_launch_
  check, privilege_launch_raise) are the names
  0.36.59's seam already pulses.
- starter.rs: 0.36.59's starter.rs pins the command
  shape; this lane's flow/starter.rs builds the same
  shape and adds the road split (wireless vs root).
  Keep one builder.
- The level check: 0.36.59's PrivilegeLevel and its
  client level check are the measured source. This
  lane's PrivilegeProbe is the shell seam that reads
  aliveness and level today (through the binder
  shape ShizukuShim guards, which 0.36.59 retargets
  to Alpha83's own server); at landing the probe
  retargets to 0.36.59's checkJson and client, and
  Alpha83PrivilegeAutoStart.checkJson here is shaped
  exactly like the launch check there so the merge
  is a body swap, not a shape change.
- Prefs: both lanes use the "privilege-bridge" file.
  This lane's keys (state_word, pairing_stored,
  paired_boot_count, last_road, started_boot_count)
  sit beside 0.36.59's (start token,
  server_started_once, last_level, last_down_reason)
  with no key collisions.

## Pairing code hygiene

The pairing code is a credential. It is typed into
a password field, passed to the pairing exchange as
a char array, wiped there before the call returns,
and wiped from the field on every attempt. It never
crosses the Core seam (the policy's facts have no
field for it), never appears in a diagnostic line,
a telemetry event (event names only, to Beacon at
pulse.itak.live/pulse), a capture, or a test
fixture. The core enforces the same rule in Rust:
PairingCode has no Display, no Serialize, and a
Debug print that is a fixed redacted word, pinned
by test.

## Settings surface

Settings gains a "Privilege bridge" row (Device &
privacy) opening PrivilegeActivity: the bridge
state, the launch check line, the reported level
(the server's own reported level, in the policy's
plain words), the recovery cards (pair, start,
start with root, recovery restart), and the honest
limits in plain words: the server stops at reboot
and the next Alpha83 start raises it again from the
saved pairing; a new pairing is needed only when
the pairing itself is gone or refused; ADB
privilege is limited and version-dependent; silent
install and privileged control ride this bridge
first and the external Shizuku route stays as the
fallback transport.

Named settings added in core/01-config:
privilege_bridge_enabled (true),
privilege_connect_timeout_ms (15000),
privilege_pairing_timeout_ms (120000),
privilege_starter_timeout_ms (20000),
privilege_adb_default_port (5555),
privilege_server_main_class
(net.itak.phoneagent.Alpha83PrivilegeServer),
privilege_server_process_name
(alpha83_privilege_server). Nothing in the flow is
a hard coded literal in code; ports the system
reports at runtime always win over the fallback.

## Ledger

- NG35 flips CLOSED: silent install and privileged
  control ride Alpha83's own bridge first (slice A
  from 0.36.37, the server from 0.36.59, the start
  flow and auto-start from this release), with the
  external Shizuku route as the fallback transport.
  Open count drops by one from this lane's base:
  69 to 68.
- U15 stays PHONE-PROOF with its steps rewritten:
  no separate Shizuku install anywhere in the
  steps; the pairing happens inside Alpha83; the
  steps name the exact end test (pair inside
  Alpha83, start the server, launch a real app onto
  the capsule display, let the agent act, take over
  with Bring to my screen, confirm the reported
  privilege level).

## Honest limits

- The server stops at every reboot. The next
  Alpha83 start raises it again automatically from
  the persisted pairing; when that raise fails, the
  state says off with the reason and the manual
  flow is the recovery path.
- ADB privilege is limited and version-dependent.
  The bridge reports its measured level (from the
  level check) and never promises one.
- The pairing exchange is built from the public
  AOSP protocol record and independent
  implementations written from it; it has not run
  against a real phone's wireless debugging in this
  lane. Its on-phone completion is exactly what
  U15's rewritten steps prove, and it stays
  PHONE-PROOF until David's phone settles it.

## Gates and proof

Gates, all green on this tree:

- cargo test --workspace: exit 0, 1,543 passed,
  0 failed (local run, CARGO_BUILD_JOBS=2). The new
  crate carries 32 of those tests; config carries
  the new settings.
- cargo clippy --workspace --all-targets: exit 0.
- cargo fmt --all -- --check: exit 0 (after
  formatting the new crate).
- Full-tree javac: exit 0, 395 classes, log read
  directly. The gate script's own javac pass failed
  only on the US-ASCII encoding of a pre-existing
  comment character in AgentDriver.java; the rerun
  of the identical tree under the UTF-8 locale is
  the javac of record and is green.

Server release build on ubuntu-server from the
identical tree: APK 140,183,811 bytes, sha256
7b4ae60067e7ad0c6c52256d221ddbe2a1e75287258822726ccd85edf80bf486
(the second build, carrying the popup fix below;
the first build was a6963a2f...). aapt2 and
dumpsys both read versionCode 103, versionName
0.36.60. All 8 native libraries present; the
readelf sweep is clean on all 8; the signer
SHA-256 is 175b1863... unchanged.

Emulator proof on harness60 (port 5710), with
dumpsys reading versionCode 103 and versionName
0.36.60 before any capture:

- Fresh install, cold start: the launch check ran
  (the bridge prefs recorded state not_paired,
  level NONE, down reason NEVER_STARTED) and the
  failure popup appeared on the home screen with
  the reason and the recovery button; tapping the
  button opened the Privilege bridge screen.
  Captures 60-1 and 60-5 in app-captures/captures.
- The first proof run caught a real bug: the popup
  could be consumed by the transient opening
  activity and lost before the home screen.
  PrivilegeLaunchNotice now never shows on the
  opening activity and never consumes the pending
  failure on a finishing screen; the rebuilt APK
  re-proved the popup on the home screen
  (capture 60-5).
- The Privilege bridge surface rendered in full:
  status with the launch check line and the level,
  the recovery pairing steps and fields, the start
  card, the after-reboot card, and the honest
  limits. Captures 60-2, 60-3, 60-4.
- Wireless debugging was enabled on the emulator;
  its connect port was advertised and Alpha83's
  discovery filled the connect port field on its
  own.
- The pairing exchange did NOT complete on the
  emulator. One attempt against a stale pair
  dialog failed with ConnectException (that
  dialog's listener had already closed; the app
  diag recorded exchange_failed_ConnectException
  and no code). A second attempt was cut short
  because another campaign lane was driving the
  same AVD clone at the same time (a foreign build
  was installed onto the same serial mid-proof).
  The completed handshake stays PHONE-PROOF
  under U15.
- The server-up half of the auto-start proof (the
  check passes, no prompt at all, level reported
  in state) could not be completed on the
  emulator: the privileged server class is
  0.36.59's and is not in this branch's APK, and
  the fallback Shizuku server could not be
  started on the shared emulator before the
  contention ended the run. The check-up path is
  covered by the module's policy tests; its
  on-device completion stays PHONE-PROOF
  under U15.

## Version numbering

VERSION_NAME 0.36.60, VERSION_CODE 103 on this
branch as the placeholder; the coordinator assigns
the final code at landing in landing order.

## Landing join (finisher-prep, 2026-12-27)

Restacked onto the 0.36.59 finisher-prep head 96833e7
(build d8841d7, records 66afd8c before this join commit).
Both join steps from the map above are now done and
verified by reading the code:

- Starter builder dedup: core/29-privilege-bridge/src/
  starter.rs (0.36.59's string builder, server_command
  and adb_command) is deleted. The one surviving
  builder is flow/starter.rs (wireless_command,
  root_command, shell_line), the builder the JNI seam
  already used. REBOOT_LIMIT_LINE moved into
  flow/starter.rs and is re-exported from the crate
  root from there. The config keeps both entry names
  (server_entry and server_main_class, same value),
  per the config merge; only the builder is deduped.
- PrivilegeProbe retarget: PrivilegeProbe.java now
  reads every answer from
  Alpha83PrivilegeAutoStart.checkJson (the pinned
  0.36.59 LaunchCheck shape): serverAlive is a
  measured server_uid, serverReady is the check's
  up flag, and reportedLevelWord maps ROOT to root,
  ADB_SHELL and SYSTEM to shell, anything else to
  none. The probe no longer touches ShizukuShim.
  Call sites in PrivilegeFlow, PrivilegeActivity,
  and PrivilegeStarter now pass their Context.

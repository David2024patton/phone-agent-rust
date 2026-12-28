# DRIFT 0.36.59: Alpha83's own privilege bridge, part 1

## What was ordered

David, 2026-12-26: "can we just take what it does and
build it into 83", about the external privileged app
the second screen and privileged installs have leaned
on. So Alpha83 builds the privilege bridge in, under
its own names, following the public reference design
(a server process started with shell identity through
app_process, handing the app a binder). The reference
implementation's names, application id, and permission
names are theirs and appear nowhere in our component;
every component, starter entry, binder interface,
permission name, and user-visible string here is
Alpha83's own, under the app package
net.itak.phoneagent. Licensing is David's call and he
has given it; this record does not relitigate it.

This release closes no parity ledger item.
PARITY-LEDGER.md is untouched and its count is
unchanged. NG35 flips CLOSED when 0.36.60 lands (the
guided in-app start flow), per the brief.

## Design shape

- Server component: Alpha83PrivilegeServer, a plain
  Java entry class in the app's own APK. Started
  through app_process with shell identity, it prepares
  the main looper, reads the app uid from the package
  manager, builds one Alpha83PrivilegeBinder, hands it
  to the app through Alpha83PrivilegeProvider (a
  content provider under the authority
  net.itak.phoneagent.alpha83_privilege), and loops.
  Delivery goes through ActivityThread.systemMain and
  a Bundle binder extra, with bounded retries.
- Binder seam: IAlpha83Privilege, descriptor
  net.itak.phoneagent.IAlpha83Privilege, transactions
  TX_PING 1, TX_GET_UID 2, TX_CHECK_PERMISSION 3,
  TX_EXEC 4, TX_INPUT 5, pinned identically in
  core/29-privilege-bridge client.rs. The binder runs
  exec and input as the server process, capped by the
  named settings privilege_command_timeout_ms and
  privilege_max_output_chars, and refuses callers whose
  uid is not the app uid, shell, system, or root. The
  provider enforces the same identity gate for binder
  handover (no manifest permission on the provider, on
  purpose: a shell-identity server cannot hold the
  app's signature permission, so the gate lives in
  call()).
- Permission name: net.itak.phoneagent.permission
  .ALPHA83_PRIVILEGE, declared in the manifest at
  signature protection level.
- Local carriage: Alpha83PrivilegeService, in its own
  process :alpha83_privilege, returns the same binder
  and hands it to the provider, so the seam, the level
  check, and the control path run end to end anywhere
  the app runs. It runs at app level and is reported
  as app level. It is not the privileged road.
- Starter: Alpha83PrivilegeStarter builds the
  app_process command (CLASSPATH=<apk> app_process
  /system/bin --nice-name=alpha83_privilege_server
  net.itak.phoneagent.Alpha83PrivilegeServer <token>),
  generates one start token per start, and carries the
  honest limit lines. The command shape is pinned in
  core starter.rs. Running it needs a shell road the
  user controls; the guided in-app start flow is
  release 0.36.60.
- Rust policy crate: core/29-privilege-bridge, one-job
  files config.rs, level.rs, transport.rs, starter.rs,
  client.rs, diag.rs. Named settings in core/01-config:
  privilege_server_process_name, privilege_server_entry,
  privilege_provider_authority, privilege_permission_name,
  privilege_binder_descriptor, privilege_package_name,
  privilege_transport (AUTO default),
  privilege_command_timeout_ms (30000),
  privilege_ping_timeout_ms (2000),
  privilege_max_output_chars (4000). The Java constants
  mirror them, the established shell pattern.
  Diagnostics carry level, uid, transport, and exit
  only; telemetry events are privilege_* names only,
  to Beacon (pulse.itak.live/pulse), no content.

## Level honesty

The level is measured, never assumed.
Alpha83PrivilegeClient.serverUid runs TX_GET_UID,
checkPermission runs TX_CHECK_PERMISSION for the app
package, and PrivilegeLevel.fromUid maps the uid:
0 ROOT, 1000 SYSTEM, 2000 ADB_SHELL, 10000 and above
APP, anything else UNKNOWN, no answer NONE. The Hands
settings surface shows the measured level line, the
server uid, and the permission answer
(PrivilegeStatus.statusText), and the same facts are
written to diag and pulsed as privilege_level_measured.
An own server at APP level is not a privileged
transport: PrivilegeTransport will not dispatch on it.

## Control path retarget

PrivilegedControl is now the one road for privileged
agent actions. ActionTools calls PrivilegedControl
for tap, swipe, key, and readiness instead of calling
the external shim directly (the via word in tool
results is now privileged_input). Per call,
PrivilegeTransport.chooseLive measures both roads and
chooses: OWN_SERVER first in AUTO, SHIZUKU_FALLBACK
second, NONE when neither is ready. The fallback is a
transport inside the one privilege module, never a
second control stack. App.onCreate registers the app
context the seam needs (PrivilegedControl
.registerAppContext).

## Join points for the NG35 code on release/0.36.37

That branch is parked and not in this base. Its files
and the exact joins, for the landing finisher:

1. ShellRun.java: 0.36.37 adds this file; this release
   adds the same file with the same shape (exit,
   timedOut, output, notStarted). At landing keep one
   copy; they are interchangeable.
2. PrivilegedInstaller.tryInstall (0.36.37): it
   dispatches via ShizukuShim.runPrivileged or
   RootShell.run directly. Retarget it to
   PrivilegedControl.runPrivileged(command, timeoutMs,
   maxOutputChars) as the first road: that seam already
   dispatches on OWN_SERVER through
   Alpha83PrivilegeClient.exec. When the transport
   comes back SHIZUKU_FALLBACK or the seam answers null
   (not dispatched), the installer falls through to its
   existing ShizukuShim.runPrivileged leg, then
   RootShell, exactly as its AUTO order does today.
3. PrivilegedControl.runPrivileged fallback leg: in
   this base it answers null for exec on the fallback
   leg and writes the reason to diag, because
   ShizukuShim.runPrivileged does not exist in this
   base. At landing, replace that leg's body with the
   ShizukuShim.runPrivileged call from 0.36.37, with
   the timeout and output cap passed in.
4. Settings join: 0.36.37 adds update_install_method
   (AUTO, ROOT, SHIZUKU, SYSTEM) in core/01-config and
   UpdateInstallMethod.java with prefs file
   "update-installation", key "method". This release
   adds privilege_transport (AUTO, OWN_SERVER,
   SHIZUKU_FALLBACK) in core/01-config and the
   PrivilegeTransport pick in prefs file
   "privilege-bridge", key "transport". At landing, the
   installer's method pick feeds the transport choice:
   SHIZUKU method maps to a first try of the own server
   only when the user has picked the Alpha83 server in
   the privilege pick, otherwise it keeps its current
   meaning; AUTO considers OWN_SERVER before the
   external leg. No stored values change shape.
5. Updater.java (0.36.37) calls
   PrivilegedInstaller.tryInstall: no change needed
   there; the retarget is inside tryInstall (point 2).

## Join point for 0.36.60: the launch seam (named)

David overruled the one-tap start design on
2026-12-26, from his phone test: "I want that tap to
be auto triggered when 83 starts. With a tiny check
to verify it's on." The start flow lane (0.36.60)
owns auto-start as the normal path. This release
guarantees the seam it stands on:

- Start entry: Alpha83PrivilegeAutoStart
  .onAppLaunch(Context), invoked programmatically at
  app launch from App.onCreate, no UI, no tap. It
  uses the persisted pairing in prefs file
  "privilege-bridge" (the start token from
  Alpha83PrivilegeStarter.newToken, and the
  server_started_once flag set through
  Alpha83PrivilegeAutoStart.recordServerStarted by
  the starter road when a start lands). It either
  raises the server carriage or reports why it
  cannot: when the check is already up it raises
  nothing; when down it starts the local carriage
  service so the binder seam is live at once, and
  the returned check states what that reached. The
  shell-identity raise from the persisted pairing is
  0.36.60's road into this same entry; this entry is
  where it plugs in, not a new entry.
- Verification: Alpha83PrivilegeAutoStart.checkJson
  (Context), callable at launch, cheap by
  construction: one binder ping, one getUid, one
  checkPermission, all local, no network, no timer,
  a missing binder answers at once. Its JSON shape is
  pinned in the core at core/29-privilege-bridge
  launch.rs (LaunchCheck): up (true only at a
  privileged level with permission), level (the
  PrivilegeLevel word: NONE, APP, ADB_SHELL, SYSTEM,
  ROOT, UNKNOWN), server_uid, permission_granted,
  down_reason (empty when up; otherwise NO_BINDER,
  BINDER_DEAD, APP_LEVEL_ONLY, PERMISSION_DENIED, or
  NEVER_STARTED), and user_line (the plain sentence).
  The last level and reason are also persisted in
  the same prefs file as last_level and
  last_down_reason, so a surface can read the launch
  result without re-measuring. Telemetry:
  privilege_launch_check on every check,
  privilege_launch_raise when a raise is attempted.
- 0.36.60 reads exactly that shape for its
  verification, and its auto-start raise plugs into
  onAppLaunch. No other launch entry is needed.

## Join points for 0.36.60

- The start flow: auto-start is the normal path (the
  launch seam above), not a tap and not a guided
  surface. Alpha83PrivilegeStarter already builds
  the server command, the adb command, and the start
  token; 0.36.60 wires the shell-identity raise from
  the persisted pairing into
  Alpha83PrivilegeAutoStart.onAppLaunch and verifies
  with checkJson.
- The reboot restart: the same flow is the restart
  road after a reboot. PrivilegeStatus already states
  the limit; 0.36.60 can compare the boot count (the
  ShizukuShim.bootCount shape) with a stored started
  boot count in prefs file "privilege-bridge" to say
  plainly that a restart is owed.
- NG35 closes when 0.36.60 lands, per the brief, not
  with this release.

## Honest limits

- The server dies on reboot and needs a restart
  inside Alpha83. There is no road around that for an
  app_process server. The settings surface states it
  in Alpha83PrivilegeStarter.REBOOT_LIMIT_LINE words,
  and states that the guided start arrives in the
  next release (START_ROAD_LINE).
- ADB level privilege is limited and version
  dependent: which system calls a shell uid may make
  changes between Android versions. The bridge
  reports its actual measured level instead of
  promising one.
- A dispatched privileged call is bounded by the
  command timeout; a run past it is destroyed and
  reported as a failure, never left hanging.

## Gates and proof

Proof road change, stated plainly: three earlier lanes
stopped at the same step, driving the app through a
separately built instrumentation proof APK signed with
the app certificate. That technique is not used here.
No instrumentation APK was built or run by this lane,
no test code was injected into the app process, and no
attempt was made to work around that stop. The
remaining proof items were taken on the road below.

Already proven before this lane (not redone): the
privilege server restarted from the installed final
APK (versionCode 102, signer 175b1863...) on harness59
(emulator-5790, ubuntu-server) delivers its binder:
logcat "binder delivered, uid 2000, level ADB_SHELL",
server process running as shell uid 2000. The Hands
surface shows ADB level with server uid 2000 (captures
in /mnt/alphaflux-data/lulu/caps59/). The delivery
defect and its fix are established (commit 6b5aeda:
delivery on the direct IContentProvider binder road
through getContentProviderExternal, preferring the
five argument AttributionSource call shape, plus the
provider ordering guard so the local carriage cannot
displace a live privileged binder).

Binder-level proof, this lane: a small proof harness
(ProofHarness.java, saved in the lane scratch at
~/workspace/phone-agent-rust/scratch/proof59/ and with
the lane captures on the server) compiled to dex and
run through app_process on emulator-5790 with shell
identity, the same road the server starter itself
uses. The harness obtains the delivered binder through
the provider call the app's client uses (method
get_binder, bundle key alpha83_privilege_binder, on
the direct IContentProvider binder road the server's
own delivery uses, because a standalone app_process
process has no app context and the ContentResolver
road from a system context is refused for a shell
identity, as Alpha83PrivilegeServer documents). The
transactions after that are the exact parcel shapes
Alpha83PrivilegeClient makes: same descriptor, same
transaction codes. Results (log at caps59/
59-proof-harness.out):

- TX_PING: transact true, reply 1.
- TX_GET_UID: transact true, uid 2000, as expected.
- TX_CHECK_PERMISSION: transact true, granted 1.
- TX_EXEC with the id command: transact true, exit 0,
  output "uid=2000(shell) gid=2000(shell) ..." with
  context u:r:shell:s0. The command ran as the server,
  at shell identity.
- TX_INPUT with a tap at 160,483, the launcher bounds
  center of the Alpha83 hotseat icon (bounds read from
  a uiautomator dump): transact true, exit 0. The
  before capture (caps59/59-8-tap-before.png) shows
  the home screen; the after capture (caps59/
  59-9-tap-after.png) shows Alpha83 opening, and
  dumpsys named net.itak.phoneagent/.OpeningActivity
  as the top resumed activity. The tap landed.

One finding on the way, recorded honestly: the first
harness run answered uid 10192 (the app uid), because
the held binder at that moment was the local
carriage's app-level binder, not the privileged
server's. The server process from the earlier proof
had been replaced and the carriage had handed its
binder over after it. Restarting the privilege server
through its own starter road (app_process against the
installed APK, token proof59restart) delivered again
(logcat "binder delivered, uid 2000, level ADB_SHELL",
new server pid 6606), the privileged handover
replaced the held binder under the provider ordering
guard, and the rerun above answered uid 2000 on every
transaction. The level honesty design is what made
the wrong binder visible instead of silent.

PrivilegedControl agent action, proven at the level
this tree allows on this road: the control path and
the harness share the client. PrivilegedControl
.dispatchInput and .runPrivileged dispatch the
OWN_SERVER leg through Alpha83PrivilegeClient.input
and Alpha83PrivilegeClient.exec (file
app-android/src/net/itak/phoneagent/
PrivilegedControl.java calling
Alpha83PrivilegeClient.java), and the harness
exercises that same client's transaction protocol
against the live delivered binder, exec and input
both. The transport choice and the control path also
carry the tree's own tests: core/29-privilege-bridge
transport.rs and client.rs tests are part of the
workspace test run below, all green. No in-app agent
drive is claimed: this item is proven at the binder
and client level, and the in-app drive folds into the
0.36.60 landing's phone proof, where the auto-start
flow drives the same path on David's real phone at
his end test.

Gates, this lane, on this worktree at the records
commit:

- Full-tree javac (UTF-8 locale, log read directly):
  exit 0, 383 classes, 8 warnings (the pre-existing
  set). Log scratch/javac-0.36.59.log.
- cargo test --workspace (CARGO_BUILD_JOBS=2): exit
  0, 1,524 passed, 0 failed. Log
  scratch/cargo-test-0.36.59.log.
- cargo clippy --workspace --all-targets: exit 0.
  Log scratch/clippy-0.36.59.log.
- cargo fmt --check: exit 0. Log
  scratch/fmt-0.36.59.log.
- Final APK (server build tree, build-0.36.59-tree):
  140,163,331 bytes, sha256
  600d7aad287a25d5ea4109123ce46a760f4eb5588ab1498ddcf0f2f746f28046,
  versionCode 102, versionName 0.36.59. Readelf sweep:
  all 8 native libraries under lib/arm64-v8a are
  ELF64 AArch64, no other ABI present. Signer
  re-verified: SHA-256 digest
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
  unchanged.

## Version numbering

VERSION_NAME 0.36.59, VERSION_CODE 102 on this branch
as the placeholder; the coordinator assigns the final
code at landing in landing order.

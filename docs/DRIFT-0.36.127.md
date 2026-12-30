# DRIFT 0.36.127: no launch popup before setup exists, no tap-to-begin anywhere, and the full adb-auto-enable take

## What this release is

David's phone test of 0.36.126 (2026-12-29 18:35 EST):
launching Alpha83 popped "The hands server did not
start / The Alpha83 privilege server has not been
started on this phone yet." His words: "Why am I
getting this error I should not be getting this
error", and his correction the same turn: "No I don't
want a user to have to tap anything." Minutes later
(18:44 EST) he widened the job: "take everything from
it and put it into our app", pointing at
github.com/mouldybread/adb-auto-enable (MIT). This
release is both: the popup fix, and the full take of
that repo's feature set into the privilege bridge,
adapted to Alpha83's shape where the form differs.
The disposition list below names every feature of
theirs, taken, adapted, or not taken, with the
reason. Nothing is silently dropped.

Cause of the popup, verified in the tree before the
fix: the launch check reads NEVER_STARTED when no
start token is stored, which on David's phone is
simply true: he came from 0.36.55, the bridge only
reached his phone in 0.36.124, and no pairing has ever
existed there. Alpha83PrivilegeAutoStart offered the
failure notice for that state at every launch.
NEVER_STARTED is a never-set-up state, not a failure,
and David's standing design (2026-12-26) reserves the
plain popup for auto-start failures.

Base: main at e6c510b (0.36.126 records). Version
0.36.127, versionCode 118.

## The popup fix and the no-tap shape

- Core (core/29-privilege-bridge/src/launch.rs):
  LaunchCheck::launch_notice_warranted pins the
  distinction in the shape the shell mirrors: a down
  check warrants the launch failure notice for every
  reason except NEVER_STARTED. Two new tests pin
  NEVER_STARTED and the up check to no notice, and
  NO_BINDER (ever started), BINDER_DEAD,
  APP_LEVEL_ONLY, and PERMISSION_DENIED to notice.
  from_facts and the ever_started distinction are
  unchanged.
- Policy (app-android PrivilegeNoticePolicy.java):
  pure, no Android imports, mirroring the core words.
  showLaunchNotice carries the same gate by reason
  word; raiseDue and backoffMs carry the automatic
  raise decision (base 30 s, doubling, cap 5 min, as
  named constants); bootAction and selfGrantDue carry
  the boot sequence decisions from the take below.
  Pinned by the standalone PrivilegeNoticePolicyTest
  (28 assertions, plain JVM, the FailureText pattern).
- Auto-start (Alpha83PrivilegeAutoStart): both
  failure-notice call sites pass through
  offerLaunchFailure, which consults the policy and
  holds the notice back for NEVER_STARTED (the state
  still lands on the diag channel). The raise body is
  one shared runRaiseAttempt with backoff bookkeeping.
  Entries riding it: the launch entry, requestAutoRaise
  (silent, backoff-gated; called when the bridge is
  found down), and onBoot (the boot road). The last
  raise outcome (word, plain line, time) is persisted
  for the bridge screen's status card.
- At need (PrivilegedControl.isReady): a not-ready
  answer fires requestAutoRaise, fire-and-forget, so
  the first hands action that finds the bridge down
  raises it from the saved pairing instead of only
  failing. Every hands action consults this one
  helper through ActionTools, so no checks were
  scattered through the action tools.
- Bridge screen (PrivilegeActivity): a successful
  pairing chains straight into the wireless start at
  the discovered connect port (no second tap to
  begin; the Pair button remains because it submits
  the code Android's own pairing dialog issued). A
  button deep-links to the Developer options settings
  page, and step 1's text says plainly that turning
  Developer options on is Android's own switch. The
  Start and Restart buttons stay, labeled as the
  recovery path they already were.

## The adb-auto-enable take: disposition list

Source read in full before building: README
(including "Secure Settings Permission" and "How It
Works / Technical Details / Boot Process Flow"),
API.md, docs/, and the app source (AdbConfigService,
TclAutostartProtection, TclBootPolicy, and the boot
and reconcile paths).

1. WRITE_SECURE_SETTINGS self-grant after pairing.
   TAKEN. New PrivilegeSelfGrant.ensureGranted: once
   the privilege server is up, Alpha83 grants itself
   android.permission.WRITE_SECURE_SETTINGS through
   its own bridge (pm grant over the privileged
   channel). It runs in the post-start chain
   (PrivilegeFlow.afterStart), again on every verified
   raise, and from the bridge screen's grant button.
   The manifest now declares the permission; it is
   never granted by the system at install. The
   decision (server up, permission missing) is the
   policy's selfGrantDue, pinned by test.
2. Boot-time wireless debugging enable. TAKEN. The
   raise path consults the policy's bootAction before
   discovery: permission held and debugging off means
   PrivilegeSelfGrant.tryEnableWirelessDebugging
   writes Settings.Global adb_wifi_enabled = 1, then
   discovery runs (with a few extra passes while the
   service starts advertising). Pinned by test.
3. Stop, never loop, when the enable cannot hold.
   TAKEN. Permission missing and debugging off:
   BOOT_STOP_NO_PERMISSION, the raise stops at once,
   the state is recorded for the bridge screen and the
   diag channel, no retries. If Android turns the
   setting back off after we turned it on in the same
   boot (the new-network approval state), the revert
   latch (PrivilegeSelfGrant.enableReverted) answers
   BOOT_STOP_REVERTED and the raise waits for the
   next trigger. A landed raise clears the latch.
   Both pinned by test.
4. Port discovery. TAKEN AND EXTENDED. Their road is
   mDNS first, then a parallel socket sweep of the
   ephemeral range. Ours was mDNS only; it is now
   PrivilegeDiscovery.discoverConnectPort: the fixed
   port first when its setting is on, then mDNS, then
   the bounded sweep (32768 to 60999, worker count
   and per-socket timeout from the named settings
   privilege_sweep_threads and
   privilege_sweep_timeout_ms). A swept port is a
   candidate only; the starter's authenticated
   connect is the verification, as in theirs.
5. The fixed-port switch (tcpip). TAKEN AS A NAMED
   SETTING, DEFAULT OFF. Their default is on at 5555
   because their product is reaching the device from
   other machines at a stable address. Alpha83 only
   reaches the phone's own adbd from the phone
   itself, and switching adbd to a persistent fixed
   TCP port widens the phone's network surface (any
   host can attempt ADB auth against it until adbd
   restarts), while the discovery road already raises
   the bridge with zero taps. Recorded call: default
   off. Settings: privilege_fixed_port_enabled
   (false), privilege_fixed_port (5555). When on, the
   post-start chain runs PrivilegeStarter
   .switchToTcpip (a tcpip:NNNN service request over
   the same authenticated session, then a connect
   verify), and discovery tries that port first.
   The bridge screen's ADB port card carries the
   switch, the port field, and this reasoning in
   plain words.
6. Recovery reconcile: network changes plus a slow
   periodic check. ADAPTED. Theirs rides a foreground
   service with a 4-minute check. Ours:
   Alpha83PrivilegeAutoStart.watchNetwork registers a
   default-network callback (a new network can carry
   a new port and is the common revert cause) and
   armSlowRecheck arms an inexact repeating alarm at
   the named setting privilege_recheck_interval_ms
   (default 900,000 ms, 15 minutes), fired as the
   PRIVILEGE_RECHECK action into the boot receiver,
   which requests one gated raise. Inexact is stated
   plainly: Android may batch it, and no foreground
   service is stood up for this. Each run re-runs the
   same gated decision, so watchers cannot spin a
   loop.
7. Boot and reconcile status reporting with plain
   failure reasons. ADAPTED TO OUR SHAPES. Their
   status endpoint's fields (last status, port state,
   paired, permission held, debugging on, last
   reconcile outcome) land as: the diag channel lines
   every step already emits, the persisted last raise
   outcome (word, plain line, time) in the bridge
   prefs, and the bridge screen's status card, which
   now also shows the secure-settings line (held or
   not held, and what that means after a reboot) and
   the last automatic raise line.
8. TCL-specific auto-start handling. TAKEN. David's
   phone is a TCL, so this is his case. Two halves,
   both adapted from their source: the config
   provider half is new PrivilegeTclAutostart (reads
   the AppBootPolicy JSON at com.tcl.providers.config,
   falling back to com.tcl.config.ConfigProvider;
   adds Alpha83 to serviceStartForegroundWhiteList
   or procWhiteList, or removes it from
   serviceStartForegroundBlackList; advances the
   policy version the way TCL's writer does; writes
   back and verifies by read-back; a quiet no-op
   where no TCL provider answers), and the app-op
   half is PrivilegeStarter.ensureTclAutoStart
   (appops set --uid <package> AUTO_START allow over
   the ADB shell channel, verified by read-back).
   Both run in the post-start chain, only where the
   TCL provider exists.
9. Boot receiver self-repair. TAKEN.
   Alpha83PrivilegeAutoStart.ensureBootReceiverEnabled
   runs at every app start: some builds disable an
   app's boot receiver behind its back, and ours is
   re-enabled when found disabled.
10. Direct boot (LOCKED_BOOT_COMPLETED). ADAPTED
    WITH A STATED LIMIT. Their prefs live in
    device-protected storage so the boot flow can run
    before first unlock. Alpha83's pairing lives in
    credential-encrypted storage, which Android does
    not open until the first unlock, so the raise
    itself cannot run at locked boot. Our receiver
    takes LOCKED_BOOT_COMPLETED to arm the recovery
    watchers only; the raise runs at BOOT_COMPLETED.
    Moving the pairing into device-protected storage
    was NOT taken: it would put the pairing key
    outside the encrypted store for a gain of minutes
    on a phone that is unlocked at reboot in practice.
11. The web interface and HTTPS API (port 9093,
    self-signed TLS identity, 6-digit access code,
    sessions, rate limits, Host and Origin checks,
    and the login, status, pair, permission, reset,
    port, switchport, findport, switch, test, logs,
    and webserver endpoints). NOT TAKEN AS A WEB
    SERVER; ITS JOBS ARE PORTED. A second network
    door into the phone is the opposite of this app's
    shape; every job those endpoints do is done in
    the app instead: status on the bridge screen's
    status card (item 7), the permission retry as
    the "Grant through the bridge" button on that
    card (shown exactly when the server is up and
    the permission is missing), the port controls on
    the ADB port card (item 5), findport and switch
    as the automatic discovery and the post-start
    switch (items 4 and 5), test as the automatic
    raise itself, pair on the bridge screen's
    walk-through, and logs on the diag channel. The
    reset endpoint's job, forgetting the pairing, IS
    ported: PrivilegeFlow.forgetPairing deletes the
    stored ADB keys and every pairing fact, behind
    the bridge screen's "Forget pairing" confirm.
12. The ESPHome and Home Assistant subsystem (off by
    default in theirs, second opt-in for controls,
    encryption key, entities). NOT TAKEN. It is a
    home-automation remote for their app, not part of
    the privilege bridge's job; nothing in Alpha83
    consumes it, and bolting on an unrelated subsystem
    is duplication, not coverage. Named here so the
    drop is a decision, not an omission.

New named settings (David's nothing-hard-coded law;
01-config settings, mirrored field for field in the
bridge PrivilegeConfig and its defaults test, mapped
in app-core privilege_jni, writable from the bridge
screen through the two new Core setters):
privilege_fixed_port_enabled (false),
privilege_fixed_port (5555),
privilege_recheck_interval_ms (900000),
privilege_sweep_threads (32),
privilege_sweep_timeout_ms (300). The recheck and
sweep values are read by the shell from the same
config JSON the core hands it.

## The platform facts, stated plainly

- The one-time Android consent steps cannot be
  performed by any app for the user: turning on
  Developer Options (the Build number taps), turning
  on wireless debugging the first time, approving the
  system pairing dialog with its code, and the
  one-time "Always allow on this network" approval
  are Android's own gates. Alpha83's part is the
  walk-through around them: the bridge screen opens
  on the step needed, deep-links to the Developer
  options page (the deepest settings page Android
  lets an app open; there is no public intent for the
  wireless debugging page itself), and takes the
  pairing code in-app. Everything after that consent
  is automatic, including restarts after reboot.
  This release does not claim the app can remove the
  consent steps.
- The self-grant can be refused by some makers'
  builds: Xiaomi and HyperOS may require Settings,
  Developer options, "USB debugging (Security
  settings)" first (the reference's named example).
  A refusal is recorded, never looped on, and the
  bridge still raises whenever wireless debugging is
  already on.
- Without the secure-settings permission, the bridge
  falls back to raising only when wireless debugging
  is already on; with it, the boot path turns
  wireless debugging on itself. The app is built for
  Android 14 and up; our target devices are in that
  range, where wireless debugging turns off and its
  port randomizes after sleep or reboot, which is
  exactly the gap the self-grant closes.
- David's one-time pairing on his own phone is still
  the step that makes auto-start work there. This
  fix only stops the launch interruption before setup
  exists, removes every tap of ours around the setup
  Android requires, and makes every later start
  automatic.

## What did not change

- Auto-start attempt behavior at launch is otherwise
  as 0.36.60 built it: carriage raise, then the
  pairing raise, verified by the same check.
- The genuine-failure popup keeps its shape, title,
  and recovery button for the previously-working down
  reasons, per David's 2026-12-26 order.

## Gates

Full gates on ubuntu-server, 2026-12-29 (tree at
/mnt/alphaflux-data/lulu/gate-0.36.127, private
CARGO_TARGET_DIR on the RAID): cargo fmt clean
(one rustfmt fix in privilege_jni.rs during the
run, rechecked clean), clippy exit 0, cargo test
--workspace 2,773 passed and 0 failed (2 ignored,
191 test binaries), javac exit 0 with 590 classes
(587 at the pre-expansion commit plus
PrivilegeSelfGrant, PrivilegeTclAutostart, and the
network callback class), and the standalone
PrivilegeNoticePolicyTest 28 passed on the server
as well as locally. No APK was built or published;
that is a separate job on David's word.

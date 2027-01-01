# DRIFT 0.36.143: Linux environment part C, the approval surface

Part B (0.36.142) made the environment execute and handed
this release three things: the PackageInstall ask class,
the pending-approval notification, the deployed-copy
bridge execution with the shell-tier auth sync, and the
marker-abi hardening. All four land here. The proof
exposed two defects in this release's own new wiring;
both are fixed in the shipped tree and recorded below.

## What landed

- PackageInstall, a new non-waivable ask class in
  core/12-approvals (nonwaivable.rs), on the same footing
  as BlockedFloor, LocationAsk, MemoryConfirm,
  PlaybookInstall, and ScreenshotAsk. Its card keeps the
  original's shape: title "Install Linux package?", the
  warning sentence "Warning: the agent is about to
  download and install packages on your device. Confirm
  before proceeding.", and the class label. The header of
  the non-waivable module now states the law in words:
  no settings switch may waive a member. The loop stamps
  the marker on pkg_install by tool name alone, so the
  ask fires at every rung including Full access (decide
  step 3 runs before rung rules; a standing allow does
  not soften it, none is offered, and it never
  auto-continues). The interim approvals-off path also
  gives it the install card's title and what.
- The card is fed by the install closure. core/38-linux-env
  gains preview.rs: install_preview resolves the closure
  against the cached or fetched index and returns the
  requested names, the install set in closure order, the
  dependencies alone, already-installed and unknown
  names, and the total download size; it downloads and
  writes nothing, and an unreadable index degrades to
  the requested names with the card saying the package
  list could not be read. preview_lines renders the card
  lines in a fixed order: packages to install,
  dependencies coming with them, already installed, not
  in the repository, download size (human_bytes), files
  land in the prefix, the not-set-up line when the
  environment is not ready, and the model's reason.
- The wiring: a new ToolRegistry::ask_detail hook
  (default empty) in core/07-agent-loop; the session
  appends the hook's lines to the prompt's what for the
  parked ask. core/31-tools-shell gains pkg_preview.rs
  for the no-environment road (names, a plain line that
  the dependency list and size are not shown there, and
  the reason). The shell registry's hook computes the
  real preview and diag-logs counts only. The composite
  registries (MultiRegistry, RootRegistry) forward the
  hook to the shell family.
- The pending-approval notification as a general
  surface. Which asks ride it: every parked tool ask,
  whatever its class or non-waivable marker, and plan
  approvals. The driver calls the runner's note hooks at
  both park sites. The decision is the pure
  ApprovalNoticePolicy (notify only when the named
  switch is on, the user is not looking at the run, and
  the screen is interactive); the renderer is
  ApprovalNotifier (channel "approvals", importance
  high, one standing notification id, tap opens the
  run's conversation with the waiting-ask extra). The
  switch is approval_notify_enabled in core/01-config
  (default on), plumbed through the approvals JNI and
  the Approvals screen's third card; it governs the
  notification only and its card text says so. On the
  conversation screen, a tool ask that parks while the
  user is not looking at it is held (MainActivity keeps
  the parked action and presents it on resume, or at
  once when the screen is interactive and resumed; a
  screen-off park waits for ScreenGate, as before). The
  notification cancels when the answer lands and when
  the run settles.
- The deployed-copy bridge last-mile execution
  (part B hand-off 1). A new native,
  nativeLinuxEnvDeployPlanJson, stages the prefix
  through part B's deploy machinery and hands back the
  check, deploy, and auth-sync scripts; the auth script
  is deploy.rs's new auth_sync_script, which writes the
  app prefix's provisioned etc/gitconfig (the token
  rewrite included) into the deployed copy, closing
  part B's "the deployed gitconfig is the plain body
  only" gap. The plan JSON carries a credential inside
  the auth script and is never diag-logged. The Java
  drive, ShellTierDeploy, runs the plan through
  PrivilegedControl: app start, after an install or
  update on the environment screen, and from that
  screen's "Deploy shell-tier copy" button. Its states
  are plain words (current, deployed, not installed,
  disabled, bridge down, busy, failed); script text and
  exec output are never logged, exit codes only. The
  environment screen shows the shell-tier state line
  and, on an abi mismatch, a plain line that Update &
  repair reinstalls for this phone.
- The marker-abi hardening (part B hand-off 2). The
  installed-set marker records the provisioning
  device's abi on a "# abi: " line (store.rs:
  marker_abi, record_marker_abi; write_marker
  preserves the line across mark and unmark). Status
  computes abi_mismatch: a prefix whose recorded abi
  differs from the device's reports Broken with the
  whole marked set listed broken, and install and
  repair re-provision it. The record is written at
  install_locked's success exits.

## Two defects the proof exposed, and the fixes

A. The closure lines did not reach the card. The first
   proof build's PackageInstall card carried the title,
   the warning, and the label, but none of the closure
   lines: the session's registry is the composite, and
   MultiRegistry and RootRegistry did not override the
   new ask_detail hook, so the trait default (empty)
   won. Every layer's own unit tests passed; only the
   composed surface showed it. Fix: both composites
   forward the hook (the shell family acts on it; every
   other family keeps the default). Proven by the
   re-run proof on the fixed build: the card carried
   packages, dependencies, size, and landing path.
B. The notification could never post in its own case.
   The runner's "looking" test read
   App.frontConversation(), which names the screen the
   user last stood in and stays set while the app is
   backgrounded, so a backgrounded park always read as
   "looking". Fix: the test reads CurrentActivity (the
   activity in front right now, cleared on pause)
   against the thread's conversation screen. Proven by
   the re-run proof: the notification posted the same
   second the ask parked in the background.

Both fixes are also filed as dataset entries
DA-2027-01-01-01 and DA-2027-01-01-02.

## Decisions and divergences

- android_sdk_install is NOT stamped PackageInstall.
  The original classes it with pkg_install, but this
  release's brief named pkg_install only; the narrower
  road was taken. Part D or a later release can stamp
  it with the same one-line policy change.
- A prefix with no recorded abi (provisioned before
  this release) reads as unknown, not broken: part B
  already fixed the abi source, so an unrecorded
  prefix is not evidence of a wrong one. The record is
  written at the next real install; the ready fast
  path deliberately does not write it, so a no-op
  install never claims a provisioning it did not do.
- The deploy drive only runs on the own-server bridge
  transport. The Shizuku fallback leg of
  PrivilegedControl.runPrivileged still returns null
  (a pre-existing 0.36.59 note), so on that leg the
  drive honestly reports failure or deferral instead
  of pretending. On the proof AVD the bridge was never
  paired: the drive staged the prefix and reported
  "The privilege bridge is not up yet, so the
  shell-tier copy was not deployed." The script
  execution leg on a live bridge is owed on David's
  phone with the finisher.
- A subagent child run's pkg_install card carries no
  closure lines: the child seam (InnerTools) carries
  schemas and lookups only, so the child's registry
  has no ask-detail hook. The ask itself still fires
  with the core card. Wiring the hook through the
  child seam is named work, not done here.
- The ask-detail preview may fetch the index (the
  manager's cached-or-fetch read). On failure the card
  falls back to the requested names with an explicit
  not-shown line; the detail never blocks or delays
  the ask's parking.
- The free proof model sometimes answers in text
  instead of calling the tool, once imitating the
  tool-result narration while nothing ran (the marker
  and the diag log are the ground truth). The ask
  surface cannot fire for a call the model never
  makes; the honesty rule's family owns that case.
  Recorded here so the proof record is complete.

## What part D inherits

- android_sdk_install on the PackageInstall marker
  (named above).
- The ask-detail hook through the subagent child seam.
- The bridge execution leg's on-device proof (with
  the finisher, on David's phone).
- Nothing in the run surface changed here; the
  streaming write card, speed pill, per-step rows
  with real token counts, failure marks, and the
  failure box remain part D's scope untouched.

## Proof

- Gates on ubuntu-server (final tree): cargo test
  --workspace 2,853 passed / 0 failed / 2 ignored,
  clippy exit 0, fmt exit 0, javac 646 classes, all
  14 standalone Java suites green (ApprovalNoticePolicy
  is the new suite, 12 checks).
- Emulator proof in app-captures/captures-0.36.143/
  with evidence.txt: the card at Full access with its
  closure, refusal installs nothing, approval installs
  (marker, binary, and the new "# abi: x86_64" marker
  line), the notification posting in the background
  and its tap landing on the card, and the deploy
  drive's staging plus its plain bridge-down state.

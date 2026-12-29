# DRIFT 0.36.127: no launch popup before setup exists, no tap-to-begin anywhere

## What this release is

David's phone test of 0.36.126 (2026-12-29 18:35 EST):
launching Alpha83 popped "The hands server did not
start / The Alpha83 privilege server has not been
started on this phone yet." His words: "Why am I
getting this error I should not be getting this
error", and his correction the same turn: "No I don't
want a user to have to tap anything."

Cause, verified in the tree before the fix: the
launch check reads NEVER_STARTED when no start token
is stored, which on David's phone is simply true: he
came from 0.36.55, the bridge only reached his phone
in 0.36.124, and no pairing has ever existed there.
Alpha83PrivilegeAutoStart.raiseFromPairing offered
the failure notice for that state at every launch.
NEVER_STARTED is a never-set-up state, not a failure,
and David's standing design (2026-12-26) reserves the
plain popup for auto-start failures.

Base: main at e6c510b (0.36.126 records). Version
0.36.127, versionCode 118.

## Per-part disposition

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
- Policy (new app-android PrivilegeNoticePolicy.java):
  pure, no Android imports, mirroring the core words.
  showLaunchNotice carries the same gate by reason
  word; raiseDue and backoffMs carry the automatic
  raise decision (base 30 s, doubling, cap 5 min, as
  named constants). Pinned by the standalone
  PrivilegeNoticePolicyTest (19 assertions, plain JVM,
  the FailureText pattern).
- Auto-start (Alpha83PrivilegeAutoStart): both
  offerFailure call sites now pass through
  offerLaunchFailure, which consults the policy and
  holds the notice back for NEVER_STARTED (the state
  still lands on the diag channel). The raise body is
  one shared runRaiseAttempt with backoff bookkeeping.
  Two new entries ride it: requestAutoRaise (silent,
  backoff-gated; called when the bridge is found down)
  and onBoot (the boot road). The launch entry and its
  once-per-process raise are otherwise unchanged.
- Boot (new PrivilegeBootReceiver + manifest
  RECEIVE_BOOT_COMPLETED and an exported receiver for
  BOOT_COMPLETED / QUICKBOOT_POWERON): after a reboot,
  with a pairing stored, the raise is attempted at
  boot, silently. The receiver does not start the
  local carriage service (Android restricts background
  service starts); the wireless raise is the boot
  road, and the next app start runs the full launch
  entry as before.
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
  new button deep-links to the Developer options
  settings page, and step 1's text now says plainly
  that turning Developer options on is Android's own
  switch. The Start and Restart buttons stay, labeled
  as the recovery path they already were.

## The platform limit, stated plainly

The one-time Android consent steps cannot be
performed by any app for the user: turning on
Developer Options (the Build number taps), turning
on wireless debugging, and approving the system
pairing dialog with its code are Android's own gates.
Alpha83's part is the walk-through around them: the
bridge screen opens on the step needed, deep-links to
the Developer options page (the deepest settings page
Android lets an app open; there is no public intent
for the wireless debugging page itself), and takes
the pairing code in-app. Everything after that
consent is automatic: the start follows the pairing,
later starts ride the saved pairing at app start, at
boot, and at first need, and retries run on a backoff
with no button. This release does not claim the app
can remove the consent steps.

## What did not change

- Auto-start attempt behavior at launch is otherwise
  as 0.36.60 built it: carriage raise, then the
  pairing raise, verified by the same check.
- The genuine-failure popup keeps its shape, title,
  and recovery button for the previously-working down
  reasons, per David's 2026-12-26 order.
- David's one-time pairing on his own phone is still
  the step that makes auto-start work there. This fix
  only stops the launch interruption before setup
  exists, and removes every tap of ours around the
  setup Android requires.

## Gates

Filled in at landing; see
docs/campaign/0.36.127-landing-state.md for the
receipts.

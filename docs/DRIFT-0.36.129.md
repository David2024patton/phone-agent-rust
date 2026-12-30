# DRIFT 0.36.129: a watchdog on the splash gate, so the raise cannot hang the opening forever

## What this release is

David's order of 2026-12-29 21:35 EST, his words: "Ok
then setup something to make it so the step can't hang
or if it does it forces a reboot or something that
would fix it."

Release 0.36.128 made the privilege bridge's launch
raise the one async step that gates the splash exit,
and its DRIFT stated the open limit plainly: a hang
below the Java layer inside the starter's native call
would hold the latch, and with it the splash, forever;
no Java finally can catch it. This release closes
that limit. Base: main at f2b7e77 (0.36.128 records).
Version 0.36.129, versionCode 120.

## The watchdog

The launch raise now runs under a watchdog
(LaunchRaiseWatchdog, armed in
Alpha83PrivilegeAutoStart.raiseFromPairing): a thread
of its own that waits on the same landed latch the
splash waits on, with a bound. The decisions are the
pure OpeningWatchdogPolicy; the mechanism carries no
Android types, and the shell supplies the actions.
Both are pinned by the standalone JVM suite
OpeningWatchdogTest.

The bound is the named setting
opening_gate_watchdog_ms in core/01-config, surfaced
through Core.nativeMultimodalConfigJson key
openingGateWatchdogMs, with the shipped default
mirrored as a fallback for an unreadable config, the
OpeningActivity emblem-scale shape. No hard-coded
literal carries it.

### The default's derivation

The default is 600,000 ms, derived from the raise's
own step bounds on the launch road, so a healthy
raise, however slow, always lands first and the
watchdog only ever fires on a raise that is truly
hung:

- One discovery pass (PrivilegeDiscovery
  .discoverConnectPort on the launch path): the
  explicit mDNS wait is 4,000 ms, and the sweep
  fallback behind it is capped by its own
  awaitTermination at 120 s. One pass: 124,000 ms.
  (The 120 s cap is the same scale as the privilege
  config's pairing timeout, privilege_pairing_
  timeout_ms at 120,000: the config's standing
  longest single network wait.)
- The post-enable road runs discovery up to four
  times in all (the first pass plus three retries,
  each retry after a 2,000 ms settle sleep):
  4 x 124,000 + 3 x 2,000 = 502,000 ms.
- The starter road (PrivilegeFlow.startWireless into
  PrivilegeStarter.startWireless): the connect
  timeout (privilege_connect_timeout_ms, 15,000),
  the starter timeout (privilege_starter_timeout_ms,
  20,000), and the server-answer poll (10 x 500 ms =
  5,000). Total 40,000 ms.
- Worst healthy launch raise: 502,000 + 40,000 =
  542,000 ms. The default rounds that up to
  600,000 ms, a margin of about 11 percent, which
  also absorbs the self-grant and boot-decision
  steps; those ride local binder calls and the same
  starter caps, and carry no timers of their own.

The stuck grace (how long the watchdog gives the
interrupted thread to die before calling it stuck) is
the privilege config's connect timeout, read from
Core.nativePrivilegeConfigJson: every native network
call on the starter road carries at most that
timeout, so a thread that outlives interrupt plus
grace is in a call with no timeout of its own.

## The recovery ladder

On a fire, the ladder runs in order, each step once
per incident, every step on the diag channel:

1. Record: the raise outcome is persisted with the
   word watchdog_timeout (OpeningWatchdogPolicy
   .RAISE_WORD_WATCHDOG_TIMEOUT, in the recordRaise
   word style), the flow steps to verified_down, and
   a privilege_gate_watchdog pulse fires.
2. Interrupt the raise thread, which clears any
   Java-level wait it sits in.
3. Destroy the privilege server child process where
   the app holds a handle
   (PrivilegeStarter.destroyInFlightStarter). The
   honest shape of this step: the launch road holds
   no such handle. The wireless road starts the
   server detached over the ADB shell channel, so the
   server is the shell identity's child, not ours;
   the one handle the app ever holds is the root
   road's transient su starter process, and that is
   the handle this step reaches. The watchdog's diag
   line says which case it found. The server itself
   is never the target: it is not what hangs, and
   killing it would not clear a stuck call in this
   process.
4. Release the gate: the latch is counted down, the
   splash exits, the app enters. Fail-open is the
   invariant: no state of the bridge can hold the
   splash indefinitely. The bridge's own backoff
   re-raise (0.36.127) proceeds after entry on its
   existing road; the watchdog adds no retry.

Then the last rung, only for a thread still alive
after the interrupt and the grace (the native-call
case):

5. Restart the app process once per boot. The stuck
   call lives in the app process, so killing the
   process clears it; the relaunch is scheduled first
   (AlarmManager with a PendingIntent to
   OpeningActivity, the armSlowRecheck shape) and the
   once-per-boot marker is persisted with commit
   before the kill, so the restarted process finds
   the restart already spent. Guarded by the named
   setting opening_gate_restart_enabled (default on).
6. If the restart is already spent this boot, or the
   switch is off, the gate fails open for the rest of
   the boot instead: a second marker
   (gate_fail_open_boot) makes later launches skip
   the latch and the watchdog entirely, the raise
   still runs unlatched in the background, and the
   app enters without the bridge, with the state
   riding the recorded raise outcome inside under
   the existing failure rules.

The markers are keyed by the boot count
(Settings.Global.BOOT_COUNT through
ShizukuShim.bootCount, the same boot identity the
bridge's paired-boot records already use), so a new
boot starts clean. It is impossible for the restart
to loop: at most one per boot, and after it the worst
case is fail-open, never another restart.

## The platform limit, stated plainly

A whole-phone reboot is NOT part of the ladder, and
cannot be: an app cannot force a phone reboot without
root or a working shell channel, and the shell
channel is the very thing that hung. (With the bridge
up, a reboot could be requested over it, but a hung
raise means the bridge is exactly what is not up.)
The app-process restart is the strongest recovery
available to the app itself, and it is sufficient for
the failure at hand, because the stuck call lives in
the app process. Two further honest limits:

- The watchdog thread is itself Java, in the same
  process. A hang that wedged the whole process, not
  just the raise thread, is outside what any
  in-process watchdog can see; that class of failure
  is the platform's own app-not-responding road.
- If the boot count cannot be read (bootCount
  returns 0), the markers compare against 0, the
  same standing the paired-boot records already
  accept: the failure mode is a gate that fails open
  earlier than it should, never a held splash and
  never a restart loop.

## What did not change

- The healthy path is byte-for-byte the old one: a
  raise that lands inside the bound, fast or slow,
  never hears from the watchdog (the suite pins a
  slow healthy raise at four times the fire case's
  bound with no ladder step run).
- The gate's later-of rule, the emblem side, and the
  notice rules (0.36.127, 0.36.128) are untouched.
  OpeningActivity itself is unchanged; the bound
  lives entirely behind awaitLaunchRaise's latch.
- A watchdog incident does not pop any new surface.
  The failure rides the recorded raise state and,
  where the existing policy warrants it, the existing
  launch notice, exactly as a raise that landed down
  does.

## One race, recorded

If the interrupt clears a Java-level wait and the
raise then lands on its own after the watchdog
recorded the timeout, the raise's own landing records
its real outcome over the watchdog's word. That is
deliberate: the persisted state should end up saying
what actually happened, and the gate was already
released either way.

## Proof

OpeningWatchdogTest (standalone JVM suite, 27 checks)
pins: the policy decisions and fallbacks; the healthy
and slow-healthy paths running no ladder step; a
Java-level hang running the ladder in order with the
release at the bound; a native-style hang (a thread
that swallows interrupts) ending in exactly one
restart; a second hang against the same boot markers
failing open with no second restart; and the restart
switch off failing open. Full gate receipts are in
docs/campaign/0.36.129-landing-state.md.

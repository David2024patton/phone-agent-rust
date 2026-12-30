package net.itak.phoneagent;

import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;

import org.json.JSONObject;

/**
 * The launch seam for the privilege bridge (0.36.59,
 * extended by David's rule of 2026-12-26): the start is
 * auto triggered when Alpha83 starts, with a tiny check
 * to verify it is on. There is no tap to start it.
 * Release 0.36.60 owns the auto-start as the normal
 * path; this class is the entry it stands on.
 *
 * onAppLaunch(ctx) is the programmatic start entry:
 * no UI, no tap, callable from App.onCreate. It runs
 * the tiny verification first (checkJson: one ping, one
 * getUid, one checkPermission, all local binder calls,
 * no network, no waiting), and it either finds the
 * server already up or raises what it can:
 *
 *   - A live privileged binder is already held: the
 *     check returns up, nothing is raised.
 *   - No binder, or a dead one, or an app-level one:
 *     the local carriage service is (re)started so the
 *     binder seam is live at once, and the check is
 *     measured again.
 *   - Still down after the carriage raise: the
 *     shell-identity raise from the persisted pairing
 *     (0.36.60's road: discover the wireless debugging
 *     connect port, run the starter, verify again)
 *     runs on its own thread, once per process, so a
 *     slow raise never blocks the app starting. The
 *     same raise is attempted again whenever the
 *     bridge is needed (requestAutoRaise, with
 *     backoff) and at boot (onBoot, from
 *     PrivilegeBootReceiver). The failure notice is
 *     offered only for a setup that worked before and
 *     now fails (PrivilegeNoticePolicy, 0.36.127):
 *     NEVER_STARTED gets no popup and no tap-to-begin
 *     gate; setup is the walk-through on the
 *     Privilege bridge screen, and pairing is needed
 *     only when the pairing itself is gone or refused.
 *
 * The persisted state rides the prefs file
 * "privilege-bridge": the start token and the started
 * flag (written by Alpha83PrivilegeStarter.newToken
 * and recordServerStarted below), plus the last level
 * and last down reason the check measured, so a
 * surface can read the launch result without
 * re-measuring.
 *
 * The launch raise also runs under a watchdog
 * (0.36.129, LaunchRaiseWatchdog): since 0.36.128 the
 * splash waits on the raise's latch, so the watchdog
 * waits on the same latch with the named bound
 * opening_gate_watchdog_ms and, if the bound passes,
 * runs the recovery ladder (record, interrupt, destroy
 * the child process where a handle is held, release
 * the latch) so no hang can hold the splash forever.
 * A raise thread still stuck after the interrupt is
 * inside a native call in this process, so the ladder's
 * last rung restarts the app process itself, once per
 * boot (the markers below, keyed by the boot count), or
 * fails the gate open for the rest of the boot when
 * that restart is spent or switched off. A whole-phone
 * reboot is not an app's to force; the DRIFT states
 * that limit plainly.
 *
 * check(ctx) and checkJson(ctx) are the tiny
 * verification. The JSON shape is pinned in the core
 * (core/29-privilege-bridge launch.rs LaunchCheck):
 * up, level, server_uid, permission_granted,
 * down_reason (empty when up), user_line.
 *
 * Nothing here throws. The synchronous half never
 * blocks on a timer: a missing binder answers at
 * once. Nothing here logs a value beyond the policy's
 * own diag lines, and the pairing code never reaches
 * this class: the raise rides the stored pairing,
 * not a code.
 */
public final class Alpha83PrivilegeAutoStart {
    private Alpha83PrivilegeAutoStart() {}

    static final String PREFS = "privilege-bridge";
    static final String KEY_STARTED = "server_started_once";
    /** The same flag under the start flow's name. */
    public static final String KEY_STARTED_ONCE = "server_started_once";
    static final String KEY_LAST_LEVEL = "last_level";
    static final String KEY_LAST_REASON = "last_down_reason";
    /** The same key under the start flow's name. */
    public static final String KEY_LAST_DOWN_REASON = "last_down_reason";

    /** Down reason words, mirroring DownReason in the
     *  core launch.rs. */
    public static final String REASON_NO_BINDER = "NO_BINDER";
    public static final String REASON_BINDER_DEAD = "BINDER_DEAD";
    public static final String REASON_APP_LEVEL_ONLY = "APP_LEVEL_ONLY";
    public static final String REASON_PERMISSION_DENIED =
        "PERMISSION_DENIED";
    public static final String REASON_NEVER_STARTED = "NEVER_STARTED";

    /** The watchdog's boot markers (0.36.129): the boot
     *  count (ShizukuShim.bootCount) on which this boot's
     *  one app-process restart was spent, and the boot
     *  count on which the opening gate failed open. A
     *  marker counts only when it equals the current
     *  boot count, so a new boot starts clean and the
     *  restart can never loop inside one boot. */
    static final String KEY_GATE_RESTART_BOOT =
        "gate_restart_boot";
    static final String KEY_GATE_FAIL_OPEN_BOOT =
        "gate_fail_open_boot";

    /** How long after the watchdog's restart decision
     *  the relaunch fires: long enough for the process
     *  kill to land first, short enough that the user
     *  sees the app come back at once. A mechanical
     *  scheduling delay, named here like the starter's
     *  verify timings. */
    private static final long RESTART_DELAY_MS = 1_000L;

    private static volatile boolean raiseAttempted;

    /** Automatic raise bookkeeping for the backoff
     *  road (0.36.127): when the last attempt ran and
     *  how many in a row have failed. In-process on
     *  purpose: a fresh process (app start after a
     *  reboot) is itself a new first attempt, which is
     *  exactly what the boot receiver and the launch
     *  entry are for. */
    private static volatile long lastRaiseAttemptMs;
    private static volatile int raiseFailures;

    /** The launch raise's landed signal (0.36.128): set
     *  when raiseFromPairing starts its thread, counted
     *  down in that thread's finally, so every exit the
     *  raise can take (verified up, verified down, no
     *  pairing, or a thrown failure) lands it exactly
     *  once. The opening splash waits on it through
     *  awaitLaunchRaise so startup loading finishes
     *  behind the emblem instead of spilling onto the
     *  home screen. Null when no raise is in flight. */
    private static volatile java.util.concurrent.CountDownLatch
        launchRaiseLatch;

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try {
            Core.nativePulse(event);
        } catch (Throwable ignored) {}
    }

    /** Forget that the server ever started here
     *  (0.36.127: part of forget-pairing, so the
     *  launch notice treats the phone as never set
     *  up again and stays silent). */
    public static void forgetStarted(Context ctx) {
        try {
            prefs(ctx).edit().putBoolean(KEY_STARTED, false).apply();
        } catch (Throwable ignored) {}
    }

    /** Marks that a privileged server start succeeded
     *  once, so later launches can tell NEVER_STARTED
     *  from a server that ran and stopped, and records
     *  the boot count it landed on. Called by the
     *  starter road when a start lands. */
    public static void recordServerStarted(Context ctx) {
        try {
            SharedPreferences.Editor edit = prefs(ctx).edit();
            edit.putBoolean(KEY_STARTED, true);
            int boot = ShizukuShim.bootCount(ctx);
            if (boot > 0) edit.putInt("started_boot_count", boot);
            edit.apply();
        } catch (Throwable ignored) {}
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS,
            Context.MODE_PRIVATE);
    }

    private static boolean everStarted(Context ctx) {
        try {
            return prefs(ctx).getBoolean(KEY_STARTED, false);
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * The tiny launch verification. Returns the check as
     * a JSONObject with the pinned LaunchCheck fields.
     * Cheap: local binder calls only, and a missing
     * binder answers immediately.
     */
    public static JSONObject checkJson(Context ctx) {
        JSONObject out = new JSONObject();
        boolean held = false;
        boolean alive = false;
        int uid = -1;
        boolean granted = false;
        try {
            held = Alpha83PrivilegeProvider.heldBinder() != null;
            alive = held && Alpha83PrivilegeClient.isAlive(ctx);
            if (alive) {
                uid = Alpha83PrivilegeClient.serverUid(ctx);
                granted = uid >= 0
                    && Alpha83PrivilegeClient.checkPermission(ctx);
            }
        } catch (Throwable t) {
            diag("privilege bridge: launch check failed ("
                + t.getClass().getSimpleName() + ")");
        }
        PrivilegeLevel level = uid < 0
            ? PrivilegeLevel.NONE
            : PrivilegeLevel.fromUid(uid);
        boolean up = level.isPrivileged() && granted;
        String reason = "";
        String userLine = level.userLine;
        if (!up) {
            if (!held && !everStarted(ctx)) {
                reason = REASON_NEVER_STARTED;
                userLine = "The Alpha83 privilege server has"
                    + " not been started on this phone yet.";
            } else if (!held) {
                reason = REASON_NO_BINDER;
                userLine = "The Alpha83 privilege server is"
                    + " not running. It will be started"
                    + " automatically.";
            } else if (!alive) {
                reason = REASON_BINDER_DEAD;
                userLine = "The Alpha83 privilege server"
                    + " stopped answering. It will be started"
                    + " again automatically.";
            } else if (level == PrivilegeLevel.APP) {
                reason = REASON_APP_LEVEL_ONLY;
                userLine = "The Alpha83 privilege server is"
                    + " running at app level only, so it has"
                    + " no extra privilege yet.";
            } else {
                reason = REASON_PERMISSION_DENIED;
                userLine = "The Alpha83 privilege server is"
                    + " running, but Alpha83 does not have"
                    + " permission for it.";
            }
        }
        try {
            out.put("up", up);
            out.put("level", level.name());
            out.put("server_uid", uid);
            out.put("permission_granted", granted);
            out.put("down_reason", reason);
            out.put("user_line", userLine);
            prefs(ctx).edit()
                .putString(KEY_LAST_LEVEL, level.name())
                .putString(KEY_LAST_REASON, reason)
                .apply();
        } catch (Throwable ignored) {}
        diag("privilege bridge: launch check up " + up
            + " level " + level.name() + " uid " + uid
            + " reason " + reason);
        pulse("privilege_launch_check");
        return out;
    }

    /**
     * The programmatic start entry, called at app launch
     * (App.onCreate) with no UI and no tap. Returns the
     * verification check after any raise it could make:
     * when the check is already up, nothing is raised;
     * when it is down, the local carriage is started so
     * the seam is live, and the returned check states
     * the level reached and the plain down reason. When
     * the carriage raise is not enough, the
     * shell-identity raise from the persisted pairing
     * is handed to its own thread (see
     * raiseFromPairing) and this entry returns the
     * check it has; the raise verifies again when it
     * lands and offers the failure notice if it ends
     * down.
     */
    public static JSONObject onAppLaunch(Context ctx) {
        ensureBootReceiverEnabled(ctx);
        JSONObject check = checkJson(ctx);
        if (check.optBoolean("up", false)) return check;
        try {
            Intent intent = new Intent(ctx,
                Alpha83PrivilegeService.class);
            ctx.startService(intent);
            pulse("privilege_launch_raise");
            diag("privilege bridge: launch auto start raised"
                + " the local carriage; the privileged raise"
                + " rides the persisted shell road");
        } catch (Throwable t) {
            diag("privilege bridge: launch auto start could"
                + " not raise the carriage ("
                + t.getClass().getSimpleName() + ")");
        }
        check = checkJson(ctx);
        if (!check.optBoolean("up", false)) {
            raiseFromPairing(ctx, check);
        }
        return check;
    }

    /**
     * The shell-identity raise from the persisted
     * pairing, on its own thread, at most once per
     * process from the launch entry: discover the
     * wireless debugging connect port, run the starter,
     * verify again. Guarded so a failure never blocks
     * the app starting: a failed raise is a recorded
     * state and, only where the policy warrants it, an
     * offered failure notice, not a crash.
     */
    private static void raiseFromPairing(final Context ctx,
                                         final JSONObject check) {
        if (raiseAttempted) return;
        raiseAttempted = true;
        final Context app = ctx.getApplicationContext();
        // The gate's fail-open state for this boot
        // (0.36.129): a boot that already proved the
        // raise can hang, and spent its recovery, does
        // not gate the splash again. The raise still
        // runs, unlatched, as a background attempt the
        // at-need roads can also make; the splash simply
        // never waits on it, so awaitLaunchRaise finds
        // no latch and returns at once.
        final boolean armed =
            OpeningWatchdogPolicy.gateArmed(
                gateFailOpenThisBoot(app));
        final java.util.concurrent.CountDownLatch latch =
            armed
                ? new java.util.concurrent.CountDownLatch(1)
                : null;
        launchRaiseLatch = latch;
        if (!armed) {
            diag("privilege bridge: the opening gate is"
                + " failed open for this boot (an earlier"
                + " launch raise hung and the recovery is"
                + " spent); the raise runs unlatched and"
                + " the splash does not wait on it");
        }
        final Thread raiseThread = new Thread(() -> {
            try {
                runRaiseAttempt(app, check);
            } finally {
                // The landed signal: success, failure,
                // and thrown exits all land here, so a
                // waiter on the splash is never held by
                // a raise that already ended.
                if (latch != null) latch.countDown();
            }
        });
        raiseThread.start();
        if (armed) {
            // The watchdog (0.36.129): the splash waits
            // on this latch, so a hang below the Java
            // layer would hold the opening forever
            // without it. The bound is the named setting
            // opening_gate_watchdog_ms, derived from the
            // raise's own step bounds; the grace is the
            // starter road's connect timeout, the longest
            // any single native network call there runs.
            LaunchRaiseWatchdog.start(latch, raiseThread,
                watchdogBoundMs(app), stuckGraceMs(app),
                new WatchdogActions(app, latch, raiseThread));
        }
    }

    /** Whether the opening gate already failed open in
     *  the current boot (0.36.129): the persisted marker
     *  equals the current boot count. */
    private static boolean gateFailOpenThisBoot(Context ctx) {
        try {
            int boot = ShizukuShim.bootCount(ctx);
            return prefs(ctx).getInt(KEY_GATE_FAIL_OPEN_BOOT,
                -1) == boot;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Whether the current boot has spent its one
     *  app-process restart (0.36.129): the persisted
     *  marker equals the current boot count. */
    private static boolean restartUsedThisBoot(Context ctx) {
        try {
            int boot = ShizukuShim.bootCount(ctx);
            return prefs(ctx).getInt(KEY_GATE_RESTART_BOOT,
                -1) == boot;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Persists a boot marker with commit, not apply:
     *  the restart road kills this process on purpose,
     *  and the marker must be on disk before the kill,
     *  or the restarted process would not see that the
     *  boot already spent its restart. */
    private static void markBoot(Context ctx, String key) {
        try {
            int boot = ShizukuShim.bootCount(ctx);
            prefs(ctx).edit().putInt(key, boot).commit();
        } catch (Throwable ignored) {}
    }

    /** The watchdog bound: the named setting
     *  opening_gate_watchdog_ms through the multimodal
     *  config wire, with the policy's fallback for an
     *  unreadable config. */
    private static long watchdogBoundMs(Context ctx) {
        long configured = 0;
        try {
            String text = Core.nativeMultimodalConfigJson();
            if (text != null) {
                configured = new JSONObject(text).optLong(
                    "openingGateWatchdogMs", 0);
            }
        } catch (Throwable ignored) {}
        return OpeningWatchdogPolicy.boundOrFallback(
            configured);
    }

    /** The watchdog's stuck grace: the privilege
     *  config's connect timeout (privilege_connect_
     *  timeout_ms, shipped at 15 s), the longest any
     *  single native network call on the starter road
     *  may run. A raise thread the interrupt cannot
     *  clear within it is in a call with no timeout of
     *  its own. The literal mirrors the setting's
     *  shipped default for an unreadable config. */
    private static long stuckGraceMs(Context ctx) {
        long grace = 15_000L;
        try {
            String text = Core.nativePrivilegeConfigJson();
            if (text != null) {
                grace = new JSONObject(text).optLong(
                    "connect_timeout_ms", grace);
            }
        } catch (Throwable ignored) {}
        return grace > 0 ? grace : 15_000L;
    }

    /** The restart switch: the named setting
     *  opening_gate_restart_enabled through the same
     *  wire, defaulting on when unreadable, the
     *  policy's fallback. */
    private static boolean restartEnabledSetting(
            Context ctx) {
        try {
            String text = Core.nativeMultimodalConfigJson();
            if (text != null) {
                return new JSONObject(text).optBoolean(
                    "openingGateRestartEnabled",
                    OpeningWatchdogPolicy
                        .FALLBACK_RESTART_ENABLED);
            }
        } catch (Throwable ignored) {}
        return OpeningWatchdogPolicy.FALLBACK_RESTART_ENABLED;
    }

    /**
     * The shell's half of the watchdog ladder
     * (0.36.129): the writes and process acts behind
     * LaunchRaiseWatchdog.Actions. Each method runs on
     * the watchdog thread, at most once per incident,
     * in the ladder's order.
     */
    private static final class WatchdogActions
            implements LaunchRaiseWatchdog.Actions {
        private final Context app;
        private final java.util.concurrent.CountDownLatch
            latch;
        private final Thread raiseThread;

        WatchdogActions(Context app,
                java.util.concurrent.CountDownLatch latch,
                Thread raiseThread) {
            this.app = app;
            this.latch = latch;
            this.raiseThread = raiseThread;
        }

        @Override
        public void recordTimeout() {
            recordRaise(app,
                OpeningWatchdogPolicy
                    .RAISE_WORD_WATCHDOG_TIMEOUT,
                "The privilege raise did not land within"
                + " the opening gate watchdog bound, so"
                + " the opening was released without it."
                + " The bridge keeps its own automatic"
                + " retries after entry.");
            PrivilegeFlow.step(app, "verified_down");
            pulse("privilege_gate_watchdog");
        }

        @Override
        public void interruptRaise() {
            raiseThread.interrupt();
            diag("privilege bridge: watchdog interrupted"
                + " the launch raise thread");
        }

        @Override
        public void destroyChildProcess() {
            boolean destroyed =
                PrivilegeStarter.destroyInFlightStarter();
            diag(destroyed
                ? "privilege bridge: watchdog destroyed"
                    + " the in-flight starter process"
                : "privilege bridge: watchdog found no"
                    + " child process handle to destroy"
                    + " (the wireless road starts the"
                    + " server detached, under the shell"
                    + " identity, and holds none)");
        }

        @Override
        public void releaseGate() {
            latch.countDown();
            diag("privilege bridge: watchdog released the"
                + " opening gate; the app enters without"
                + " waiting for the raise");
        }

        @Override
        public boolean restartEnabled() {
            return restartEnabledSetting(app);
        }

        @Override
        public boolean restartUsedThisBoot() {
            return Alpha83PrivilegeAutoStart
                .restartUsedThisBoot(app);
        }

        @Override
        public void restartAppProcess() {
            // The marker lands first, synchronously:
            // the restarted process must find this boot's
            // restart already spent, or the recovery
            // would loop.
            markBoot(app, KEY_GATE_RESTART_BOOT);
            diag("privilege bridge: watchdog is restarting"
                + " the app process once for this boot;"
                + " the stuck raise call lives in this"
                + " process and dies with it");
            try {
                Intent intent = new Intent(app,
                    OpeningActivity.class);
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                    | Intent.FLAG_ACTIVITY_CLEAR_TASK);
                android.app.PendingIntent pending =
                    android.app.PendingIntent.getActivity(
                        app, 0, intent,
                        android.app.PendingIntent
                            .FLAG_ONE_SHOT
                            | android.app.PendingIntent
                                .FLAG_IMMUTABLE);
                android.app.AlarmManager alarms =
                    (android.app.AlarmManager)
                        app.getSystemService(
                            Context.ALARM_SERVICE);
                if (alarms != null) {
                    alarms.set(
                        android.app.AlarmManager.RTC,
                        System.currentTimeMillis()
                            + RESTART_DELAY_MS,
                        pending);
                }
            } catch (Throwable t) {
                diag("privilege bridge: watchdog could not"
                    + " schedule the relaunch ("
                    + t.getClass().getSimpleName()
                    + "); killing the process anyway, the"
                    + " launcher icon restarts the app");
            }
            android.os.Process.killProcess(
                android.os.Process.myPid());
        }

        @Override
        public void failOpenForBoot() {
            markBoot(app, KEY_GATE_FAIL_OPEN_BOOT);
            diag("privilege bridge: watchdog failed the"
                + " opening gate open for the rest of this"
                + " boot; launches enter without waiting"
                + " on the bridge, and the state rides the"
                + " recorded raise outcome inside");
        }
    }

    /**
     * One raise attempt, shared by the launch entry,
     * the boot entry, and the at-need entry: with a
     * stored pairing, discover the connect port, run
     * the starter, verify again, and record the
     * outcome in the backoff bookkeeping. With no
     * pairing stored there is nothing the app can
     * raise silently (setup is Android's consent steps
     * on the bridge screen), so the attempt is a
     * recorded no-op. The failure notice is offered
     * only through offerLaunchFailure, which holds it
     * back for the never-set-up state.
     */
    private static void runRaiseAttempt(final Context app,
                                        final JSONObject check) {
        try {
            lastRaiseAttemptMs = System.currentTimeMillis();
            if (!PrivilegeFlow.pairingStored(app)) {
                recordRaise(app, "no_pairing",
                    "No pairing is stored yet. The one-time"
                    + " setup on the bridge screen is the step"
                    + " that makes automatic start possible.");
                PrivilegeFlow.step(app, "verified_down");
                offerLaunchFailure(check, true);
                return;
            }
            // The boot decision (0.36.127, from
            // adb-auto-enable): with the secure-settings
            // permission held and wireless debugging off,
            // turn it on ourselves first; without the
            // permission and debugging off, stop at once
            // with the state reported and no retry loop;
            // if Android turned our enable back off,
            // stop and wait for the next trigger instead
            // of fighting it.
            int action = PrivilegeNoticePolicy.bootAction(
                PrivilegeSelfGrant.holdsPermission(app),
                PrivilegeFlow.wirelessDebuggingOn(app),
                PrivilegeSelfGrant.enableReverted(app));
            if (action
                    == PrivilegeNoticePolicy.BOOT_STOP_NO_PERMISSION) {
                recordRaise(app, "no_permission_debugging_off",
                    "Wireless debugging is off and Alpha83"
                    + " does not hold the secure settings"
                    + " permission, so it cannot turn it on."
                    + " The bridge raises by itself whenever"
                    + " wireless debugging is on.");
                diag("privilege bridge: raise stopped;"
                    + " secure settings permission unavailable"
                    + " and wireless debugging is off");
                PrivilegeFlow.step(app, "verified_down");
                return;
            }
            if (action
                    == PrivilegeNoticePolicy.BOOT_STOP_REVERTED) {
                recordRaise(app, "enable_reverted",
                    "Android turned wireless debugging off"
                    + " again after Alpha83 turned it on. A"
                    + " new network may need the one-time"
                    + " Always allow approval on the phone.");
                diag("privilege bridge: raise stopped;"
                    + " Android reverted the wireless"
                    + " debugging enable; waiting for the"
                    + " next trigger, no retry loop");
                PrivilegeFlow.step(app, "verified_down");
                return;
            }
            boolean enabledNow = action
                == PrivilegeNoticePolicy.BOOT_ENABLE_THEN_RAISE;
            if (enabledNow) {
                String outcome =
                    PrivilegeSelfGrant.tryEnableWirelessDebugging(
                        app);
                diag("privilege bridge: boot enable of"
                    + " wireless debugging answered " + outcome);
            }
            PrivilegeFlow.step(app, "auto_start_requested");
            pulse("privilege_launch_raise");
            int port = PrivilegeDiscovery.discoverConnectPort(
                app, 4000);
            if (port <= 0 && enabledNow) {
                // A fresh enable needs the service a
                // moment to advertise; a few passes,
                // then stop (the reference's bounded
                // wait, not a loop).
                for (int i = 0; i < 3 && port <= 0; i++) {
                    try { Thread.sleep(2000); }
                    catch (Throwable ignored) {}
                    port = PrivilegeDiscovery.discoverConnectPort(
                        app, 4000);
                }
            }
            if (port <= 0) {
                port = fallbackPort(app);
            }
            JSONObject step = PrivilegeFlow.startWireless(app, port);
            JSONObject after = checkJson(app);
            pulse("privilege_launch_check");
            if (after.optBoolean("up", false)) {
                raiseFailures = 0;
                PrivilegeSelfGrant.clearEnableLatch(app);
                PrivilegeSelfGrant.ensureGranted(app);
                recordRaise(app, "up",
                    "The privilege server is up.");
                PrivilegeFlow.step(app, "verified_up");
            } else {
                raiseFailures++;
                recordRaise(app, "down",
                    after.optString("user_line", ""));
                PrivilegeFlow.step(app, "verified_down");
                offerLaunchFailure(after, false);
                diag("privilege bridge: launch raise ended in "
                    + "state "
                    + step.optString("state", "unknown"));
            }
        } catch (Throwable t) {
            raiseFailures++;
            diag("privilege bridge: launch auto-start failed ("
                + t.getClass().getSimpleName() + ")");
        }
    }

    /**
     * Offers the launch failure notice for a down
     * check, gated by PrivilegeNoticePolicy (0.36.127):
     * the popup is a failure notice for a setup that
     * worked before and now fails. NEVER_STARTED is a
     * never-set-up state, not a failure: no popup, no
     * tap-to-begin gate; the state stays on the diag
     * channel and setup waits on the bridge screen's
     * walk-through, whose only taps are Android's own.
     */
    private static void offerLaunchFailure(JSONObject check,
                                           boolean needsPairing) {
        String reason = check.optString("down_reason", "");
        if (!PrivilegeNoticePolicy.showLaunchNotice(reason)) {
            diag("privilege bridge: launch notice held back"
                + " for reason " + reason + " (not a failure;"
                + " the bridge is raised automatically when"
                + " it is needed)");
            return;
        }
        PrivilegeLaunchNotice.offerFailure(
            check.optString("user_line", ""), needsPairing);
    }

    /**
     * The at-need raise entry (0.36.127): called when
     * something finds the bridge down (the boot
     * receiver, and PrivilegedControl when a hands
     * action consults readiness). Silent, no UI: when
     * the check is already up, when no pairing is
     * stored, or when the backoff for the failures so
     * far has not elapsed, it does nothing; otherwise
     * it runs one raise attempt on its own thread.
     * Retries ride this road with backoff, never a
     * button the user has to tap.
     */
    public static void requestAutoRaise(Context ctx) {
        if (ctx == null) return;
        final Context app = ctx.getApplicationContext();
        new Thread(() -> {
            try {
                JSONObject check = checkJson(app);
                boolean due = PrivilegeNoticePolicy.raiseDue(
                    check.optBoolean("up", false),
                    PrivilegeFlow.pairingStored(app),
                    System.currentTimeMillis(),
                    lastRaiseAttemptMs, raiseFailures);
                if (due) runRaiseAttempt(app, check);
            } catch (Throwable t) {
                diag("privilege bridge: at-need raise failed ("
                    + t.getClass().getSimpleName() + ")");
            }
        }).start();
    }

    /**
     * The boot entry (0.36.127), called by
     * PrivilegeBootReceiver: after a reboot the server
     * is stopped and the pairing persists, so the same
     * automatic raise the launch entry runs is
     * attempted here, silently, with no app start and
     * no tap. The local carriage service is not
     * started from the boot road (Android restricts
     * background service starts); the wireless raise
     * is the road, and the next app start runs the
     * full launch entry as before.
     */
    public static void onBoot(Context ctx) {
        if (ctx == null) return;
        try {
            JSONObject check = checkJson(ctx);
            if (check.optBoolean("up", false)) return;
            if (!PrivilegeFlow.pairingStored(ctx)) {
                diag("privilege bridge: boot raise skipped,"
                    + " no pairing stored");
                return;
            }
            diag("privilege bridge: boot raise from the"
                + " saved pairing");
            requestAutoRaise(ctx);
        } catch (Throwable t) {
            diag("privilege bridge: boot entry failed ("
                + t.getClass().getSimpleName() + ")");
        }
    }

    /** The last raise outcome, persisted for the
     *  bridge screen's status card (0.36.127: the
     *  port of the reference's status reporting; ours
     *  lands on the diag channel and here, in the
     *  shapes our surfaces already use). */
    static final String KEY_LAST_RAISE_WORD = "last_raise_word";
    static final String KEY_LAST_RAISE_LINE = "last_raise_line";
    static final String KEY_LAST_RAISE_AT = "last_raise_at_ms";

    /** The recheck intent action the slow timer
     *  fires; PrivilegeBootReceiver routes it here. */
    public static final String ACTION_RECHECK =
        "net.itak.phoneagent.PRIVILEGE_RECHECK";

    private static void recordRaise(Context ctx, String word,
                                    String line) {
        try {
            prefs(ctx).edit()
                .putString(KEY_LAST_RAISE_WORD, word)
                .putString(KEY_LAST_RAISE_LINE, line)
                .putLong(KEY_LAST_RAISE_AT,
                    System.currentTimeMillis())
                .apply();
        } catch (Throwable ignored) {}
        diag("privilege bridge: raise outcome " + word
            + (line.isEmpty() ? "" : ": " + line));
    }

    /** The persisted last raise word, or "". */
    public static String lastRaiseWord(Context ctx) {
        try {
            return prefs(ctx).getString(KEY_LAST_RAISE_WORD, "");
        } catch (Throwable t) {
            return "";
        }
    }

    /** The persisted last raise plain line, or "". */
    public static String lastRaiseLine(Context ctx) {
        try {
            return prefs(ctx).getString(KEY_LAST_RAISE_LINE, "");
        } catch (Throwable t) {
            return "";
        }
    }

    /** When the last raise outcome was recorded, ms
     *  since epoch, or 0. */
    public static long lastRaiseAtMs(Context ctx) {
        try {
            return prefs(ctx).getLong(KEY_LAST_RAISE_AT, 0L);
        } catch (Throwable t) {
            return 0L;
        }
    }

    private static volatile boolean networkWatchArmed;

    /**
     * The network-change recovery watch (0.36.127,
     * from adb-auto-enable's reconcile triggers):
     * when the default network changes (a new Wi-Fi
     * can carry a new wireless debugging port, and a
     * network Android has not approved yet is the
     * common reason a boot enable reverts), one
     * automatic raise is requested. Registered once
     * per process; the raise itself is gated by the
     * usual due check and boot decision, so a flappy
     * network cannot spin a loop.
     */
    public static void watchNetwork(final Context ctx) {
        if (ctx == null || networkWatchArmed) return;
        networkWatchArmed = true;
        try {
            final Context app = ctx.getApplicationContext();
            android.net.ConnectivityManager cm =
                (android.net.ConnectivityManager)
                    app.getSystemService(
                        Context.CONNECTIVITY_SERVICE);
            if (cm == null) return;
            cm.registerDefaultNetworkCallback(
                new android.net.ConnectivityManager
                    .NetworkCallback() {
                    @Override
                    public void onAvailable(
                            android.net.Network network) {
                        diag("privilege bridge: network"
                            + " changed; a raise is requested");
                        requestAutoRaise(app);
                    }
                });
        } catch (Throwable t) {
            diag("privilege bridge: network watch could not"
                + " start (" + t.getClass().getSimpleName()
                + ")");
        }
    }

    /**
     * The slow recovery re-check (0.36.127): an
     * inexact repeating alarm at the named interval
     * (privilege_recheck_interval_ms) re-runs the
     * raise decision, so a bridge that went down
     * while the phone sat idle is raised again
     * without any tap. Inexact on purpose: Android
     * may batch it, and the decision it runs is the
     * same gated one (the reference's 4-minute check
     * rides a foreground service; ours does not
     * stand one up for this).
     */
    public static void armSlowRecheck(Context ctx) {
        if (ctx == null) return;
        try {
            Context app = ctx.getApplicationContext();
            long interval = 900_000L;
            try {
                String text = Core.nativePrivilegeConfigJson();
                if (text != null) {
                    interval = new JSONObject(text).optLong(
                        "recheck_interval_ms", interval);
                }
            } catch (Throwable ignored) {}
            if (interval < 60_000L) interval = 60_000L;
            Intent intent = new Intent(app,
                PrivilegeBootReceiver.class);
            intent.setAction(ACTION_RECHECK);
            android.app.PendingIntent pending =
                android.app.PendingIntent.getBroadcast(app, 0,
                    intent,
                    android.app.PendingIntent.FLAG_UPDATE_CURRENT
                        | android.app.PendingIntent
                            .FLAG_IMMUTABLE);
            android.app.AlarmManager alarms =
                (android.app.AlarmManager) app.getSystemService(
                    Context.ALARM_SERVICE);
            if (alarms == null) return;
            alarms.setInexactRepeating(
                android.app.AlarmManager.RTC_WAKEUP,
                System.currentTimeMillis() + interval, interval,
                pending);
        } catch (Throwable t) {
            diag("privilege bridge: slow recheck could not"
                + " arm (" + t.getClass().getSimpleName() + ")");
        }
    }

    /**
     * The boot receiver self-repair (0.36.127, from
     * adb-auto-enable): some builds disable an app's
     * boot receiver behind its back, which silently
     * kills the boot road. On every app start, make
     * sure ours is enabled.
     */
    public static void ensureBootReceiverEnabled(Context ctx) {
        if (ctx == null) return;
        try {
            android.content.ComponentName name =
                new android.content.ComponentName(ctx,
                    PrivilegeBootReceiver.class);
            android.content.pm.PackageManager pm =
                ctx.getPackageManager();
            int state = pm.getComponentEnabledSetting(name);
            if (state
                    != android.content.pm.PackageManager
                        .COMPONENT_ENABLED_STATE_ENABLED
                    && state
                    != android.content.pm.PackageManager
                        .COMPONENT_ENABLED_STATE_DEFAULT) {
                pm.setComponentEnabledSetting(name,
                    android.content.pm.PackageManager
                        .COMPONENT_ENABLED_STATE_ENABLED,
                    android.content.pm.PackageManager
                        .DONT_KILL_APP);
                diag("privilege bridge: boot receiver"
                    + " re-enabled");
            }
        } catch (Throwable ignored) {}
    }

    /**
     * Waits until the launch raise from the persisted
     * pairing has landed, in whatever state it landed
     * (0.36.128). Returns at once when no raise is in
     * flight: the launch check was already up, or no
     * raise was started this process. The raise's own
     * steps carry their own bounds (the discovery wait
     * and the starter's named timeout), and the latch
     * lands in the raise thread's finally, so this wait
     * ends on the raise's success or its failure alike;
     * it never judges the result, it only reports that
     * the landing happened. Callers read the outcome
     * from checkJson or the recorded prefs, as before.
     * An interrupt ends the wait early and restores the
     * interrupt flag; the caller treats that as landed
     * rather than holding a screen hostage to a thread
     * that was asked to stop.
     *
     * The wait is also bounded by construction since
     * 0.36.129: the watchdog armed in raiseFromPairing
     * counts this latch down itself when the raise does
     * not land within opening_gate_watchdog_ms, and in
     * a boot whose gate already failed open no latch is
     * created at all, so this returns at once. No state
     * of the bridge can hold the splash indefinitely.
     */
    public static void awaitLaunchRaise() {
        java.util.concurrent.CountDownLatch latch =
            launchRaiseLatch;
        if (latch == null) return;
        try {
            latch.await();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
    private static int fallbackPort(Context ctx) {
        try {
            String text = Core.nativePrivilegeConfigJson();
            if (text != null) {
                return new JSONObject(text)
                    .optInt("adb_default_port", 5555);
            }
        } catch (Throwable ignored) {}
        return 5555;
    }
}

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
        new Thread(() -> runRaiseAttempt(app, check)).start();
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
                PrivilegeFlow.step(app, "verified_down");
                offerLaunchFailure(check, true);
                return;
            }
            PrivilegeFlow.step(app, "auto_start_requested");
            pulse("privilege_launch_raise");
            int port = PrivilegeDiscovery.discoverPort(app,
                PrivilegeDiscovery.TYPE_CONNECT, 4000);
            if (port <= 0) {
                port = fallbackPort(app);
            }
            JSONObject step = PrivilegeFlow.startWireless(app, port);
            JSONObject after = checkJson(app);
            pulse("privilege_launch_check");
            if (after.optBoolean("up", false)) {
                raiseFailures = 0;
                PrivilegeFlow.step(app, "verified_up");
            } else {
                raiseFailures++;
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

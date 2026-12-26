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
 * no UI, no tap, callable from App.onCreate. It uses
 * the persisted pairing (the start token and the
 * started flag in prefs file "privilege-bridge", written
 * by Alpha83PrivilegeStarter.newToken and
 * recordServerStarted below), and it either raises the
 * server carriage or reports why it cannot:
 *
 *   - A live privileged binder is already held: the
 *     check returns up, nothing is raised.
 *   - No binder, or a dead one, or an app-level one:
 *     the local carriage service is (re)started so the
 *     binder seam is live at once, the check is measured
 *     again, and the result says plainly what level that
 *     reached and why it is not privileged yet. Raising
 *     the server to shell identity from inside the app
 *     still needs the persisted shell road; wiring that
 *     road into this entry is 0.36.60's work, and the
 *     down reason NEVER_STARTED versus NO_BINDER tells
 *     it which case it is in.
 *
 * check(ctx) and checkJson(ctx) are the tiny
 * verification: one ping, one getUid, one
 * checkPermission, all local binder calls, no network,
 * no waiting. The JSON shape is pinned in the core
 * (core/29-privilege-bridge launch.rs LaunchCheck):
 * up, level, server_uid, permission_granted,
 * down_reason (empty when up), user_line.
 *
 * Nothing here throws and nothing here blocks on a
 * timer: a missing binder answers at once.
 */
public final class Alpha83PrivilegeAutoStart {
    private Alpha83PrivilegeAutoStart() {}

    static final String PREFS = "privilege-bridge";
    static final String KEY_STARTED = "server_started_once";
    static final String KEY_LAST_LEVEL = "last_level";
    static final String KEY_LAST_REASON = "last_down_reason";

    /** Down reason words, mirroring DownReason in the
     *  core launch.rs. */
    public static final String REASON_NO_BINDER = "NO_BINDER";
    public static final String REASON_BINDER_DEAD = "BINDER_DEAD";
    public static final String REASON_APP_LEVEL_ONLY = "APP_LEVEL_ONLY";
    public static final String REASON_PERMISSION_DENIED =
        "PERMISSION_DENIED";
    public static final String REASON_NEVER_STARTED = "NEVER_STARTED";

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
     *  from a server that ran and stopped. Called by
     *  the starter road (0.36.60) when a start lands. */
    public static void recordServerStarted(Context ctx) {
        try {
            prefs(ctx).edit().putBoolean(KEY_STARTED, true)
                .apply();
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
     * the level reached and the plain down reason. The
     * shell-identity raise from the persisted pairing is
     * 0.36.60's road into this same entry.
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
                + " rides the persisted shell road (0.36.60)");
        } catch (Throwable t) {
            diag("privilege bridge: launch auto start could"
                + " not raise the carriage ("
                + t.getClass().getSimpleName() + ")");
        }
        return checkJson(ctx);
    }
}

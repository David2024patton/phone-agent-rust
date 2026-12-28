package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONObject;

/**
 * The level check seam between this release's start
 * flow and the 0.36.59 privileged server.
 *
 * One job: answer two questions for the flow's
 * facts, is the server answering, and what level
 * did it report.
 *
 * Landing join (0.36.60): this class is retargeted
 * onto 0.36.59's pinned launch check,
 * Alpha83PrivilegeAutoStart.checkJson, exactly as
 * DRIFT-0.36.60 recorded. Every answer below is
 * read out of that one check: the server counts as
 * answering when the check measured a server uid,
 * ready when the check reads up (a privileged
 * level with permission granted), and the reported
 * level word maps the check's measured level onto
 * the flow's words (ROOT to "root", ADB_SHELL and
 * SYSTEM to "shell", anything else to "none"). The
 * probe no longer reads the ShizukuShim binder
 * shape at all; the flow, the policy, and the
 * surface did not change.
 *
 * Nothing here throws and nothing here logs a
 * value: callers get plain booleans and level words.
 */
public final class PrivilegeProbe {

    /** SharedPreferences file the bridge state
     *  lives in: the same "privilege-bridge" file
     *  the 0.36.59 launch seam names, holding the
     *  start token, the server_started_once flag,
     *  and the last level and down reason beside
     *  this flow's state word, paired boot count,
     *  and last start road. */
    public static final String PREFS = "privilege-bridge";
    public static final String KEY_LAST_ROAD = "last_road";
    public static final String ROAD_WIRELESS = "wireless";
    public static final String ROAD_ROOT = "root";

    private PrivilegeProbe() {}

    /** The pinned launch check, or null when it
     *  cannot run. The one measurement every answer
     *  in this class reads. */
    private static JSONObject check(Context ctx) {
        try {
            return Alpha83PrivilegeAutoStart.checkJson(ctx);
        } catch (Throwable t) {
            return null;
        }
    }

    /** True when Alpha83's privileged server
     *  answers right now: the launch check measured
     *  a server uid for it. */
    public static boolean serverAlive(Context ctx) {
        JSONObject check = check(ctx);
        return check != null && check.optInt("server_uid", -1) >= 0;
    }

    /** True when the launch check reads up: the
     *  server answers at a privileged level and
     *  this app holds its permission. */
    public static boolean serverReady(Context ctx) {
        JSONObject check = check(ctx);
        return check != null && check.optBoolean("up", false);
    }

    /** The level word the facts carry, mapped from
     *  the launch check's measured level: "root"
     *  for ROOT, "shell" for ADB_SHELL and SYSTEM,
     *  "none" when the server did not answer at a
     *  privileged level. */
    public static String reportedLevelWord(Context ctx) {
        JSONObject check = check(ctx);
        if (check == null || check.optInt("server_uid", -1) < 0) {
            return "none";
        }
        String level = check.optString("level", "");
        if ("ROOT".equals(level)) return "root";
        if ("ADB_SHELL".equals(level) || "SYSTEM".equals(level)) {
            return "shell";
        }
        return "none";
    }

    /** Record which road a start ran on, for the
     *  level word above. */
    public static void recordRoad(Context ctx, String road) {
        try {
            ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit().putString(KEY_LAST_ROAD, road).apply();
        } catch (Throwable ignored) {}
    }
}

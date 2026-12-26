package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

/**
 * The level check seam between this release's start
 * flow and the 0.36.59 privileged server.
 *
 * One job: answer two questions for the flow's
 * facts, is the server answering, and what level
 * did it report. The server is 0.36.59's work; it
 * speaks through the same binder shape the existing
 * ShizukuShim guards (0.36.59 retargets the control
 * path to Alpha83's own server), so the probe reads
 * aliveness through the shim and reports the shell
 * level when the server answers and permission is
 * held, or the root level when the last start ran
 * on the root road and the server answers.
 *
 * When 0.36.59's own level check lands, this class
 * is the one file that retargets to it; the flow,
 * the policy, and the surface do not change. The
 * join is recorded in DRIFT-0.36.60.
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

    /** True when Alpha83's privileged server
     *  answers right now. */
    public static boolean serverAlive() {
        try {
            return ShizukuShim.isAlive();
        } catch (Throwable t) {
            return false;
        }
    }

    /** True when the server answers and this app
     *  holds its permission. */
    public static boolean serverReady() {
        try {
            return ShizukuShim.isReady();
        } catch (Throwable t) {
            return false;
        }
    }

    /** The level word the facts carry: "root" when
     *  the last start was the root road and the
     *  server answers, "shell" when the server
     *  answers on the wireless road, "none" when no
     *  server answers. */
    public static String reportedLevelWord(Context ctx) {
        if (!serverAlive()) return "none";
        try {
            SharedPreferences prefs = ctx.getSharedPreferences(
                PREFS, Context.MODE_PRIVATE);
            if (ROAD_ROOT.equals(prefs.getString(KEY_LAST_ROAD, ""))) {
                return "root";
            }
        } catch (Throwable ignored) {}
        return "shell";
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

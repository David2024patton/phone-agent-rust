package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.provider.Settings;

/**
 * The WRITE_SECURE_SETTINGS self-grant and the
 * wireless debugging switch (0.36.127, mechanism
 * proven by mouldybread/adb-auto-enable, MIT; read
 * and adopted 2026-12-29 at David's order).
 *
 * The problem it closes: on Android 14 and later,
 * wireless debugging turns off and its port is
 * randomized after sleep or a reboot, so a saved
 * pairing alone cannot raise the bridge at boot.
 * The proven road:
 *
 * - After the one-time pairing, once the privilege
 *   server is up, Alpha83 grants ITSELF
 *   android.permission.WRITE_SECURE_SETTINGS through
 *   its own bridge (pm grant). No computer, no tap.
 * - With that permission held, the app can write the
 *   adb_wifi_enabled global setting itself, so the
 *   boot and recovery roads turn wireless debugging
 *   back on, discover the current port by mDNS
 *   (never an assumed port), connect with the stored
 *   pairing, and raise the server. Zero taps.
 *
 * The honest limits, which the callers honor:
 * - Some makers' builds refuse the grant unless an
 *   extra developer-security control is allowed
 *   first (Xiaomi's "USB debugging (Security
 *   settings)" is the named example). A refusal is
 *   recorded, never retried in a loop.
 * - A new network can require the one-time "Always
 *   allow on this network" approval; until the user
 *   allows it, Android turns the setting back off.
 *   When that revert is seen, the latch below stops
 *   the self-enable until a raise succeeds, and the
 *   state is reported on the diag channel.
 * - Without the permission, nothing here can turn
 *   wireless debugging on; the raise roads then work
 *   only while it is already on.
 *
 * The latch and the enable record live in the
 * "privilege-bridge" prefs beside the flow's state:
 * wifi_enable_boot is the boot count at which the
 * app last wrote the setting on, and
 * wifi_enable_reverted is set when a later check in
 * the same boot finds the setting off again with no
 * successful raise in between.
 */
public final class PrivilegeSelfGrant {

    public static final String PERMISSION =
        "android.permission.WRITE_SECURE_SETTINGS";
    public static final String SETTING_WIFI_DEBUGGING =
        "adb_wifi_enabled";

    static final String KEY_ENABLE_BOOT = "wifi_enable_boot";
    static final String KEY_ENABLE_REVERTED =
        "wifi_enable_reverted";

    /** tryEnableWirelessDebugging outcomes. */
    public static final String ENABLE_ALREADY_ON = "already_on";
    public static final String ENABLE_TURNED_ON = "turned_on";
    public static final String ENABLE_NO_PERMISSION =
        "no_permission";
    public static final String ENABLE_REFUSED = "refused";
    public static final String ENABLE_REVERTED = "reverted";

    private PrivilegeSelfGrant() {}

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PrivilegeProbe.PREFS,
            Context.MODE_PRIVATE);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** Whether Alpha83 currently holds the secure
     *  settings permission. */
    public static boolean holdsPermission(Context ctx) {
        try {
            return ctx.checkSelfPermission(PERMISSION)
                == PackageManager.PERMISSION_GRANTED;
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * Grants Alpha83 the secure settings permission
     * through its own bridge, once the privilege
     * server is up. Idempotent: a held permission is
     * a no-op success. Returns whether the permission
     * is held when the call ends. A refusal (a maker
     * build's extra security control, a bridge that
     * is not actually up) is a recorded false, never
     * an exception and never a retry loop; the next
     * up-transition tries again.
     */
    public static boolean ensureGranted(Context ctx) {
        if (ctx == null) return false;
        if (!PrivilegeNoticePolicy.selfGrantDue(
                PrivilegeProbe.serverAlive(ctx),
                holdsPermission(ctx))) {
            return holdsPermission(ctx);
        }
        try {
            ShellRun run = PrivilegedControl.runPrivileged(
                new String[]{"pm", "grant",
                    ctx.getPackageName(), PERMISSION},
                10_000L, 2048);
            boolean held = holdsPermission(ctx);
            if (run != null && run.exit == 0 && held) {
                diag("privilege bridge: secure settings"
                    + " permission granted to Alpha83"
                    + " through its own bridge");
                return true;
            }
            diag("privilege bridge: secure settings grant"
                + " did not land (run "
                + (run == null ? "not dispatched"
                    : "exit " + run.exit)
                + ", held " + held + "); some makers"
                + " refuse it behind an extra developer"
                + " security control");
            return held;
        } catch (Throwable t) {
            diag("privilege bridge: secure settings grant"
                + " failed (" + t.getClass().getSimpleName()
                + ")");
            return false;
        }
    }

    /** Whether Android has turned wireless debugging
     *  back off after this app turned it on in the
     *  same boot, with no successful raise since: the
     *  new-network approval state. While latched, the
     *  self-enable does not run again (never loop). */
    public static boolean enableReverted(Context ctx) {
        try {
            SharedPreferences p = prefs(ctx);
            if (p.getBoolean(KEY_ENABLE_REVERTED, false)) {
                return true;
            }
            int enableBoot = p.getInt(KEY_ENABLE_BOOT, 0);
            int boot = ShizukuShim.bootCount(ctx);
            return enableBoot > 0 && boot > 0
                && enableBoot == boot
                && !PrivilegeFlow.wirelessDebuggingOn(ctx);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Clears the revert latch and the enable record:
     *  called when a raise lands, which is the proof
     *  the setting held. */
    public static void clearEnableLatch(Context ctx) {
        try {
            prefs(ctx).edit()
                .remove(KEY_ENABLE_BOOT)
                .remove(KEY_ENABLE_REVERTED)
                .apply();
        } catch (Throwable ignored) {}
    }

    /**
     * Turns wireless debugging on through the secure
     * setting, when the permission is held. Returns
     * one of the ENABLE_ words. When Android turns
     * the setting straight back off (the new-network
     * approval state), the revert latch is set and
     * ENABLE_REVERTED comes back, so callers stop and
     * report instead of retrying.
     */
    public static String tryEnableWirelessDebugging(Context ctx) {
        if (PrivilegeFlow.wirelessDebuggingOn(ctx)) {
            return ENABLE_ALREADY_ON;
        }
        if (enableReverted(ctx)) {
            return ENABLE_REVERTED;
        }
        if (!holdsPermission(ctx)) {
            diag("privilege bridge: wireless debugging is"
                + " off and the secure settings permission"
                + " is not held; the raise stops here"
                + " (no retries)");
            return ENABLE_NO_PERMISSION;
        }
        try {
            Settings.Global.putInt(ctx.getContentResolver(),
                SETTING_WIFI_DEBUGGING, 1);
        } catch (Throwable t) {
            diag("privilege bridge: writing the wireless"
                + " debugging setting was refused ("
                + t.getClass().getSimpleName() + ")");
            return ENABLE_REFUSED;
        }
        try {
            int boot = ShizukuShim.bootCount(ctx);
            if (boot > 0) {
                prefs(ctx).edit()
                    .putInt(KEY_ENABLE_BOOT, boot).apply();
            }
        } catch (Throwable ignored) {}
        if (PrivilegeFlow.wirelessDebuggingOn(ctx)) {
            diag("privilege bridge: wireless debugging"
                + " turned on through the secure setting");
            return ENABLE_TURNED_ON;
        }
        // Android turned it back off at once: the
        // new-network approval state. Latch it and
        // stop; the next network event or app start
        // is the next try, never a loop.
        try {
            prefs(ctx).edit()
                .putBoolean(KEY_ENABLE_REVERTED, true)
                .apply();
        } catch (Throwable ignored) {}
        diag("privilege bridge: Android turned wireless"
            + " debugging off again; a new network may"
            + " need the one-time approval on the device");
        return ENABLE_REVERTED;
    }
}

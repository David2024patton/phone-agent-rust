package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import java.security.SecureRandom;

/**
 * The starter for Alpha83's own privileged server
 * (0.36.59): builds the app_process command that starts
 * Alpha83PrivilegeServer with shell identity, following
 * the public reference pattern, and keeps the start
 * token for the current start. The command shape is
 * pinned in the core too (core/29-privilege-bridge
 * starter.rs).
 *
 * This release builds the starter and states the road
 * plainly. Running the command needs a shell the user
 * controls (ADB from a computer, wireless debugging, or
 * an on-device terminal): an app cannot give itself
 * shell identity. David's rule (2026-12-26) settles the
 * start shape: no tap to start it; the start is auto
 * triggered when Alpha83 starts, with a tiny check to
 * verify it is on. The launch seam for that is
 * Alpha83PrivilegeAutoStart, wired into App.onCreate in
 * this release; release 0.36.60 owns the auto-start as
 * the normal path, including the shell-identity raise
 * from the persisted pairing.
 */
public final class Alpha83PrivilegeStarter {
    private Alpha83PrivilegeStarter() {}

    /** The server entry class, Alpha83 named. */
    public static final String SERVER_ENTRY =
        "net.itak.phoneagent.Alpha83PrivilegeServer";

    /** The app_process nice name of the server. */
    public static final String PROCESS_NAME =
        "alpha83_privilege_server";

    /** The honest limit line, also in the core. */
    public static final String REBOOT_LIMIT_LINE =
        "The Alpha83 privilege server stops when the"
            + " phone restarts. It has to be started again"
            + " inside Alpha83 after a restart.";

    /** The limit line for this release's start road. */
    public static final String START_ROAD_LINE =
        "The Alpha83 privilege server starts"
            + " automatically when Alpha83 starts, and a"
            + " small check verifies it is on. The first"
            + " start on a phone needs one shell step"
            + " (ADB or wireless debugging); the"
            + " automatic start road arrives in the next"
            + " release.";

    private static final String PREFS = "privilege-bridge";
    private static final String KEY_TOKEN = "start_token";

    /** Generates and stores a fresh start token, and
     *  returns it. One token per start. */
    public static String newToken(Context ctx) {
        byte[] raw = new byte[9];
        new SecureRandom().nextBytes(raw);
        StringBuilder sb = new StringBuilder();
        for (byte b : raw) sb.append(String.format("%02x", b));
        String token = sb.toString();
        try {
            SharedPreferences prefs = ctx.getSharedPreferences(
                PREFS, Context.MODE_PRIVATE);
            prefs.edit().putString(KEY_TOKEN, token).apply();
        } catch (Throwable ignored) {}
        return token;
    }

    /** The installed APK path the starter names, or null. */
    public static String apkPath(Context ctx) {
        try {
            return ctx.getPackageManager()
                .getApplicationInfo(IAlpha83Privilege.PACKAGE, 0)
                .sourceDir;
        } catch (Throwable t) {
            return null;
        }
    }

    private static String quote(String arg) {
        return "'" + arg.replace("'", "'\\''") + "'";
    }

    /** The app_process command for one start. */
    public static String serverCommand(Context ctx, String token) {
        String apk = apkPath(ctx);
        if (apk == null) return null;
        return "CLASSPATH=" + quote(apk)
            + " app_process /system/bin --nice-name="
            + PROCESS_NAME + " " + SERVER_ENTRY + " "
            + quote(token == null ? "" : token);
    }

    /** The same command ready to run from a host shell. */
    public static String adbCommand(Context ctx, String token) {
        String inner = serverCommand(ctx, token);
        if (inner == null) return null;
        return "adb shell \"" + inner.replace("\"", "\\\"") + "\"";
    }
}

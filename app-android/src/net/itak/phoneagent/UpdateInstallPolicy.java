package net.itak.phoneagent;

import java.io.File;

/**
 * The privileged install command and its success test (NG35),
 * carried over from the original's UpdateInstallPolicy one for
 * one. The numeric values are the core's named settings
 * update_privileged_install_timeout_ms,
 * update_privileged_install_max_output_chars, and
 * update_install_max_apk_bytes in core/01-config; they are
 * mirrored here because the shell reads them at dispatch time.
 *
 * The command pipes the APK into pm install because Android
 * can reject a shared-storage file descriptor sent over
 * Binder. Success is strict: exit code 0, no timeout, and some
 * output line trimming to exactly "Success".
 */
public final class UpdateInstallPolicy {
    private UpdateInstallPolicy() {}

    /** Largest APK a privileged install will dispatch. */
    public static final long MAX_APK_BYTES = 536_870_912L;

    /** Longest one privileged install command may run. */
    public static final long TIMEOUT_MS = 120_000L;

    /** Cap on the output one privileged install may return. */
    public static final int MAX_OUTPUT_CHARS = 4000;

    /** The staged file name under the external files dir: the
     *  shell uid behind Root and Shizuku can read that path
     *  family, and cannot read the private files dir the
     *  download lands in. */
    public static final String STAGED_NAME = "pending-update.apk";

    /** The folder under the external files dir holding the
     *  staged APK. */
    public static final String STAGED_DIR = "update";

    /**
     * Builds the install command for one staged APK and one
     * Android user id (Process.myUid() / 100000 at the call
     * site). Returns null when the APK is missing, empty, or
     * over the size cap, or the user id is negative: the
     * original refuses with "Update APK is unavailable." and
     * the caller turns that into the not-confirmed error.
     */
    public static String[] command(File apk, int user) {
        if (apk == null || !apk.isFile()) return null;
        long len = apk.length();
        if (len < 1 || len > MAX_APK_BYTES || user < 0) return null;
        String path = "'" + apk.getAbsolutePath()
            .replace("'", "'\\''") + "'";
        return new String[]{"/system/bin/sh", "-c",
            "/system/bin/cat " + path
                + " | /system/bin/pm install -r --user " + user
                + " -S " + len};
    }

    /** The strict success test: exit 0, not timed out, and an
     *  output line that trims to exactly "Success". */
    public static boolean succeeded(int exit, boolean timedOut,
                                    String output) {
        if (exit != 0 || timedOut || output == null) return false;
        for (String line : output.split("\n")) {
            if (line.trim().equals("Success")) return true;
        }
        return false;
    }
}

package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

/**
 * The Linux environment's Java half (0.36.140,
 * environment series part A): thin guarded wrappers
 * over the Core natives that drive core/38-linux-env.
 *
 * Every call is guarded: a native failure reads as an
 * empty answer, never a crash, and nothing here throws
 * into a caller. Diagnostics carry event names and
 * counts only. Installs run on a background thread
 * this class starts; progress is polled from the
 * native progress snapshot while the install runs.
 */
public final class LinuxEnv {
    private LinuxEnv() {}

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    /** Progress and completion for one install. Both
     *  callbacks fire on the install thread; UI
     *  callers hop to the UI thread themselves. */
    public interface InstallCallback {
        /** One progress snapshot, already worded. */
        void onProgress(String line);
        /** The install ended; ok plus the plain
         *  detail sentence. */
        void onDone(boolean ok, String detail);
    }

    /** The live status object, or null when the
     *  native read failed. */
    public static JSONObject status() {
        try {
            String out = Core.nativeLinuxEnvStatusJson();
            if (out == null || out.isEmpty()) return null;
            return new JSONObject(out);
        } catch (Throwable t) {
            diag("linux env: status read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /** The status word: ready, broken, not_installed,
     *  or "" when it could not be read. */
    public static String stateWord() {
        JSONObject o = status();
        return o == null ? "" : o.optString("state", "");
    }

    /** Whether the environment is switched on in
     *  settings. Reads false when the status cannot
     *  be read. */
    public static boolean enabled() {
        JSONObject o = status();
        return o != null && o.optBoolean("enabled", false);
    }

    /** One install through the one install routine,
     *  on a fresh background thread, polling the
     *  progress snapshot about twice a second and
     *  wording it for the callback. The set word is
     *  "core", "full", or a comma separated list of
     *  package names. */
    public static void installAsync(final String set,
            final InstallCallback callback) {
        runNativeAsync(set, callback);
    }

    /** One update through the update road (un-mark
     *  the broken, install the full set plus them),
     *  on a background thread with the same progress
     *  polling as an install. */
    public static void updateAsync(final InstallCallback callback) {
        runNativeAsync("update", callback);
    }

    /** Shared body for the install and update roads:
     *  poll progress on a daemon thread while the
     *  blocking native call runs. */
    private static void runNativeAsync(final String set,
            final InstallCallback callback) {
        new Thread(() -> {
            boolean ok = false;
            String detail = "The install could not run.";
            String event = "";
            try {
                Thread poller = new Thread(() -> {
                    String last = "";
                    while (!Thread.currentThread().isInterrupted()) {
                        String line = progressLine();
                        if (!line.isEmpty() && !line.equals(last)) {
                            last = line;
                            if (callback != null) {
                                callback.onProgress(line);
                            }
                        }
                        try {
                            Thread.sleep(400);
                        } catch (InterruptedException e) {
                            return;
                        }
                    }
                }, "linux-env-progress");
                poller.setDaemon(true);
                poller.start();
                String out = "update".equals(set)
                    ? Core.nativeLinuxEnvUpdateJson()
                    : Core.nativeLinuxEnvInstallJson(set);
                poller.interrupt();
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", detail);
                event = o.optString("event", "");
            } catch (Throwable t) {
                diag("linux env: install failed: "
                    + t.getClass().getSimpleName());
            }
            if (!event.isEmpty()) pulse(event);
            if (callback != null) callback.onDone(ok, detail);
        }, "linux-env-install").start();
    }

    /** The current progress snapshot as parsed JSON, or
     *  null when none can be read. */
    public static JSONObject progressSnapshot() {
        try {
            String out = Core.nativeLinuxEnvProgressJson();
            if (out == null || out.isEmpty()) return null;
            return new JSONObject(out);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Whether an install is running right now (any
     *  phase but the two standing ones). */
    public static boolean progressActive() {
        JSONObject o = progressSnapshot();
        if (o == null) return false;
        String phase = o.optString("phase", "IDLE");
        return !"IDLE".equals(phase) && !"WAITING".equals(phase);
    }

    /** The install's true byte percent during the
     *  DOWNLOADING phase (0.36.146), or -1 when no true
     *  percent exists: the other phases carry package
     *  counts, not bytes, so a bar over them stays
     *  numberless rather than inventing a number. */
    public static int downloadPercent() {
        JSONObject o = progressSnapshot();
        if (o == null) return -1;
        if (!"DOWNLOADING".equals(o.optString("phase", ""))) {
            return -1;
        }
        long downloaded = o.optLong("downloaded_bytes", 0);
        long expected = o.optLong("total_bytes", 0);
        return ProgressPercent.percent(downloaded, expected);
    }

    /** Word the current progress snapshot as one
     *  line, or "" when no install is running. */
    public static String progressLine() {
        try {
            JSONObject o = progressSnapshot();
            if (o == null) return "";
            String phase = o.optString("phase", "IDLE");
            if ("IDLE".equals(phase) || "WAITING".equals(phase)) {
                return "";
            }
            StringBuilder b = new StringBuilder();
            b.append(phaseWord(phase));
            String current = o.optString("current_package", "");
            // org.json words a JSON null as the text
            // "null"; that is no package name.
            if (!current.isEmpty() && !"null".equals(current)) {
                b.append(": ").append(current);
            }
            int completed = o.optJSONArray("completed") == null
                ? 0 : o.optJSONArray("completed").length();
            int total = o.optJSONArray("packages") == null
                ? 0 : o.optJSONArray("packages").length();
            if (total > 0) {
                b.append(" (").append(completed).append("/")
                    .append(total).append(" packages)");
            }
            if ("DOWNLOADING".equals(phase)) {
                long downloaded = o.optLong("downloaded_bytes", 0);
                long expected = o.optLong("total_bytes", 0);
                if (expected > 0) {
                    b.append(" ").append(downloaded * 100 / expected)
                        .append("%");
                }
            }
            return b.toString();
        } catch (Throwable t) {
            return "";
        }
    }

    private static String phaseWord(String phase) {
        switch (phase) {
            case "RESOLVING": return "Working out what to install";
            case "DOWNLOADING": return "Downloading";
            case "VERIFYING": return "Verifying";
            case "UNPACKING": return "Unpacking";
            case "CONFIGURING": return "Finishing";
            default: return "Working";
        }
    }

    /**
     * The app-start repair pass, on a background
     * thread: relinks, re-patches, and reinstalls
     * packages whose files are gone. Never throws
     * and never blocks the caller; a summary lands
     * on the diag channel when anything changed.
     */
    public static void repairAsync(final Context ctx) {
        final Context app = ctx.getApplicationContext();
        new Thread(() -> {
            try {
                String summary = Core.nativeLinuxEnvRepair();
                if (summary != null && !summary.isEmpty()) {
                    diag("linux env: start repair: " + summary);
                }
            } catch (Throwable t) {
                diag("linux env: start repair failed: "
                    + t.getClass().getSimpleName());
            }
        }, "linux-env-repair").start();
    }

    /** Whether a run has raised an environment
     *  request that is still standing. */
    public static boolean requestPending() {
        try {
            String out = Core.nativeLinuxEnvRequestJson();
            if (out == null || out.isEmpty()) return false;
            return new JSONObject(out).optBoolean("pending", false);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Dismiss the standing environment request. */
    public static void dismissRequest() {
        try { Core.nativeLinuxEnvRequestDismiss(); }
        catch (Throwable ignored) {}
    }
}

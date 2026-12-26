package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.provider.Settings;

import org.json.JSONObject;

import java.lang.reflect.Method;
import java.util.concurrent.TimeUnit;

import rikka.shizuku.Shizuku;

/**
 * The Shizuku platform shim (Phase 8 part two): every call
 * into the vendored Shizuku API lives here, guarded, so no
 * Shizuku failure can crash a screen. Shizuku is the
 * transport that lets the capsule send input to the second
 * screen (the virtual display) and lets the session policy
 * know whether the road is open at all.
 *
 * Nothing in this class throws. Every method answers with a
 * plain value: false, 0, or a facts JSON that says what could
 * not be read.
 *
 * One API note: in the vendored 13.1.5 artifact,
 * Shizuku.newProcess is a private static method, so the
 * input road reaches it by reflection. The method shape is
 * the documented one: newProcess(String[], String[], String)
 * returning a Process.
 */
public final class ShizukuShim {

    /** The package of the Shizuku app itself. */
    public static final String SHIZUKU_PACKAGE =
        "moe.shizuku.privileged.api";

    /** The request code our permission asks carry. */
    public static final int REQUEST_CODE = 7001;

    /** SharedPreferences file and key for the boot count the
     *  phone was on when Shizuku permission was paired. The
     *  session policy compares it with the live boot count to
     *  notice a reboot, after which Shizuku needs starting
     *  again. VirtualDisplayTools reads the same file for the
     *  persisted policy state word. */
    public static final String PREFS = "virtual_display";
    public static final String KEY_PAIRED_BOOT = "paired_boot_count";

    /** The longest one input command may run. */
    private static final long INPUT_WAIT_MS = 3000L;

    /** Callback for one permission request, set by the screen
     *  that asked. Kept tiny on purpose: granted or not. */
    public interface PermissionCallback {
        void onPermissionResult(boolean granted);
    }

    private static volatile PermissionCallback pendingCallback;

    private static final Shizuku.OnRequestPermissionResultListener
        RESULT_LISTENER =
            new Shizuku.OnRequestPermissionResultListener() {
                @Override
                public void onRequestPermissionResult(
                        int requestCode, int grantResult) {
                    if (requestCode != REQUEST_CODE) return;
                    PermissionCallback cb = pendingCallback;
                    pendingCallback = null;
                    try {
                        Shizuku.removeRequestPermissionResultListener(
                            RESULT_LISTENER);
                    } catch (Throwable ignored) {}
                    if (cb != null) {
                        cb.onPermissionResult(
                            grantResult
                                == PackageManager.PERMISSION_GRANTED);
                    }
                }
            };

    private ShizukuShim() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** True when the Shizuku app is installed on this phone. */
    public static boolean isInstalled(Context ctx) {
        try {
            if (ctx == null) return false;
            ctx.getPackageManager().getPackageInfo(SHIZUKU_PACKAGE, 0);
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /** True when the Shizuku service answers: a binder is
     *  held, or the service pings back. */
    public static boolean isAlive() {
        try {
            if (Shizuku.getBinder() != null) return true;
        } catch (Throwable ignored) {}
        try {
            return Shizuku.pingBinder();
        } catch (Throwable t) {
            return false;
        }
    }

    /** True when Shizuku is running and this app holds its
     *  permission. */
    public static boolean isPermissionGranted() {
        try {
            if (!isAlive()) return false;
            return Shizuku.checkSelfPermission()
                == PackageManager.PERMISSION_GRANTED;
        } catch (Throwable t) {
            return false;
        }
    }

    /** True when input can be sent right now: Shizuku is
     *  running and the permission is held. */
    public static boolean isReady() {
        return isAlive() && isPermissionGranted();
    }

    /**
     * Asks Shizuku for permission. The one-shot listener
     * forwards the answer to the callback the caller set, and
     * removes itself after the first answer. A request that
     * cannot even be sent calls the callback back with false.
     */
    public static void requestPermission(Context ctx,
                                         PermissionCallback cb) {
        pendingCallback = cb;
        try {
            Shizuku.addRequestPermissionResultListener(RESULT_LISTENER);
            Shizuku.requestPermission(REQUEST_CODE);
        } catch (Throwable t) {
            diag("second screen: the Shizuku permission request "
                + "could not be sent ("
                + t.getClass().getSimpleName() + ")");
            pendingCallback = null;
            try {
                Shizuku.removeRequestPermissionResultListener(
                    RESULT_LISTENER);
            } catch (Throwable ignored) {}
            if (cb != null) cb.onPermissionResult(false);
        }
    }

    /** The phone's boot count, or 0 when it cannot be read.
     *  The count rises by one on every reboot. */
    public static int bootCount(Context ctx) {
        try {
            if (ctx == null) return 0;
            return Settings.Global.getInt(ctx.getContentResolver(),
                Settings.Global.BOOT_COUNT, 0);
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Records the current boot count as the paired boot
     *  count. Called when the Shizuku permission is observed
     *  granted, so the policy can later tell a reboot (the
     *  counts differ) from the pairing session. */
    public static void recordPairedBoot(Context ctx) {
        try {
            if (ctx == null) return;
            int now = bootCount(ctx);
            if (now <= 0) return;
            SharedPreferences prefs = ctx.getSharedPreferences(
                PREFS, Context.MODE_PRIVATE);
            prefs.edit().putInt(KEY_PAIRED_BOOT, now).apply();
        } catch (Throwable t) {
            diag("second screen: the paired boot count could not "
                + "be saved (" + t.getClass().getSimpleName() + ")");
        }
    }

    // ---- Input road -------------------------------------------

    /** Taps one point on the given display through Shizuku.
     *  True only when the input command ran and exited 0. */
    public static boolean inputTap(int display, int x, int y) {
        return runInput(new String[]{"input", "-d",
            String.valueOf(display), "tap",
            String.valueOf(x), String.valueOf(y)});
    }

    /** Swipes on the given display through Shizuku. */
    public static boolean inputSwipe(int display, int x1, int y1,
                                     int x2, int y2,
                                     long durationMs) {
        return runInput(new String[]{"input", "-d",
            String.valueOf(display), "swipe",
            String.valueOf(x1), String.valueOf(y1),
            String.valueOf(x2), String.valueOf(y2),
            String.valueOf(durationMs)});
    }

    /** Sends one key event on the given display through
     *  Shizuku. The keycode is an Android KeyEvent code. */
    public static boolean inputKey(int display, int keycode) {
        return runInput(new String[]{"input", "-d",
            String.valueOf(display), "keyevent",
            String.valueOf(keycode)});
    }

    /**
     * Runs one input command as the Shizuku service. The
     * process is given up to INPUT_WAIT_MS; a command that
     * runs past that is destroyed and reads as a failure.
     */
    private static boolean runInput(String[] command) {
        Process proc = null;
        try {
            if (!isReady()) return false;
            proc = newProcess(command);
            if (proc == null) return false;
            boolean done = proc.waitFor(INPUT_WAIT_MS,
                TimeUnit.MILLISECONDS);
            if (!done) {
                try { proc.destroy(); } catch (Throwable ignored) {}
                diag("second screen: an input command ran too "
                    + "long and was stopped.");
                return false;
            }
            return proc.exitValue() == 0;
        } catch (Throwable t) {
            diag("second screen: an input command failed ("
                + t.getClass().getSimpleName() + ")");
            if (proc != null) {
                try { proc.destroy(); } catch (Throwable ignored) {}
            }
            return false;
        }
    }

    /** Shizuku.newProcess by reflection: in the vendored
     *  13.1.5 artifact the method is private, with the
     *  documented shape (String[], String[], String). */
    private static Process newProcess(String[] command) {
        try {
            Method m = Shizuku.class.getDeclaredMethod("newProcess",
                String[].class, String[].class, String.class);
            m.setAccessible(true);
            Object out = m.invoke(null, command, null, null);
            return out instanceof Process ? (Process) out : null;
        } catch (Throwable t) {
            diag("second screen: the input process could not "
                + "start (" + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    // ---- Privileged install road (NG35) -----------------------
    // The updater's Shizuku rung runs the one install command
    // through the same reflective newProcess road the input
    // commands use. Only already-authorized access is used:
    // isReady() must hold before a run is even attempted, and
    // nothing here requests permission.

    /**
     * Runs one command as the Shizuku service and captures its
     * output, capped at maxOutputChars. Waits up to timeoutMs;
     * a run past that is destroyed and reported timed out. A
     * command that cannot start at all answers notStarted.
     */
    public static ShellRun runPrivileged(String[] command,
                                         long timeoutMs,
                                         int maxOutputChars) {
        Process proc = null;
        try {
            if (!isReady() || command == null) {
                return ShellRun.notStarted();
            }
            proc = newProcess(command);
            if (proc == null) return ShellRun.notStarted();
            java.io.ByteArrayOutputStream sink =
                new java.io.ByteArrayOutputStream();
            Process running = proc;
            Thread drain = new Thread(() -> {
                try (java.io.InputStream in =
                         running.getInputStream()) {
                    byte[] buf = new byte[4096];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        synchronized (sink) {
                            if (sink.size() < maxOutputChars) {
                                sink.write(buf, 0, Math.min(n,
                                    maxOutputChars - sink.size()));
                            }
                        }
                    }
                } catch (Throwable ignored) {}
            });
            drain.setDaemon(true);
            drain.start();
            boolean done = proc.waitFor(timeoutMs,
                TimeUnit.MILLISECONDS);
            if (!done) {
                try { proc.destroy(); } catch (Throwable ignored) {}
                diag("shizuku: a privileged command ran past "
                    + timeoutMs + " ms and was stopped.");
                return new ShellRun(-1, true, sink.toString());
            }
            drain.join(1000);
            return new ShellRun(proc.exitValue(), false,
                sink.toString());
        } catch (Throwable t) {
            diag("shizuku: a privileged command failed ("
                + t.getClass().getSimpleName() + ")");
            if (proc != null) {
                try { proc.destroy(); } catch (Throwable ignored) {}
            }
            return ShellRun.notStarted();
        }
    }

    // ---- Facts --------------------------------------------------

    /**
     * The platform facts the session policy steps on, as one
     * JSON object. paired_boot_count is omitted while no
     * pairing has been recorded; display_id is present only
     * while a session is active. No values beyond state words
     * and counts leave through diagnostics; this JSON goes to
     * the on-device core only.
     */
    public static JSONObject factsJson(Context ctx) {
        JSONObject facts = new JSONObject();
        try {
            boolean installed = isInstalled(ctx);
            boolean alive = isAlive();
            boolean granted = alive && isPermissionGranted();
            facts.put("shizuku_installed", installed);
            facts.put("shizuku_alive", alive);
            facts.put("permission_granted", granted);
            facts.put("boot_count", bootCount(ctx));
            try {
                if (ctx != null) {
                    SharedPreferences prefs =
                        ctx.getSharedPreferences(PREFS,
                            Context.MODE_PRIVATE);
                    if (prefs.contains(KEY_PAIRED_BOOT)) {
                        facts.put("paired_boot_count",
                            prefs.getInt(KEY_PAIRED_BOOT, 0));
                    }
                }
            } catch (Throwable ignored) {}
            int displayId = -1;
            try {
                displayId = VirtualDisplaySession.activeDisplayId();
            } catch (Throwable ignored) {}
            facts.put("session_active", displayId >= 0);
            if (displayId >= 0) {
                facts.put("display_id", displayId);
            }
            String foreground = "";
            try {
                PerceptionService service = PerceptionService.instance();
                if (service != null) {
                    String pkg = service.foregroundPackage();
                    if (pkg != null) foreground = pkg;
                }
            } catch (Throwable ignored) {}
            facts.put("foreground_package", foreground);
        } catch (Throwable t) {
            diag("second screen: the facts could not be built ("
                + t.getClass().getSimpleName() + ")");
        }
        return facts;
    }
}

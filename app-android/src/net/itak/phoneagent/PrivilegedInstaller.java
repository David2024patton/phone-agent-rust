package net.itak.phoneagent;

import android.content.Context;
import android.os.Process;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * The privileged install dispatch (NG35): given a verified
 * update APK and the picked install method, try the privileged
 * route the method names and report exactly one of three
 * outcomes.
 *
 *   UNAVAILABLE  nothing was dispatched: no candidate backend
 *                was installed, running, and already
 *                authorized. The caller falls through to the
 *                system installer for AUTO, and shows the
 *                unavailable-method error for an explicit
 *                ROOT or SHIZUKU pick.
 *   SUCCESS      a backend was dispatched and the install
 *                confirmed under UpdateInstallPolicy's strict
 *                success test. viaLabel names the backend.
 *   FAILED       a backend was dispatched and the install did
 *                not confirm. Terminal: the caller shows the
 *                not-confirmed error; a dispatched install is
 *                never replayed and never falls back.
 *
 * Only already-authorized, already-ready backends are used;
 * nothing in this path asks the user to authorize anything
 * new, matching the original's installUpdate. AUTO tries
 * Shizuku first when it is ready, then Root when it is
 * available: both are silent routes, and Shizuku readiness is
 * a local check while root availability costs one probe.
 *
 * The APK is staged as pending-update.apk in an update folder
 * under the external files dir before dispatch, because the
 * shell uid behind both backends can read that path family
 * and cannot read the private files dir the download lands
 * in. The staged copy is deleted after a confirmed install;
 * after a failed dispatch it stays for the user's own retry,
 * which re-stages anyway.
 */
public final class PrivilegedInstaller {
    private PrivilegedInstaller() {}

    public enum Outcome { UNAVAILABLE, SUCCESS, FAILED }

    public static final class Result {
        public final Outcome outcome;
        /** "Root" or "Shizuku" when a backend was dispatched. */
        public final String viaLabel;

        Result(Outcome outcome, String viaLabel) {
            this.outcome = outcome;
            this.viaLabel = viaLabel == null ? "" : viaLabel;
        }
    }

    private static Result unavailable() {
        return new Result(Outcome.UNAVAILABLE, "");
    }

    /**
     * Attempts the privileged route for the method. SYSTEM
     * never reaches here; the caller runs the system leg for
     * it. Runs blocking shell work: call off the UI thread.
     */
    public static Result tryInstall(Context ctx, File apk,
                                    UpdateInstallMethod method) {
        if (ctx == null || apk == null || method == null
                || method == UpdateInstallMethod.SYSTEM) {
            return unavailable();
        }
        boolean wantShizuku = method == UpdateInstallMethod.SHIZUKU
            || method == UpdateInstallMethod.AUTO;
        boolean wantRoot = method == UpdateInstallMethod.ROOT
            || method == UpdateInstallMethod.AUTO;
        if (wantShizuku && ShizukuShim.isReady()) {
            return dispatch(ctx, apk, true);
        }
        if (wantRoot && RootShell.isAvailable()) {
            return dispatch(ctx, apk, false);
        }
        Core.nativeDiag("update install: no privileged route is "
            + "ready for method " + method.name());
        return unavailable();
    }

    /** Stages the APK where the shell uid can read it, builds
     *  the policy command, and runs it on the picked backend. */
    private static Result dispatch(Context ctx, File apk,
                                   boolean viaShizuku) {
        String via = viaShizuku
            ? UpdateInstallMethod.SHIZUKU.label
            : UpdateInstallMethod.ROOT.label;
        File staged = stage(ctx, apk);
        if (staged == null) {
            Core.nativeDiag("update install: the APK could not be "
                + "staged for " + via);
            return new Result(Outcome.FAILED, via);
        }
        int user = Process.myUid() / 100000;
        String[] command = UpdateInstallPolicy.command(staged, user);
        if (command == null) {
            Core.nativeDiag("update install: the APK is "
                + "unavailable for dispatch via " + via);
            return new Result(Outcome.FAILED, via);
        }
        Core.nativeDiag("update install: dispatching via " + via);
        try {
            Core.nativePulse("update_install_dispatched");
        } catch (Throwable ignored) {}
        ShellRun run = viaShizuku
            ? ShizukuShim.runPrivileged(command,
                UpdateInstallPolicy.TIMEOUT_MS,
                UpdateInstallPolicy.MAX_OUTPUT_CHARS)
            : RootShell.run(command,
                UpdateInstallPolicy.TIMEOUT_MS,
                UpdateInstallPolicy.MAX_OUTPUT_CHARS);
        if (UpdateInstallPolicy.succeeded(run.exit, run.timedOut,
                run.output)) {
            staged.delete();
            Core.nativeDiag("update install: confirmed via " + via);
            return new Result(Outcome.SUCCESS, via);
        }
        Core.nativeDiag("update install: not confirmed via " + via
            + " (exit " + run.exit + ", timed out " + run.timedOut
            + ")");
        return new Result(Outcome.FAILED, via);
    }

    /** Copies the verified APK to the external files staging
     *  path. Null when the copy cannot be made in full. */
    private static File stage(Context ctx, File apk) {
        try {
            File ext = ctx.getExternalFilesDir(null);
            if (ext == null) return null;
            File dir = new File(ext, UpdateInstallPolicy.STAGED_DIR);
            if (!dir.isDirectory() && !dir.mkdirs()) return null;
            File out = new File(dir, UpdateInstallPolicy.STAGED_NAME);
            try (InputStream in = new FileInputStream(apk);
                 OutputStream os = new FileOutputStream(out)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
            }
            return out.length() == apk.length() ? out : null;
        } catch (Throwable t) {
            Core.nativeDiag("update install: staging failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }
}

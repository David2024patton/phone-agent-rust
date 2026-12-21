package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONObject;

import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Self-update from the public releases feed. The Rust core reads
 * the feed, compares version codes, and downloads the new APK
 * (with the same resume logic as the model download) to
 * filesDir/updates/update.apk. This class only reports progress to
 * the activity and hands the finished APK to the system installer.
 * Android always asks the user to confirm the install; no app can
 * skip that without device-owner rights.
 *
 * A downloaded file is never handed to the installer on the
 * download's word alone: verifyUpdateFile checks its length
 * against the feed's byte count and asks the package manager to
 * parse it as this app's own package first. A file that fails
 * either check is deleted with a diagnostics line and reported
 * in plain words, so a corrupt download can never surface as a
 * raw installer error. (On 2026-12-21 a file mixed from two
 * different updates' bytes passed the old length-only check and
 * Android refused it with INSTALL_PARSE_FAILED_UNEXPECTED_EXCEPTION.)
 */
public class Updater {
    public interface Callback {
        void onStatus(String msg);
        void onUpdateReady(File apk, String versionName);
        void onUpToDate();
    }

    /** Info-only result for the launch pop-up: no download runs. */
    public interface InfoCallback {
        void onInfo(boolean available, String versionName, String notes);
        void onInfoError(String error);
    }

    private final Activity activity;
    private final Callback cb;
    private final Handler ui = new Handler(Looper.getMainLooper());

    public Updater(Activity activity, Callback cb) {
        this.activity = activity;
        this.cb = cb;
    }

    private void status(String msg) { ui.post(() -> cb.onStatus(msg)); }

    private int myVersionCode() throws Exception {
        return (int) activity.getPackageManager()
            .getPackageInfo(activity.getPackageName(), 0).getLongVersionCode();
    }

    /**
     * Fetch the feed info only, without downloading anything. The
     * launch pop-up path uses this: an available update is the
     * user's call (Update now runs check(), the same full flow as
     * the menu item). Errors go to onInfoError and nowhere else;
     * the caller keeps them in the diagnostics log.
     */
    public void fetchInfo(InfoCallback icb) {
        new Thread(() -> {
            try {
                String info = Core.nativeFetchUpdateInfo(myVersionCode());
                JSONObject j = new JSONObject(info);
                if (j.has("error")) {
                    String err = j.optString("error", "");
                    ui.post(() -> icb.onInfoError(err));
                } else {
                    boolean available = j.optBoolean("available", false);
                    String name = j.optString("versionName", "");
                    String notes = j.optString("notes", "");
                    ui.post(() -> icb.onInfo(available, name, notes));
                }
            } catch (Exception e) {
                String err = String.valueOf(e.getMessage());
                ui.post(() -> icb.onInfoError(err));
            }
        }).start();
    }

    public void check() {
        new Thread(() -> {
            try {
                int mine = myVersionCode();
                String info = Core.nativeFetchUpdateInfo(mine);
                JSONObject j = new JSONObject(info);
                if (j.has("error")) {
                    status("Update check failed: " + j.optString("error", ""));
                } else if (!j.optBoolean("available", false)) {
                    ui.post(cb::onUpToDate);
                } else {
                    String name = j.optString("versionName", "");
                    String apkUrl = j.optString("apkUrl", "");
                    long bytes = j.optLong("bytes", 0);
                    int versionCode = j.optInt("versionCode", 0);
                    if (bytes <= 0) {
                        // Without the feed's byte count the
                        // finished file cannot be checked, so the
                        // download does not start.
                        Core.nativeDiag("update refused: the feed gave no byte"
                            + " count for " + name + ", so the update was not"
                            + " downloaded");
                        status("Update check failed: the update feed did not"
                            + " say how large the update file is, so it was"
                            + " not downloaded.");
                        return;
                    }
                    status("Update " + name + " found. Downloading it in the background.");
                    final long[] last = {0};
                    String err = Core.nativeDownloadUpdate(apkUrl, bytes, versionCode,
                        (done, total) -> {
                            long now = System.currentTimeMillis();
                            if (now - last[0] > 1000) {
                                last[0] = now;
                                long t = total > 0 ? total : bytes;
                                status("Downloading update: " + (done / 1_000_000)
                                    + " of " + (t / 1_000_000) + " MB");
                            }
                        });
                    if (err == null) err = "download failed";
                    if (err.isEmpty()) {
                        File apk = new File(activity.getFilesDir(),
                            "updates/update.apk");
                        String problem = verifyUpdateFile(apk, bytes);
                        if (problem == null) {
                            ui.post(() -> cb.onUpdateReady(apk, name));
                        } else {
                            Core.nativeDiag("update file refused: " + problem);
                            deleteUpdateLeftovers();
                            status("The update downloaded but did not check"
                                + " out, so nothing was installed. Try the"
                                + " update again.");
                        }
                    } else {
                        status("Update check failed: " + err);
                    }
                }
            } catch (Exception e) {
                status("Update check failed: " + e.getMessage());
            }
        }).start();
    }

    /**
     * Checks a downloaded update file before anyone installs it:
     * its length must equal the feed's byte count (when one is
     * given) and the package manager must parse it as this app's
     * own package. Returns null when the file checks out, else
     * the reason in plain words for the diagnostics log.
     */
    private String verifyUpdateFile(File apk, long expectedBytes) {
        if (!apk.exists()) return "the downloaded file is missing";
        long actual = apk.length();
        if (expectedBytes > 0 && actual != expectedBytes) {
            return "the file is " + actual + " bytes, not the expected "
                + expectedBytes;
        }
        android.content.pm.PackageInfo info = activity.getPackageManager()
            .getPackageArchiveInfo(apk.getAbsolutePath(), 0);
        if (info == null) return "the file does not parse as an app package";
        if (!activity.getPackageName().equals(info.packageName)) {
            return "the file is for " + info.packageName + ", not this app";
        }
        return null;
    }

    /** Deletes the finished update file and every leftover part
     *  file, so a refused download is never picked up again. */
    private void deleteUpdateLeftovers() {
        File dir = new File(activity.getFilesDir(), "updates");
        File[] files = dir.listFiles();
        if (files == null) return;
        for (File f : files) {
            if (f.getName().startsWith("update")) f.delete();
        }
    }

    /** Hands the APK to the system installer. The user taps Install. */
    public void install(File apk) {
        // The last gate before the installer: the same parse and
        // package check the download flow ran, so no caller can
        // hand the installer a file that does not check out.
        String problem = verifyUpdateFile(apk, 0);
        if (problem != null) {
            Core.nativeDiag("install refused: " + problem);
            status("That update file did not check out, so it was not installed.");
            return;
        }
        try {
            PackageInstaller pi = activity.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(activity.getPackageName());
            int sessionId = pi.createSession(params);
            try (PackageInstaller.Session session = pi.openSession(sessionId)) {
                try (OutputStream os = session.openWrite("update", 0, apk.length());
                     InputStream in = new java.io.FileInputStream(apk)) {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
                    session.fsync(os);
                }
                Intent intent = new Intent(activity, UpdateReceiver.class);
                android.app.PendingIntent pending = android.app.PendingIntent.getBroadcast(
                    activity, sessionId, intent,
                    android.app.PendingIntent.FLAG_UPDATE_CURRENT
                        | android.app.PendingIntent.FLAG_MUTABLE);
                session.commit(pending.getIntentSender());
            }
        } catch (Exception e) {
            status("Install failed to start: " + e.getMessage());
        }
    }
}

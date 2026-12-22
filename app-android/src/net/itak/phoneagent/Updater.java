package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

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
 * against the feed's byte count, its SHA-256 fingerprint
 * against the fingerprint the feed published, and its signing
 * certificate against this app's own signing certificate, and
 * asks the package manager to parse it as this app's own
 * package. The feed must carry a fingerprint: an update whose
 * feed entry has none is refused before anything downloads,
 * because a missing fingerprint is not a check that passed.
 * A file that fails any check is deleted with a diagnostics
 * line and reported in plain words, so a corrupt download can
 * never surface as a raw installer error. (On 2026-12-21 a
 * file mixed from two different updates' bytes passed the old
 * length-only check and Android refused it with
 * INSTALL_PARSE_FAILED_UNEXPECTED_EXCEPTION.)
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

    // The expected fingerprint for the update in flight lives
    // in its own small preferences file, written before the
    // download starts so install() can check the file against
    // it again at the last gate.
    private static final String CHECK_PREFS = "update_checks";
    private static final String KEY_EXPECTED_SHA256 = "expected_sha256";

    private final Activity activity;
    private final Callback cb;
    private final Handler ui = new Handler(Looper.getMainLooper());

    public Updater(Activity activity, Callback cb) {
        this.activity = activity;
        this.cb = cb;
    }

    private void status(String msg) { ui.post(() -> cb.onStatus(msg)); }

    /** Shows the update-refused pop-up on the UI thread. */
    private void showRefused(String reason) {
        ui.post(() -> UpdatePrompt.showRefused(activity, reason));
    }

    private void stashExpectedSha256(String sha256) {
        activity.getSharedPreferences(CHECK_PREFS, Activity.MODE_PRIVATE)
            .edit().putString(KEY_EXPECTED_SHA256, sha256).apply();
    }

    private String stashedExpectedSha256() {
        SharedPreferences prefs =
            activity.getSharedPreferences(CHECK_PREFS, Activity.MODE_PRIVATE);
        String sha = prefs.getString(KEY_EXPECTED_SHA256, "");
        return sha == null ? "" : sha;
    }

    private void clearStashedSha256() {
        activity.getSharedPreferences(CHECK_PREFS, Activity.MODE_PRIVATE)
            .edit().remove(KEY_EXPECTED_SHA256).apply();
    }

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
                    String sha256 = j.optString("sha256", "");
                    if (sha256.isEmpty()) {
                        // Fail closed: without the feed's
                        // fingerprint the downloaded file cannot
                        // be checked, so nothing downloads. A
                        // missing fingerprint is never a skipped
                        // check.
                        Core.nativeDiag("update refused: the feed gave no"
                            + " SHA-256 fingerprint for " + name + ", so"
                            + " the update was not downloaded");
                        showRefused("The update feed did not include the"
                            + " file's fingerprint, so the update cannot"
                            + " be checked and was refused.");
                        return;
                    }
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
                    // Stash the expected fingerprint before the
                    // download starts, so install() can check
                    // the file against it again at the last gate.
                    stashExpectedSha256(sha256);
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
                        String problem = verifyUpdateFile(apk, bytes, sha256);
                        if (problem == null) {
                            ui.post(() -> cb.onUpdateReady(apk, name));
                        } else {
                            Core.nativeDiag("update file refused: " + problem);
                            deleteUpdateLeftovers();
                            showRefused("The update was refused: " + problem
                                + " Nothing was installed.");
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
     * given), its SHA-256 fingerprint must match the fingerprint
     * the feed published (when one is given), the package manager
     * must parse it as this app's own package, and one of its
     * signing certificates must be one of this app's own signing
     * certificates. Returns null when the file checks out, else
     * the reason in plain words for the diagnostics log.
     *
     * The download path never passes an empty fingerprint:
     * check() refuses the update before downloading when the
     * feed has none. An empty fingerprint here means the
     * install() last gate found no stash, which is the only
     * path where the fingerprint check is skipped.
     */
    private String verifyUpdateFile(File apk, long expectedBytes,
                                    String expectedSha256) {
        if (!apk.exists()) return "the downloaded file is missing";
        long actual = apk.length();
        if (expectedBytes > 0 && actual != expectedBytes) {
            return "the file is " + actual + " bytes, not the expected "
                + expectedBytes;
        }
        if (expectedSha256 != null && !expectedSha256.isEmpty()) {
            String digestProblem = checkSha256(apk, expectedSha256);
            if (digestProblem != null) return digestProblem;
        }
        PackageManager pm = activity.getPackageManager();
        PackageInfo info = pm.getPackageArchiveInfo(apk.getAbsolutePath(),
            PackageManager.GET_SIGNING_CERTIFICATES);
        if (info == null) return "the file does not parse as an app package";
        if (!activity.getPackageName().equals(info.packageName)) {
            return "the file is for " + info.packageName + ", not this app";
        }
        return checkSigner(pm, info);
    }

    /** Streams the file through SHA-256 and compares the digest
     *  with the feed's fingerprint, as lowercase hex. */
    private String checkSha256(File apk, String expectedSha256) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            try (InputStream in = new FileInputStream(apk)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
            }
            StringBuilder hex = new StringBuilder();
            for (byte b : md.digest()) hex.append(String.format("%02x", b));
            if (!hex.toString().equalsIgnoreCase(expectedSha256.trim())) {
                return "the file's fingerprint (SHA-256) does not match"
                    + " the update feed, so it may not be the file the"
                    + " feed published";
            }
            return null;
        } catch (Exception e) {
            return "the file could not be read to check its fingerprint";
        }
    }

    /**
     * The signer check: the candidate file passes when any of
     * its signing certificates is byte for byte one of the
     * running app's own signing certificates, including the
     * certificates in the running app's signing history. Both
     * sides are read from the package manager at runtime;
     * nothing about either certificate is written into the app.
     * The app's minimum SDK is 29 (build.sh), so the
     * GET_SIGNING_CERTIFICATES / SigningInfo path (API 28 and
     * above) is the only path needed.
     */
    private String checkSigner(PackageManager pm, PackageInfo candidate) {
        List<byte[]> candidateCerts = signerCerts(candidate.signingInfo);
        if (candidateCerts.isEmpty()) {
            return "the file's signing certificate could not be read";
        }
        PackageInfo mine;
        try {
            mine = pm.getPackageInfo(activity.getPackageName(),
                PackageManager.GET_SIGNING_CERTIFICATES);
        } catch (Exception e) {
            return "this app's own signing certificate could not be read";
        }
        List<byte[]> myCerts = signerCerts(mine.signingInfo);
        if (myCerts.isEmpty()) {
            return "this app's own signing certificate could not be read";
        }
        for (byte[] candidateCert : candidateCerts) {
            for (byte[] myCert : myCerts) {
                if (Arrays.equals(candidateCert, myCert)) return null;
            }
        }
        return "the file is signed with a different key than this app,"
            + " so it is not an update from the same maker";
    }

    /** Every signing certificate a SigningInfo carries: the
     *  current signers, plus the full signing certificate
     *  history when the package has one signer with a past. */
    private List<byte[]> signerCerts(SigningInfo signingInfo) {
        List<byte[]> certs = new ArrayList<>();
        if (signingInfo == null) return certs;
        Signature[] signers = signingInfo.hasMultipleSigners()
            ? signingInfo.getApkContentsSigners()
            : signingInfo.getSigningCertificateHistory();
        if (signers == null) return certs;
        for (Signature s : signers) {
            if (s != null) certs.add(s.toByteArray());
        }
        return certs;
    }

    /** Deletes the finished update file and every leftover part
     *  file, so a refused download is never picked up again. The
     *  stashed expected fingerprint goes with them: it belongs
     *  to the refused update only. */
    private void deleteUpdateLeftovers() {
        clearStashedSha256();
        File dir = new File(activity.getFilesDir(), "updates");
        File[] files = dir.listFiles();
        if (files == null) return;
        for (File f : files) {
            if (f.getName().startsWith("update")) f.delete();
        }
    }

    /** Hands the APK to the system installer. The user taps Install. */
    public void install(File apk) {
        // The last gate before the installer: the same checks
        // the download flow ran, with the fingerprint the check
        // stashed before downloading (an empty stash means no
        // fingerprint was stashed, and only then is that one
        // check skipped), so no caller can hand the installer a
        // file that does not check out.
        String problem = verifyUpdateFile(apk, 0, stashedExpectedSha256());
        if (problem != null) {
            Core.nativeDiag("install refused: " + problem);
            showRefused("The update was refused: " + problem
                + " Nothing was installed.");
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

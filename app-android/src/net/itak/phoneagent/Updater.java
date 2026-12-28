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
 * filesDir/updates/update.apk. This class reports progress to
 * the activity and hands the finished, verified APK to the
 * install route the picked method names (UpdateInstallMethod,
 * NG35): a privileged Root or Shizuku dispatch when one is
 * already authorized, or the system installer, where the user
 * taps Install. Verification always runs first, before any
 * method is consulted, and a dispatched privileged install
 * that does not confirm is terminal: never replayed, never
 * silently rerouted to the system installer.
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
        /** The full info shape (byte count and release page
         *  URL, NG36). fetchInfo delivers through this; the
         *  default keeps older callers on the three field
         *  shape. */
        default void onInfoDetail(boolean available, String versionName,
                                  String notes, long bytes,
                                  String releaseUrl) {
            onInfo(available, versionName, notes);
        }
    }

    /** One parsed feed reading, the shape fetchInfo and the
     *  automatic foreground check both consume. */
    static final class Info {
        String error;
        boolean available;
        String versionName = "";
        int versionCode;
        long bytes;
        String notes = "";
        String releaseUrl = "";
    }

    // The expected fingerprint for the update in flight lives
    // in its own small preferences file, written before the
    // download starts so install() can check the file against
    // it again at the last gate. The same file now also holds
    // the persisted state record (UpdateState): phase, offered
    // version, total bytes, and the refusal reason.
    private static final String CHECK_PREFS = UpdateState.PREFS;
    private static final String KEY_EXPECTED_SHA256 = UpdateState.KEY_SHA256;

    // Live state for surfaces, copied from the DownloadService
    // pattern: static volatile fields a surface can poll at the
    // MainActivity precedent's 600 ms cadence instead of relying
    // on a callback into a possibly dead activity. These fields
    // are the in-process mirror only; the persisted record in
    // UpdateState is the truth that survives recreation and
    // process death, and done bytes there are derived from the
    // part file on disk.
    public static volatile String livePhase = UpdateState.PHASE_IDLE;
    public static volatile long liveDoneBytes = 0;
    public static volatile long liveTotalBytes = 0;
    public static volatile String liveVersionName = "";
    public static volatile int liveVersionCode = 0;
    public static volatile boolean downloadRunning = false;

    // The Updater a surface most recently bound to. A download
    // thread reports completion through this owner, not through
    // the instance that started it, so a recreation that
    // rebinds (bind()) never leaves an install firing through a
    // dead activity.
    private static volatile Updater activeUpdater;
    private static final Object DOWNLOAD_LOCK = new Object();

    // The return string the native download hands back when
    // it ended because the user paused it (0.36.111). Must
    // match UPDATE_PAUSED_SENTINEL in app-core download_jni.
    static final String PAUSED_SENTINEL = "update download paused";

    /**
     * The user's Pause action on the running download's card:
     * the ONLY road into the paused phase. It asks the native
     * download to stop at the next buffer boundary (the part
     * file stays as the resume point) and records the pause
     * through UpdateState.pauseDownload, which refuses any
     * record that is not downloading. A pause pressed with no
     * download running does nothing and records nothing, so a
     * stale tap can never dress a later fresh download in a
     * Resume shape. The worker thread, when the native call
     * returns the paused sentinel, keeps this record instead
     * of writing failed.
     */
    public static void requestPause() {
        Updater o = activeUpdater;
        if (o == null || !downloadRunning) return;
        Core.nativeUpdateRequestPause();
        boolean landed = UpdateState.pauseDownload(o.activity);
        if (!landed
                && livePhase.equals(UpdateState.PHASE_DOWNLOADING)) {
            // The live fields say downloading but the record
            // write has not landed yet (the claim window):
            // record the pause from the live fields, which
            // describe the same download.
            UpdateState.write(o.activity, UpdateState.PHASE_PAUSED,
                liveVersionName, liveVersionCode, liveTotalBytes, "");
            landed = true;
        }
        if (landed) {
            setLive(UpdateState.PHASE_PAUSED, liveVersionName,
                liveVersionCode, liveDoneBytes, liveTotalBytes);
            Core.nativeDiag("update_state_pause count=1");
        }
    }

    private final Activity activity;
    private final Callback cb;
    private final Handler ui = new Handler(Looper.getMainLooper());

    public Updater(Activity activity, Callback cb) {
        this.activity = activity;
        this.cb = cb;
    }

    /** Make this instance the live owner surfaces and the
     *  in-flight download report through. */
    public void bind() { activeUpdater = this; }

    private Updater owner() {
        Updater o = activeUpdater;
        return o != null ? o : this;
    }

    private void status(String msg) { ui.post(() -> cb.onStatus(msg)); }

    /** One decimal mebibytes, the original's download
     *  progress format ("%.1f / %.1f MB", NG36). */
    static String mbText(long bytes) {
        return String.format(java.util.Locale.US, "%.1f",
            bytes / 1_048_576.0);
    }

    /** Shows the update-refused pop-up on the UI thread,
     *  through the currently bound owner, so the pop-up lands
     *  on a live activity when one has rebound. */
    private void showRefused(String reason) {
        Updater o = owner();
        o.ui.post(() -> UpdatePrompt.showRefused(o.activity, reason));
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

    static void setLive(String phase, String name, int code,
                        long done, long total) {
        livePhase = phase;
        liveVersionName = name == null ? "" : name;
        liveVersionCode = code;
        liveDoneBytes = done;
        liveTotalBytes = total;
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
            Info r = fetchInfoSync();
            if (r.error != null) {
                String err = r.error;
                ui.post(() -> icb.onInfoError(err));
            } else {
                ui.post(() -> icb.onInfoDetail(r.available, r.versionName,
                    r.notes, r.bytes, r.releaseUrl));
            }
        }).start();
    }

    /** The feed fetch itself, blocking, shared by fetchInfo
     *  and the automatic foreground check. The persisted
     *  offer record is written here so both paths record the
     *  offer the same way. */
    Info fetchInfoSync() {
        Info r = new Info();
        try {
            String info = Core.nativeFetchUpdateInfo(myVersionCode());
            JSONObject j = new JSONObject(info);
            if (j.has("error")) {
                r.error = j.optString("error", "");
                return r;
            }
            r.available = j.optBoolean("available", false);
            r.versionName = j.optString("versionName", "");
            r.versionCode = j.optInt("versionCode", 0);
            r.bytes = j.optLong("bytes", 0);
            r.notes = j.optString("notes", "");
            r.releaseUrl = j.optString("releaseUrl", "");
            if (r.available) {
                // Record the offer in the persisted
                // state record. An active state for this
                // same version already standing is never
                // overwritten by an offer.
                UpdateState.writeOffering(activity, r.versionName,
                    r.versionCode, r.bytes);
            } else {
                UpdateState.clear(activity);
                setLive(UpdateState.PHASE_IDLE, "", 0, 0, 0);
            }
        } catch (Exception e) {
            r.error = String.valueOf(e.getMessage());
        }
        return r;
    }

    /** The available half of an automatic check, handed to
     *  the foreground cadence's caller (HomeActivity), which
     *  owns the prompt. */
    public interface AutoCallback {
        void onAvailable(String versionName, String notes, long bytes,
                         String releaseUrl);
    }

    /**
     * One automatic (non-manual) check attempt, blocking, in
     * the original's UpdateManager.check() shape (NG36):
     * a download or verify in flight counts as success; a
     * persisted ready or refused record for the feed's
     * version also counts as success and is not refetched
     * past this point by the cadence layer (the record is
     * the state the prompt renders); a failed fetch is
     * logged to diagnostics only, never shown, and returns
     * false so ForegroundUpdateChecks retries it. An
     * available update is handed to cb and counts as
     * success; up to date counts as success.
     */
    public boolean checkOnceAutomatic(AutoCallback cb) {
        if (downloadRunning
                || livePhase.equals(UpdateState.PHASE_DOWNLOADING)
                || livePhase.equals(UpdateState.PHASE_VERIFYING)) {
            Core.nativeDiag("automatic update check: a download or"
                + " verify is in flight, counting as success");
            return true;
        }
        UpdateState.Snapshot rec = UpdateState.read(activity);
        if (rec.is(UpdateState.PHASE_DOWNLOADING)
                || rec.is(UpdateState.PHASE_PAUSED)
                || rec.is(UpdateState.PHASE_VERIFYING)
                || rec.is(UpdateState.PHASE_READY)
                || rec.is(UpdateState.PHASE_REFUSED)) {
            Core.nativeDiag("automatic update check: the record holds "
                + rec.phase + " for " + rec.versionName
                + ", counting as success");
            return true;
        }
        Info r = fetchInfoSync();
        if (r.error != null) {
            // Automatic failures stay quiet: diagnostics
            // only, no pop-up, no toast (the original logs
            // Log.w("AppUpdater", ...) and resets to Idle).
            Core.nativeDiag("Automatic update check failed: " + r.error);
            return false;
        }
        if (r.available && cb != null) {
            cb.onAvailable(r.versionName, r.notes, r.bytes, r.releaseUrl);
        }
        return true;
    }

    public void check() {
        bind();
        new Thread(() -> {
            boolean claimed = false;
            boolean started = false;
            boolean handedOff = false;
            String dlName = "";
            int dlCode = 0;
            long dlBytes = 0;
            try {
                int mine = myVersionCode();
                String info = Core.nativeFetchUpdateInfo(mine);
                JSONObject j = new JSONObject(info);
                if (j.has("error")) {
                    status("Update check failed: " + j.optString("error", ""));
                    return;
                }
                if (!j.optBoolean("available", false)) {
                    UpdateState.clear(activity);
                    setLive(UpdateState.PHASE_IDLE, "", 0, 0, 0);
                    ui.post(cb::onUpToDate);
                    return;
                }
                String name = j.optString("versionName", "");
                String apkUrl = j.optString("apkUrl", "");
                long bytes = j.optLong("bytes", 0);
                int versionCode = j.optInt("versionCode", 0);
                String sha256 = j.optString("sha256", "");
                dlName = name;
                dlCode = versionCode;
                dlBytes = bytes;

                // Dedupe and reattach, judged against the
                // persisted record before anything is offered
                // or downloaded. A record for a version the
                // feed no longer offers is stale and cleared
                // inside forFeed.
                UpdateState.Snapshot rec =
                    UpdateState.forFeed(activity, name, versionCode);
                if (rec != null && rec.is(UpdateState.PHASE_REFUSED)) {
                    // A refused update replays its stored
                    // reason; it is never silently re-downloaded.
                    showRefused(rec.reason);
                    return;
                }
                if (rec != null && rec.is(UpdateState.PHASE_READY)) {
                    // Already downloaded and verified: hand the
                    // existing file over, no second download.
                    File apk = UpdateState.finalFile(activity);
                    setLive(UpdateState.PHASE_READY, name, versionCode,
                        bytes, bytes);
                    Updater o = owner();
                    o.ui.post(() -> o.cb.onUpdateReady(apk, name));
                    return;
                }
                synchronized (DOWNLOAD_LOCK) {
                    if (downloadRunning) {
                        if (liveVersionCode == versionCode) {
                            // The same update is already in
                            // flight. Rebind the surface to the
                            // live state (bind() above already
                            // made this instance the owner) and
                            // start nothing second: two writers
                            // on one part file is the hazard this
                            // dedupe exists to close.
                            Core.nativeDiag("update check: download of "
                                + name + " already in flight, reattached");
                            status("Downloading update: "
                                + mbText(liveDoneBytes) + " of "
                                + mbText(liveTotalBytes) + " MB");
                            return;
                        }
                        status("Update check failed: another update is"
                            + " already downloading.");
                        return;
                    }
                    // Claim the one download slot. What the
                    // claim runs is decided below: a verifying
                    // record with its finished file on disk
                    // verifies that file, anything else goes
                    // through the native download, which resumes
                    // a downloading record from its part file.
                    downloadRunning = true;
                    claimed = true;
                }
                boolean resumeVerify = rec != null
                    && rec.is(UpdateState.PHASE_VERIFYING)
                    && UpdateState.finalFile(activity).exists();
                // A paused record reaching the claim is a
                // resume: the user tapped Resume (or Continue)
                // and check() is the road back to downloading.
                // Any other claim is a fresh start. The events
                // are named for the diagnostics channel only.
                boolean wasPaused = rec != null
                    && rec.is(UpdateState.PHASE_PAUSED);
                if (wasPaused) {
                    Core.nativeDiag("update_state_resume count=1");
                } else if (!resumeVerify) {
                    Core.nativeDiag("update_state_fresh_start count=1");
                }

                if (sha256.isEmpty()) {
                    // Fail closed: without the feed's
                    // fingerprint the downloaded file cannot
                    // be checked, so nothing downloads. A
                    // missing fingerprint is never a skipped
                    // check.
                    Core.nativeDiag("update refused: the feed gave no"
                        + " SHA-256 fingerprint for " + name + ", so"
                        + " the update was not downloaded");
                    String reason = "The update feed did not include the"
                        + " file's fingerprint, so the update cannot"
                        + " be checked and was refused.";
                    UpdateState.write(activity, UpdateState.PHASE_REFUSED,
                        name, versionCode, bytes, reason);
                    setLive(UpdateState.PHASE_REFUSED, name, versionCode,
                        0, bytes);
                    showRefused(reason);
                    return;
                }
                if (bytes <= 0) {
                    // Without the feed's byte count the
                    // finished file cannot be checked, so the
                    // download does not start. This refusal now
                    // gets the same pop-up shape as the
                    // fingerprint refusal above.
                    Core.nativeDiag("update refused: the feed gave no byte"
                        + " count for " + name + ", so the update was not"
                        + " downloaded");
                    String reason = "The update feed did not say how large"
                        + " the update file is, so it was not downloaded.";
                    UpdateState.write(activity, UpdateState.PHASE_REFUSED,
                        name, versionCode, bytes, reason);
                    setLive(UpdateState.PHASE_REFUSED, name, versionCode,
                        0, bytes);
                    showRefused(reason);
                    return;
                }
                // Stash the expected fingerprint before the
                // download starts, so install() can check
                // the file against it again at the last gate.
                stashExpectedSha256(sha256);
                started = true;
                if (!resumeVerify && UpdateDownloadService.isEnabled()) {
                    // Background download (0.36.112): the
                    // foreground service owns the download
                    // from here, so it keeps running when
                    // the user switches to another app. The
                    // service runs the same native download
                    // and the same verification, and writes
                    // the same state record; this thread's
                    // claim hands over to it, so the finally
                    // below must not clear the running flag
                    // the service now owns.
                    UpdateState.write(activity,
                        UpdateState.PHASE_DOWNLOADING,
                        name, versionCode, bytes, "");
                    long have = UpdateState.deriveDone(activity,
                        versionCode, bytes, UpdateState.PHASE_DOWNLOADING);
                    setLive(UpdateState.PHASE_DOWNLOADING, name,
                        versionCode, have, bytes);
                    status("Update " + name + " found. Downloading it in the background.");
                    UpdateDownloadService.start(activity, apkUrl, name,
                        versionCode, bytes, sha256);
                    handedOff = true;
                    return;
                }
                String err = "";
                if (!resumeVerify) {
                    UpdateState.write(activity,
                        UpdateState.PHASE_DOWNLOADING,
                        name, versionCode, bytes, "");
                    long have = UpdateState.deriveDone(activity,
                        versionCode, bytes, UpdateState.PHASE_DOWNLOADING);
                    setLive(UpdateState.PHASE_DOWNLOADING, name,
                        versionCode, have, bytes);
                    status("Update " + name + " found. Downloading it in the background.");
                    final long[] last = {0};
                    err = Core.nativeDownloadUpdate(apkUrl, bytes, versionCode,
                        (done, total) -> {
                            // The live fields update on every
                            // callback, unthrottled, so a polling
                            // surface sees the bar move; only the
                            // status string keeps its 1 second
                            // throttle.
                            long t = total > 0 ? total : bytes;
                            liveDoneBytes = done;
                            liveTotalBytes = t;
                            long now = System.currentTimeMillis();
                            if (now - last[0] > 1000) {
                                last[0] = now;
                                status("Downloading update: " + mbText(done)
                                    + " of " + mbText(t) + " MB");
                            }
                        });
                    if (err == null) err = "download failed";
                }
                if (err.isEmpty()) {
                    File apk = UpdateState.finalFile(activity);
                    // Publish the verifying phase before the
                    // check runs, so a surface can show it: the
                    // fingerprint pass over the whole file is
                    // not instant.
                    UpdateState.writePhase(activity,
                        UpdateState.PHASE_VERIFYING, "");
                    setLive(UpdateState.PHASE_VERIFYING, name,
                        versionCode, bytes, bytes);
                    String problem = verifyUpdateFile(apk, bytes, sha256);
                    if (problem == null) {
                        UpdateState.writePhase(activity,
                            UpdateState.PHASE_READY, "");
                        setLive(UpdateState.PHASE_READY, name,
                            versionCode, bytes, bytes);
                        Updater o = owner();
                        o.ui.post(() -> o.cb.onUpdateReady(apk, name));
                    } else {
                        Core.nativeDiag("update file refused: " + problem);
                        deleteUpdateLeftovers();
                        String reason = "The update was refused: " + problem
                            + " Nothing was installed.";
                        UpdateState.write(activity,
                            UpdateState.PHASE_REFUSED,
                            name, versionCode, bytes, reason);
                        setLive(UpdateState.PHASE_REFUSED, name,
                            versionCode, 0, bytes);
                        showRefused(reason);
                    }
                } else if (PAUSED_SENTINEL.equals(err)) {
                    // The user paused this download. The part
                    // file on disk is the resume point and the
                    // record stays paused: not failed, and the
                    // Resume shape now showing is honest,
                    // because a real pause put it there.
                    UpdateState.write(activity,
                        UpdateState.PHASE_PAUSED,
                        name, versionCode, bytes, "");
                    setLive(UpdateState.PHASE_PAUSED, name,
                        versionCode, liveDoneBytes, bytes);
                    status("Update download paused at "
                        + mbText(liveDoneBytes) + " of "
                        + mbText(bytes) + " MB");
                } else {
                    UpdateState.write(activity, UpdateState.PHASE_FAILED,
                        name, versionCode, bytes, err);
                    setLive(UpdateState.PHASE_FAILED, name, versionCode,
                        liveDoneBytes, bytes);
                    status("Update check failed: " + err);
                }
            } catch (Exception e) {
                if (started) {
                    UpdateState.write(activity, UpdateState.PHASE_FAILED,
                        dlName, dlCode, dlBytes,
                        String.valueOf(e.getMessage()));
                    setLive(UpdateState.PHASE_FAILED, dlName, dlCode,
                        liveDoneBytes, dlBytes);
                }
                status("Update check failed: " + e.getMessage());
            } finally {
                if (claimed && !handedOff) {
                    synchronized (DOWNLOAD_LOCK) { downloadRunning = false; }
                }
            }
        }).start();
    }

    // The background service's doors back into this class
    // (0.36.112). The service owns the download's lifetime;
    // these helpers own the outcome publishing, so a
    // background completion and an in-app completion land
    // on the surfaces exactly the same way. When no
    // activity is bound, the persisted record is the
    // outcome: the returning card reads it and renders
    // the finished state, which is the restore the brief
    // asks for.

    /** Claim or release the one download slot, for the
     *  service hand-off. */
    static void setDownloadRunning(boolean running) {
        synchronized (DOWNLOAD_LOCK) { downloadRunning = running; }
    }

    /** The download verified: record ready and hand the
     *  file to the bound owner when one is live. */
    static void publishReady(android.content.Context ctx, String name,
                             int versionCode, long bytes) {
        UpdateState.writePhase(ctx, UpdateState.PHASE_READY, "");
        setLive(UpdateState.PHASE_READY, name, versionCode, bytes, bytes);
        Updater o = activeUpdater;
        if (o != null && o.activity != null) {
            File apk = UpdateState.finalFile(ctx);
            o.ui.post(() -> o.cb.onUpdateReady(apk, name));
        } else {
            Core.nativeDiag("update ready: no live surface is bound;"
                + " the ready record stands for the returning card");
        }
    }

    /** The downloaded file was refused by verification:
     *  record it, drop the leftovers, and show the refusal
     *  when a surface is live. */
    static void publishRefused(android.content.Context ctx, String name,
                               int versionCode, long bytes, String problem) {
        Core.nativeDiag("update file refused: " + problem);
        deleteLeftovers(ctx);
        String reason = "The update was refused: " + problem
            + " Nothing was installed.";
        UpdateState.write(ctx, UpdateState.PHASE_REFUSED,
            name, versionCode, bytes, reason);
        setLive(UpdateState.PHASE_REFUSED, name, versionCode, 0, bytes);
        Updater o = activeUpdater;
        if (o != null && o.activity != null) {
            o.ui.post(() -> UpdatePrompt.showRefused(o.activity, reason));
        }
    }

    /** The download failed: record it with its reason, so
     *  the returning card states why, never a bare failure. */
    static void publishFailed(android.content.Context ctx, String name,
                              int versionCode, long bytes, String err) {
        UpdateState.write(ctx, UpdateState.PHASE_FAILED,
            name, versionCode, bytes, err);
        setLive(UpdateState.PHASE_FAILED, name, versionCode,
            liveDoneBytes, bytes);
        Updater o = activeUpdater;
        if (o != null && o.activity != null) {
            o.ui.post(() -> o.cb.onStatus("Update check failed: " + err));
        }
    }

    /** Deletes the finished update file, every leftover
     *  part file, and the stashed fingerprint, from any
     *  context. */
    static void deleteLeftovers(android.content.Context ctx) {
        ctx.getSharedPreferences(CHECK_PREFS, Activity.MODE_PRIVATE)
            .edit().remove(KEY_EXPECTED_SHA256).apply();
        File dir = new File(ctx.getFilesDir(), "updates");
        File[] files = dir.listFiles();
        if (files == null) return;
        for (File f : files) {
            if (f.getName().startsWith("update")) f.delete();
        }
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
        return verifyFile(activity, apk, expectedBytes, expectedSha256);
    }

    /**
     * The same verification, callable from any context: the
     * background download service (0.36.112) runs it from
     * its service context when the download finishes in
     * the background, so a download that completes while
     * the user is in another app is checked exactly the
     * way an in-app download is checked. Byte count,
     * SHA-256, package parse, and signer, in this order,
     * unchanged from the in-app path.
     */
    static String verifyFile(android.content.Context ctx, File apk,
                             long expectedBytes, String expectedSha256) {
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
        PackageManager pm = ctx.getPackageManager();
        PackageInfo info = pm.getPackageArchiveInfo(apk.getAbsolutePath(),
            PackageManager.GET_SIGNING_CERTIFICATES);
        if (info == null) return "the file does not parse as an app package";
        if (!ctx.getPackageName().equals(info.packageName)) {
            return "the file is for " + info.packageName + ", not this app";
        }
        return checkSigner(ctx, pm, info);
    }

    /** Streams the file through SHA-256 and compares the digest
     *  with the feed's fingerprint, as lowercase hex. */
    private static String checkSha256(File apk, String expectedSha256) {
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
        return checkSigner(activity, pm, candidate);
    }

    private static String checkSigner(android.content.Context ctx,
                                      PackageManager pm,
                                      PackageInfo candidate) {
        List<byte[]> candidateCerts = signerCerts(candidate.signingInfo);
        if (candidateCerts.isEmpty()) {
            return "the file's signing certificate could not be read";
        }
        PackageInfo mine;
        try {
            mine = pm.getPackageInfo(ctx.getPackageName(),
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
    static List<byte[]> signerCerts(SigningInfo signingInfo) {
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
        deleteLeftovers(activity);
    }

    /** True while a download, its verify, or an install is in
     *  flight. The install-method setting refuses changes in
     *  this window, the way the original's setInstallMethod is
     *  a no-op during Downloading or Installing. */
    public static boolean isUpdateInFlight() {
        return downloadRunning
            || livePhase.equals(UpdateState.PHASE_DOWNLOADING)
            || livePhase.equals(UpdateState.PHASE_VERIFYING)
            || livePhase.equals(UpdateState.PHASE_INSTALLING);
    }

    /**
     * Hands the verified APK to the install route the picked
     * method names. Verification (the same last gate the
     * download flow ran) always runs first, before any method
     * is consulted. SYSTEM goes straight to the system
     * installer. ROOT and SHIZUKU dispatch through
     * PrivilegedInstaller when that backend is already
     * authorized, and answer with the unavailable-method error
     * when it is not: an explicit pick never falls back. AUTO
     * tries the privileged routes first and falls through to
     * the system installer only when nothing was dispatched.
     * A dispatched install that does not confirm is terminal:
     * the not-confirmed error, no fallback, no replay.
     */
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
            String reason = "The update was refused: " + problem
                + " Nothing was installed.";
            UpdateState.writePhase(activity,
                UpdateState.PHASE_REFUSED, reason);
            setLive(UpdateState.PHASE_REFUSED, liveVersionName,
                liveVersionCode, 0, liveTotalBytes);
            showRefused(reason);
            return;
        }
        UpdateInstallMethod method =
            UpdateInstallMethod.get(activity);
        Core.nativeDiag("install: method " + method.name()
            + " for " + apk.getName());
        if (method == UpdateInstallMethod.SYSTEM) {
            installViaSystem(apk);
            return;
        }
        // The privileged routes run blocking shell work, so
        // the dispatch leaves the caller's thread; the outcome
        // is posted back through the owner on the UI thread.
        setLive(UpdateState.PHASE_INSTALLING, liveVersionName,
            liveVersionCode, liveTotalBytes, liveTotalBytes);
        new Thread(() -> {
            PrivilegedInstaller.Result r =
                PrivilegedInstaller.tryInstall(activity, apk, method);
            Updater o = owner();
            switch (r.outcome) {
                case SUCCESS: {
                    UpdateState.clear(activity);
                    clearStashedSha256();
                    setLive(UpdateState.PHASE_IDLE, "", 0, 0, 0);
                    String via = r.viaLabel;
                    o.ui.post(() -> {
                        o.cb.onStatus("Installation complete!");
                        UpdatePrompt.showInstalled(o.activity, via);
                    });
                    break;
                }
                case FAILED: {
                    // Dispatched but not confirmed: terminal.
                    // No fallback, no replay, and the record
                    // carries the reason so a recreation shows
                    // the same words.
                    String reason =
                        UpdateInstallMethod.ERROR_NOT_CONFIRMED;
                    UpdateState.writePhase(activity,
                        UpdateState.PHASE_FAILED, reason);
                    setLive(UpdateState.PHASE_FAILED, liveVersionName,
                        liveVersionCode, 0, liveTotalBytes);
                    showRefused(reason);
                    break;
                }
                default: {
                    setLive(UpdateState.PHASE_READY, liveVersionName,
                        liveVersionCode, liveTotalBytes,
                        liveTotalBytes);
                    if (method == UpdateInstallMethod.AUTO) {
                        // Nothing was dispatched: AUTO falls
                        // through to the system installer.
                        o.ui.post(() -> o.installViaSystem(apk));
                    } else {
                        // An explicit pick never falls back.
                        showRefused(
                            UpdateInstallMethod.ERROR_UNAVAILABLE);
                    }
                    break;
                }
            }
        }).start();
    }

    /**
     * The system installer leg: the PackageInstaller session
     * commit, where the user taps Install. When installs from
     * this source are not allowed (API 26+), the leg stops
     * before committing: the plain pop-up carries the
     * original's wording and the unknown-sources settings open
     * for this app, so the user can grant it and tap Update
     * again.
     */
    private void installViaSystem(File apk) {
        // The session path's own checks (U25): minSdk, ABI,
        // and signer, run here before any session exists, on
        // top of the verifyUpdateFile gate install() already
        // re-ran. A failure is terminal for this leg: the
        // plain reason goes to the diagnostics channel and
        // the refused pop-up, the record carries it, and no
        // session is created.
        if (InstallerSessionChecks.ENABLED) {
            String sessionProblem = InstallerSessionChecks.check(activity, apk);
            if (sessionProblem != null) {
                Core.nativeDiag("install refused by the session"
                    + " checks: " + sessionProblem);
                String reason = "The update was refused: "
                    + sessionProblem + " Nothing was installed.";
                UpdateState.writePhase(activity,
                    UpdateState.PHASE_REFUSED, reason);
                setLive(UpdateState.PHASE_REFUSED, liveVersionName,
                    liveVersionCode, 0, liveTotalBytes);
                showRefused(reason);
                return;
            }
            Core.nativeDiag("install: session checks passed for "
                + apk.getName());
        }
        if (android.os.Build.VERSION.SDK_INT >= 26
                && !activity.getPackageManager()
                    .canRequestPackageInstalls()) {
            Core.nativeDiag("install: installs from this source "
                + "are not allowed; opening unknown-sources "
                + "settings");
            showRefused(
                UpdateInstallMethod.ERROR_NEED_INSTALL_PERMISSION);
            try {
                Intent grant = new Intent(
                    android.provider.Settings
                        .ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    android.net.Uri.parse(
                        "package:" + activity.getPackageName()));
                activity.startActivity(grant);
            } catch (Exception e) {
                Core.nativeDiag("install: unknown-sources settings "
                    + "could not open: " + e.getMessage());
            }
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
            // The handoff happened: the record has done its
            // job and clears, so the next launch does not show
            // a ready state for an install already handed over.
            UpdateState.clear(activity);
            clearStashedSha256();
            setLive(UpdateState.PHASE_IDLE, "", 0, 0, 0);
        } catch (Exception e) {
            status("Install failed to start: " + e.getMessage());
        }
    }
}

package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

import org.json.JSONObject;

import java.io.File;

/**
 * Foreground service for the self-update download
 * (0.36.112, the 0.36.11 remainder David ordered built
 * on 2026-12-27).
 *
 * Before this service, Updater.check() ran the download
 * on a plain thread in the app process. Switching to
 * another app left the process killable, and the thread
 * died with it: only the persisted UpdateState record
 * and the part file survived, so the returning card
 * showed a paused download. This service owns the
 * download's lifetime while it runs: Android keeps a
 * foreground service's process alive for the download,
 * the progress notification the platform requires shows
 * live progress, and a wake lock holds the CPU for the
 * transfer.
 *
 * Nothing about the download itself changes. The bytes
 * move through the same Rust engine call
 * (Core.nativeDownloadUpdate, core/03-downloader), with
 * the same resumable part file and the same progress
 * callback; the finished file runs the same byte count
 * and SHA-256 verification (Updater.verifyFile) before
 * anything is called ready. Progress publishes to the
 * same places the in-app path published: Updater's live
 * fields (unthrottled, for the polling card) and the
 * persisted UpdateState record's phases. The service
 * writes no per tick state: done bytes are the part
 * file's length, derived at read time exactly as
 * before, so when the user returns, the card restores
 * at the service's real progress, and a finished
 * download restores as ready.
 *
 * Hand-off shape: start (Updater hands over after its
 * refusal gates), progress publish (engine callback),
 * completion (verifying, then ready), failure with its
 * reason stated (Updater.publishFailed), refusal with
 * its reason (Updater.publishRefused). The state
 * machine these events follow is pinned by the host
 * tests in core/29-update-download.
 *
 * Every value comes from the named settings
 * (update_download_* in core/01-config), read once
 * through Core.nativeUpdateDownloadServiceJson. The
 * FALLBACK constants are those same defaults, used only
 * if the settings JSON cannot be read at all. Telemetry
 * is one pulse per hand-off event, event names only,
 * from the same configuration: never a URL, never the
 * fingerprint, never file contents.
 */
public class UpdateDownloadService extends Service {
    // Intent extras, the hand-off contract from Updater.
    static final String EXTRA_URL = "apkUrl";
    static final String EXTRA_NAME = "versionName";
    static final String EXTRA_CODE = "versionCode";
    static final String EXTRA_BYTES = "bytes";
    static final String EXTRA_SHA256 = "sha256";

    // The named settings' defaults, used only when the
    // settings JSON cannot be read (the
    // ForegroundUpdateChecks pattern).
    static final boolean FALLBACK_ENABLED = true;
    static final String FALLBACK_CHANNEL_ID = "update_download";
    static final int FALLBACK_NOTIFICATION_ID = 2;
    static final long FALLBACK_PROGRESS_NOTIFY_MS = 1_000L;
    static final long FALLBACK_WAKE_LOCK_MAX_MS = 3_600_000L;
    static final String FALLBACK_EVENT_STARTED = "update_download_started";
    static final String FALLBACK_EVENT_DONE = "update_download_done";
    static final String FALLBACK_EVENT_FAILED = "update_download_failed";
    static final String FALLBACK_EVENT_REFUSED = "update_download_refused";

    private static volatile boolean running = false;

    private String channelId = FALLBACK_CHANNEL_ID;
    private int notificationId = FALLBACK_NOTIFICATION_ID;
    private long progressNotifyMs = FALLBACK_PROGRESS_NOTIFY_MS;
    private long wakeLockMaxMs = FALLBACK_WAKE_LOCK_MAX_MS;
    private String eventStarted = FALLBACK_EVENT_STARTED;
    private String eventDone = FALLBACK_EVENT_DONE;
    private String eventFailed = FALLBACK_EVENT_FAILED;
    private String eventRefused = FALLBACK_EVENT_REFUSED;

    private PowerManager.WakeLock wakeLock;
    private Thread worker;

    /** True while the service owns a download. Surfaces
     *  pair this with the persisted record: downloading
     *  with this false is the honest paused shape. */
    public static boolean isRunning() { return running; }

    /** The master switch from the named settings. When
     *  off, Updater keeps the download on its own thread,
     *  the pre-0.36.112 behavior. */
    public static boolean isEnabled() {
        try {
            JSONObject j = new JSONObject(Core.nativeUpdateDownloadServiceJson());
            return j.optBoolean("enabled", FALLBACK_ENABLED);
        } catch (Exception e) {
            return FALLBACK_ENABLED;
        }
    }

    /** Hand a download to the service. Called by
     *  Updater.check() only after its refusal gates
     *  (fingerprint present, byte count present) and its
     *  dedupe claim, with the fingerprint already
     *  stashed for the install gate. */
    public static void start(Context ctx, String apkUrl, String name,
                             int versionCode, long bytes, String sha256) {
        Intent intent = new Intent(ctx, UpdateDownloadService.class);
        intent.putExtra(EXTRA_URL, apkUrl);
        intent.putExtra(EXTRA_NAME, name);
        intent.putExtra(EXTRA_CODE, versionCode);
        intent.putExtra(EXTRA_BYTES, bytes);
        intent.putExtra(EXTRA_SHA256, sha256);
        ctx.startForegroundService(intent);
    }

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        Core.setup(this);
        readConfig();
        if (running) {
            Core.nativeDiag("update download service: a download is"
                + " already owned by this service, ignoring a second start");
            return START_STICKY;
        }
        if (intent == null) {
            // A system restart with no hand-off extras:
            // there is nothing to resume here. The part
            // file and the record stand; a fresh check()
            // resumes from them, as before.
            stopSelf();
            return START_NOT_STICKY;
        }
        final String apkUrl = intent.getStringExtra(EXTRA_URL);
        final String name = intent.getStringExtra(EXTRA_NAME);
        final int versionCode = intent.getIntExtra(EXTRA_CODE, 0);
        final long bytes = intent.getLongExtra(EXTRA_BYTES, 0);
        final String sha256 = intent.getStringExtra(EXTRA_SHA256);
        if (apkUrl == null || apkUrl.isEmpty() || name == null
                || versionCode <= 0 || bytes <= 0
                || sha256 == null || sha256.isEmpty()) {
            Core.nativeDiag("update download service: the hand-off was"
                + " incomplete, so no download was started");
            stopSelf();
            return START_NOT_STICKY;
        }
        running = true;
        Updater.setDownloadRunning(true);
        long have = UpdateState.deriveDone(this, versionCode, bytes,
            UpdateState.PHASE_DOWNLOADING);
        Updater.setLive(UpdateState.PHASE_DOWNLOADING, name, versionCode,
            have, bytes);
        startForeground(notificationId,
            buildNotification(name, have, bytes, false));
        PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK,
            "phoneagent:update-download");
        wakeLock.acquire(wakeLockMaxMs);
        pulse(eventStarted);
        Core.nativeDiag("update download service: download owned by"
            + " the foreground service for " + name);
        worker = new Thread(() -> downloadLoop(apkUrl, name, versionCode,
            bytes, sha256), "update-download");
        worker.start();
        return START_STICKY;
    }

    private void readConfig() {
        try {
            JSONObject j = new JSONObject(Core.nativeUpdateDownloadServiceJson());
            String ch = j.optString("channel_id", "");
            if (!ch.isEmpty()) channelId = ch;
            notificationId = (int) j.optLong("notification_id", notificationId);
            progressNotifyMs = j.optLong("progress_notify_ms", progressNotifyMs);
            wakeLockMaxMs = j.optLong("wake_lock_max_ms", wakeLockMaxMs);
            String es = j.optString("event_started", "");
            if (!es.isEmpty()) eventStarted = es;
            String ed = j.optString("event_done", "");
            if (!ed.isEmpty()) eventDone = ed;
            String ef = j.optString("event_failed", "");
            if (!ef.isEmpty()) eventFailed = ef;
            String er = j.optString("event_refused", "");
            if (!er.isEmpty()) eventRefused = er;
        } catch (Exception e) {
            Core.nativeDiag("update download service: settings read"
                + " failed, using the named defaults: " + e);
        }
    }

    private void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) {}
    }

    private Notification buildNotification(String name, long done,
                                           long total, boolean verifying) {
        NotificationManager nm =
            (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        if (Build.VERSION.SDK_INT >= 26
                && nm.getNotificationChannel(channelId) == null) {
            nm.createNotificationChannel(new NotificationChannel(
                channelId, "Update download",
                NotificationManager.IMPORTANCE_LOW));
        }
        String phase = verifying
            ? UpdateState.PHASE_VERIFYING : UpdateState.PHASE_DOWNLOADING;
        String text;
        try {
            text = Core.nativeUpdateDownloadNotification(phase, name,
                done, total);
        } catch (Throwable t) {
            text = "Downloading update: " + Updater.mbText(done)
                + " of " + Updater.mbText(total) + " MB";
        }
        Intent open = new Intent(this, HomeActivity.class);
        PendingIntent pending = PendingIntent.getActivity(this, 0, open,
            PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
            ? new Notification.Builder(this, channelId)
            : new Notification.Builder(this);
        b.setContentTitle("Alpha83")
            .setContentText(text)
            .setContentIntent(pending)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true);
        if (total > 0 && !verifying) {
            b.setProgress(100,
                (int) Math.max(0, Math.min(100, done * 100 / total)), false);
        } else {
            b.setProgress(0, 0, true);
        }
        return b.build();
    }

    private void notifyProgress(String name, long done, long total,
                                boolean verifying) {
        NotificationManager nm =
            (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        nm.notify(notificationId, buildNotification(name, done, total,
            verifying));
    }

    /**
     * The download and its verification, on the service's
     * worker thread. The engine call and the verification
     * are the existing ones, unchanged; only the lifetime
     * around them is new.
     */
    private void downloadLoop(String apkUrl, String name, int versionCode,
                              long bytes, String sha256) {
        try {
            final long[] lastNotify = {0};
            String err = Core.nativeDownloadUpdate(apkUrl, bytes, versionCode,
                (done, total) -> {
                    long t = total > 0 ? total : bytes;
                    Updater.liveDoneBytes = done;
                    Updater.liveTotalBytes = t;
                    long now = System.currentTimeMillis();
                    if (now - lastNotify[0] > progressNotifyMs) {
                        lastNotify[0] = now;
                        notifyProgress(name, done, t, false);
                    }
                });
            if (err == null) err = "download failed";
            if (!err.isEmpty()) {
                pulse(eventFailed);
                Updater.publishFailed(this, name, versionCode, bytes, err);
                return;
            }
            // Publish verifying before the check runs, the
            // same order the in-app path uses.
            UpdateState.writePhase(this, UpdateState.PHASE_VERIFYING, "");
            Updater.setLive(UpdateState.PHASE_VERIFYING, name, versionCode,
                bytes, bytes);
            notifyProgress(name, bytes, bytes, true);
            File apk = UpdateState.finalFile(this);
            String problem = Updater.verifyFile(this, apk, bytes, sha256);
            if (problem == null) {
                pulse(eventDone);
                Updater.publishReady(this, name, versionCode, bytes);
            } else {
                pulse(eventRefused);
                Updater.publishRefused(this, name, versionCode, bytes,
                    problem);
            }
        } catch (Exception e) {
            pulse(eventFailed);
            Updater.publishFailed(this, name, versionCode, bytes,
                String.valueOf(e.getMessage()));
        } finally {
            running = false;
            Updater.setDownloadRunning(false);
            if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
            stopForeground(true);
            stopSelf();
        }
    }
}

package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;

/**
 * Foreground service that downloads the model and keeps going with
 * the screen off. The catalog download (resume from the .part file,
 * retries, rename into place) lives in the Rust core; this service
 * only owns the foreground notification, the wake lock, and the
 * static state fields the activity reads to draw progress.
 *
 * Two request shapes arrive through the intent extras:
 *
 * - Known length (the catalog path, unchanged): url, fileName, and
 *   a byte count greater than 0. The Rust core downloads and its
 *   completeness check is the expected byte count.
 * - Unknown length (the "From link" import): url and fileName with
 *   the byte count set to BYTES_UNKNOWN. A pasted link carries no
 *   byte count, and the Rust model download treats an expected
 *   size of 0 as incomplete by construction (its final check is
 *   part length equals expected length), so this mode transfers
 *   here in Java, mirroring the same settings the core uses
 *   (attempts, retry sleep, timeouts, buffer, redirect hops, all
 *   named below from core/01-config). When the stream ends the
 *   file's measured length is the truth: the file is validated
 *   with UserModels.validateGguf and registered in UserModels at
 *   the measured count, so the catalog completeness rule (file
 *   length equals the entry's byte count) works unchanged. A file
 *   that fails validation is deleted and the state goes to failed
 *   with the plain-words reason in detail.
 *
 * Missing or unusable extras keep the old behavior: the fields
 * clear and the Rust core substitutes its catalog default.
 */
public class DownloadService extends Service {
    public static volatile String state = "idle"; // idle, downloading, done, failed
    public static volatile String detail = "";
    public static volatile long doneBytes = 0;
    public static volatile long totalBytes = 0;
    /** True while the running (or last) download is an unknown-length link import. */
    public static volatile boolean bytesUnknown = false;
    /** File name the running (or last) download writes, empty for the catalog default. */
    public static volatile String activeFileName = "";
    private static volatile boolean running = false;

    /**
     * The named "bytes unknown" sentinel for the bytes intent
     * extra: a link import passes this instead of a byte count.
     * Zero is not used for it, because zero with no usable extras
     * is the catalog-default fallback above.
     */
    public static final long BYTES_UNKNOWN = -1L;

    // Unknown-length transfer settings, mirroring the model
    // download values in core/01-config (download_max_attempts,
    // download_retry_sleep_ms, connect_timeout_ms,
    // read_timeout_ms, download_buffer_bytes, max_redirects,
    // progress_notify_ms), the same way UserModels mirrors the
    // fit fractions for files the catalog does not know.
    private static final int UNKNOWN_MAX_ATTEMPTS = 30;
    private static final long UNKNOWN_RETRY_SLEEP_MS = 5_000L;
    private static final int UNKNOWN_CONNECT_TIMEOUT_MS = 30_000;
    private static final int UNKNOWN_READ_TIMEOUT_MS = 60_000;
    private static final int UNKNOWN_BUFFER_BYTES = 1 << 16;
    private static final int UNKNOWN_MAX_REDIRECTS = 6;
    private static final long PROGRESS_NOTIFY_MS = 1_000L;
    private static final long WAKE_LOCK_MAX_MS = 60 * 60 * 1000L /* 1 hour max */;

    // What to download. The chooser overrides these through intent
    // extras; empty values mean the Rust core substitutes its
    // catalog default and reports the real total through progress.
    private static String dlUrl = "";
    private static String dlFileName = "";
    private static long dlExpected = 0;
    private static boolean dlUnknown = false;
    // The companion (vision and audio) half of a paired model:
    // when these extras name a file, the known-length path
    // downloads the main file first and the companion second,
    // in this one service run, and the run counts as done only
    // when both files are in place.
    private static String dlCompanionUrl = "";
    private static String dlCompanionFileName = "";
    private static long dlCompanionBytes = 0;
    /** Which file of a pair is moving: "Model file" or
     *  "Vision and audio file", empty for a single file. The
     *  progress surfaces show it so a pair download names the
     *  file that is actually moving. */
    public static volatile String activePartLabel = "";

    private PowerManager.WakeLock wakeLock;
    private Thread worker;

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        Core.setup(this);
        if (intent != null) {
            String u = intent.getStringExtra("url");
            String f = intent.getStringExtra("fileName");
            long b = intent.getLongExtra("bytes", 0);
            if (u != null && f != null && b > 0) {
                dlUrl = u; dlFileName = f; dlExpected = b; totalBytes = b;
                dlUnknown = false;
            } else if (u != null && f != null && b == BYTES_UNKNOWN) {
                dlUrl = u; dlFileName = f; dlExpected = BYTES_UNKNOWN;
                totalBytes = 0;
                dlUnknown = true;
            } else {
                dlUrl = ""; dlFileName = ""; dlExpected = 0;
                dlUnknown = false;
            }
            bytesUnknown = dlUnknown;
            activeFileName = dlFileName;
            String cu = intent.getStringExtra("companionUrl");
            String cf = intent.getStringExtra("companionFileName");
            long cb = intent.getLongExtra("companionBytes", 0);
            if (!dlUnknown && cu != null && cf != null && cb > 0) {
                dlCompanionUrl = cu; dlCompanionFileName = cf;
                dlCompanionBytes = cb;
            } else {
                dlCompanionUrl = ""; dlCompanionFileName = "";
                dlCompanionBytes = 0;
            }
        }
        if (running) return START_STICKY;
        running = true;
        startForeground(1, buildNotification("Starting download"));
        PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "phoneagent:download");
        wakeLock.acquire(WAKE_LOCK_MAX_MS);
        worker = new Thread(this::downloadLoop);
        worker.start();
        return START_STICKY;
    }

    private Notification buildNotification(String text) {
        String channelId = "download";
        NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        if (Build.VERSION.SDK_INT >= 26 && nm.getNotificationChannel(channelId) == null) {
            nm.createNotificationChannel(new NotificationChannel(
                channelId, "Model download", NotificationManager.IMPORTANCE_LOW));
        }
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
            ? new Notification.Builder(this, channelId)
            : new Notification.Builder(this);
        b.setContentTitle("Alpha83")
            .setContentText(text)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true);
        // The percent on the notification's own bar too
        // (0.36.146), from the same true byte counts the
        // in-app bar reads. An unknown total stays an
        // indeterminate bar: no invented number.
        int pct = ProgressPercent.percent(doneBytes, totalBytes);
        if (pct >= 0) {
            b.setProgress(100, pct, false);
        } else if (running) {
            b.setProgress(0, 0, true);
        }
        return b.build();
    }

    private void notifyProgress() {
        long mb = doneBytes / 1_000_000;
        NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        if (dlUnknown && totalBytes <= 0) {
            nm.notify(1, buildNotification(
                "Downloading model: " + mb + " MB so far, total size not known"));
            return;
        }
        long totalMb = totalBytes / 1_000_000;
        String what = activePartLabel.isEmpty()
            ? "Downloading model: " : "Downloading " + activePartLabel + ": ";
        nm.notify(1, buildNotification(what + mb + " of " + totalMb + " MB"));
    }

    private void downloadLoop() {
        try {
            if (dlUnknown) downloadUnknown();
            else downloadKnown();
        } finally {
            running = false;
            if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
            stopForeground(true);
            stopSelf();
        }
    }

    /**
     * The catalog path: the Rust core owns each file's transfer.
     * A paired entry downloads sequentially in this one run: the
     * main file first, then the companion, with the part label
     * naming which file is moving. A companion already complete
     * on the phone is not downloaded again. The run is done only
     * when both files are in place at their exact byte counts;
     * a companion failure fails the run with its reason, and the
     * main file stays for the resume.
     */
    private void downloadKnown() {
        boolean pair = !dlCompanionFileName.isEmpty();
        activePartLabel = pair ? "Model file" : "";
        String err = downloadOne(dlUrl, dlFileName, dlExpected);
        if (err.isEmpty() && pair) {
            File comp = new File(getFilesDir(), dlCompanionFileName);
            if (comp.exists() && comp.length() == dlCompanionBytes) {
                Core.nativeDiag("download pair: companion already"
                    + " complete, skipping: " + dlCompanionFileName);
            } else {
                activePartLabel = "Vision and audio file";
                activeFileName = dlCompanionFileName;
                err = downloadOne(dlCompanionUrl, dlCompanionFileName,
                    dlCompanionBytes);
                if (!err.isEmpty()) {
                    err = "the vision and audio file did not finish: "
                        + err;
                }
            }
        }
        activePartLabel = "";
        state = err.isEmpty() ? "done" : "failed";
        detail = err;
    }

    /** One known-length file through the Rust core download. */
    private String downloadOne(String url, String fileName, long expected) {
        state = "downloading";
        detail = activePartLabel;
        doneBytes = 0;
        totalBytes = expected;
        final long[] lastNotify = {0};
        String err = Core.nativeDownload(url, fileName, expected,
            (done, total) -> {
                doneBytes = done;
                if (total > 0) totalBytes = total;
                long now = System.currentTimeMillis();
                if (now - lastNotify[0] > PROGRESS_NOTIFY_MS) {
                    lastNotify[0] = now;
                    notifyProgress();
                }
            });
        if (err == null) err = "download failed";
        return err;
    }

    /**
     * The unknown-length path: transfer the link into place, then
     * let the measured file be the truth. Success registers the
     * model in UserModels at the measured byte count; a validation
     * failure deletes the file, and a transfer failure keeps the
     * .part file so a retry of the same link resumes it. Every
     * outcome lands in the same state and detail fields the
     * catalog path uses, with a diag line to match.
     */
    private void downloadUnknown() {
        state = "downloading";
        detail = "";
        Core.nativeDiag("download from link: file=" + dlFileName + ", bytes unknown");
        String err = transferUnknown();
        if (!err.isEmpty()) {
            state = "failed";
            detail = err;
            Core.nativeDiag("download from link FAILED: " + err);
            return;
        }
        File dest = new File(getFilesDir(), dlFileName);
        long measured = dest.exists() ? dest.length() : 0;
        if (measured <= 0) {
            state = "failed";
            detail = "the download finished but no model file arrived";
            Core.nativeDiag("download from link FAILED: " + detail);
            return;
        }
        doneBytes = measured;
        totalBytes = measured;
        String problem = UserModels.validateGguf(dest);
        if (!problem.isEmpty()) {
            dest.delete();
            state = "failed";
            detail = "the downloaded file failed the GGUF check: " + problem;
            Core.nativeDiag("download from link FAILED validation: " + problem);
            return;
        }
        UserModels.register(this, dlFileName, measured);
        state = "done";
        detail = "";
        Core.nativeDiag("download from link done: " + dlFileName + " bytes=" + measured);
    }

    /**
     * Move the linked bytes into the .part file and rename it
     * into place, retrying dropped connections like the core
     * download does. Returns an empty string on success, else a
     * plain-words reason the transfer did not finish.
     */
    private String transferUnknown() {
        File part = new File(getFilesDir(), dlFileName + ".part");
        File dest = new File(getFilesDir(), dlFileName);
        String lastError = "the download did not finish";
        for (int attempt = 1; attempt <= UNKNOWN_MAX_ATTEMPTS; attempt++) {
            long have = part.exists() ? part.length() : 0;
            doneBytes = have;
            try {
                if (downloadUnknownOnce(part, have)) {
                    if (!part.renameTo(dest)) {
                        return "the downloaded file could not be moved into place";
                    }
                    return "";
                }
                lastError = "the download stopped before the file finished";
            } catch (Exception e) {
                lastError = plainTransferError(e);
                Core.nativeDiag("dropped: " + e + ", resuming");
            }
            if (attempt < UNKNOWN_MAX_ATTEMPTS) {
                try {
                    Thread.sleep(UNKNOWN_RETRY_SLEEP_MS);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    return "the download was interrupted";
                }
            }
        }
        return lastError;
    }

    /** One connection for the unknown-length transfer. */
    private boolean downloadUnknownOnce(File part, long have) throws Exception {
        String current = dlUrl;
        HttpURLConnection conn = null;
        int code = 0;
        for (int hop = 0; hop < UNKNOWN_MAX_REDIRECTS; hop++) {
            URL u = new URL(current);
            conn = (HttpURLConnection) u.openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(UNKNOWN_CONNECT_TIMEOUT_MS);
            conn.setReadTimeout(UNKNOWN_READ_TIMEOUT_MS);
            if (have > 0) conn.setRequestProperty("Range", "bytes=" + have + "-");
            code = conn.getResponseCode();
            if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                String loc = conn.getHeaderField("Location");
                conn.disconnect();
                conn = null;
                if (loc == null || loc.isEmpty()) break;
                current = new URL(u, loc).toString();
                continue;
            }
            break;
        }
        if (conn == null) throw new Exception("HTTP " + code);
        try {
            final boolean append;
            long done;
            if (code == 206) {
                append = have > 0;
                done = have;
            } else if (code == 200) {
                // The server ignored the Range header: restart at zero.
                append = false;
                done = 0;
            } else {
                throw new Exception("HTTP " + code);
            }
            long len = conn.getContentLengthLong();
            totalBytes = len >= 0 ? done + len : 0;
            long lastNotify = 0;
            try (InputStream in = conn.getInputStream();
                 FileOutputStream out = new FileOutputStream(part, append)) {
                byte[] buf = new byte[UNKNOWN_BUFFER_BYTES];
                int n;
                while ((n = in.read(buf)) >= 0) {
                    out.write(buf, 0, n);
                    done += n;
                    doneBytes = done;
                    long now = System.currentTimeMillis();
                    if (now - lastNotify > PROGRESS_NOTIFY_MS) {
                        lastNotify = now;
                        notifyProgress();
                    }
                }
            }
            // Unknown length: a clean stream end is completion.
            return true;
        } finally {
            conn.disconnect();
        }
    }

    /** Plain words for a transfer failure, HTTP codes included. */
    private static String plainTransferError(Exception e) {
        String msg = e.getMessage();
        if (msg != null && msg.startsWith("HTTP ")) {
            return "the server answered " + msg + ", so the file could not be downloaded";
        }
        if (msg == null || msg.isEmpty()) msg = e.toString();
        return "the connection dropped (" + msg + ")";
    }
}

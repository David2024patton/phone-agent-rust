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
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.net.HttpURLConnection;
import java.net.URL;

/**
 * Foreground service that downloads the model and keeps going with
 * the screen off. Resumes from the .part file with HTTP Range
 * requests, torrent style: whatever bytes are already on the phone
 * are never downloaded twice. Retries dropped connections on its
 * own. The activity reads the static state fields to draw progress.
 */
public class DownloadService extends Service {
    public static volatile String state = "idle"; // idle, downloading, done, failed
    public static volatile String detail = "";
    public static volatile long doneBytes = 0;
    public static volatile long totalBytes = ModelRef.EXPECTED_BYTES;
    private static volatile boolean running = false;

    // What to download. Defaults are the Powerful model; the chooser
    // overrides them through intent extras.
    private static String dlUrl = ModelRef.URL;
    private static String dlFileName = ModelRef.FILE_NAME;
    private static long dlExpected = ModelRef.EXPECTED_BYTES;

    private PowerManager.WakeLock wakeLock;
    private Thread worker;

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null) {
            String u = intent.getStringExtra("url");
            String f = intent.getStringExtra("fileName");
            long b = intent.getLongExtra("bytes", 0);
            if (u != null && f != null && b > 0) {
                dlUrl = u; dlFileName = f; dlExpected = b; totalBytes = b;
            }
        }
        if (running) return START_STICKY;
        running = true;
        startForeground(1, buildNotification("Starting download"));
        PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "phoneagent:download");
        wakeLock.acquire(60 * 60 * 1000L /* 1 hour max */);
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
        return b.setContentTitle("Phone Agent")
            .setContentText(text)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true)
            .build();
    }

    private void notifyProgress() {
        long mb = doneBytes / 1_000_000;
        long totalMb = totalBytes / 1_000_000;
        NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        nm.notify(1, buildNotification("Downloading model: " + mb + " of " + totalMb + " MB"));
    }

    private File partFile() { return new File(getFilesDir(), dlFileName + ".part"); }
    private File modelFile() { return new File(getFilesDir(), dlFileName); }

    private void downloadLoop() {
        File part = partFile();
        try {
            for (int attempt = 1; attempt <= 30; attempt++) {
                long have = part.exists() ? part.length() : 0;
                if (have >= dlExpected) break;
                state = "downloading";
                detail = attempt == 1 ? "" : "retry " + attempt;
                try {
                    if (downloadOnce(part, have)) break; // finished
                } catch (Exception e) {
                    detail = "dropped: " + e.getMessage() + ", resuming";
                    Thread.sleep(5000);
                }
            }
            if (part.exists() && part.length() == dlExpected) {
                if (!part.renameTo(modelFile())) throw new Exception("rename failed");
                state = "done";
                detail = "";
            } else {
                state = "failed";
                detail = "incomplete after retries, tap download to resume";
            }
        } catch (Exception e) {
            state = "failed";
            detail = String.valueOf(e.getMessage());
        } finally {
            running = false;
            if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
            stopForeground(true);
            stopSelf();
        }
    }

    /** One connection. Returns true when the file is complete. */
    private boolean downloadOnce(File part, long have) throws Exception {
        String url = dlUrl;
        HttpURLConnection conn = null;
        for (int hop = 0; hop < 6; hop++) {
            conn = (HttpURLConnection) new URL(url).openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(30000);
            conn.setReadTimeout(60000);
            if (have > 0) conn.setRequestProperty("Range", "bytes=" + have + "-");
            int code = conn.getResponseCode();
            if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                url = conn.getHeaderField("Location");
                conn.disconnect();
                continue;
            }
            break;
        }
        int code = conn.getResponseCode();
        boolean append;
        if (code == 206) {
            append = have > 0;
        } else if (code == 200) {
            append = false; // server ignored Range, start over
            have = 0;
        } else {
            throw new Exception("HTTP " + code);
        }
        long len = conn.getContentLengthLong();
        if (len > 0) totalBytes = have + len;
        doneBytes = have;
        long lastNotify = 0;
        try (InputStream in = conn.getInputStream();
             RandomAccessFile raf = new RandomAccessFile(part, "rw")) {
            raf.seek(append ? have : 0);
            if (!append) raf.setLength(0);
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) {
                raf.write(buf, 0, n);
                doneBytes += n;
                long now = System.currentTimeMillis();
                if (now - lastNotify > 1000) {
                    lastNotify = now;
                    notifyProgress();
                }
            }
        }
        return doneBytes >= dlExpected;
    }
}

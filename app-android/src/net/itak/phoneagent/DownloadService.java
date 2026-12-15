package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

/**
 * Foreground service that downloads the model and keeps going with
 * the screen off. The actual download (resume from the .part file,
 * retries, rename into place) lives in the Rust core; this service
 * only owns the foreground notification, the wake lock, and the
 * static state fields the activity reads to draw progress.
 */
public class DownloadService extends Service {
    public static volatile String state = "idle"; // idle, downloading, done, failed
    public static volatile String detail = "";
    public static volatile long doneBytes = 0;
    public static volatile long totalBytes = 0;
    private static volatile boolean running = false;

    // What to download. The chooser overrides these through intent
    // extras; empty values mean the Rust core substitutes its
    // catalog default and reports the real total through progress.
    private static String dlUrl = "";
    private static String dlFileName = "";
    private static long dlExpected = 0;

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
            } else {
                dlUrl = ""; dlFileName = ""; dlExpected = 0;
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

    private void downloadLoop() {
        try {
            state = "downloading";
            detail = "";
            final long[] lastNotify = {0};
            String err = Core.nativeDownload(dlUrl, dlFileName, dlExpected,
                (done, total) -> {
                    doneBytes = done;
                    if (total > 0) totalBytes = total;
                    long now = System.currentTimeMillis();
                    if (now - lastNotify[0] > 1000) {
                        lastNotify[0] = now;
                        notifyProgress();
                    }
                });
            if (err == null) err = "download failed";
            state = err.isEmpty() ? "done" : "failed";
            detail = err;
        } finally {
            running = false;
            if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
            stopForeground(true);
            stopSelf();
        }
    }
}

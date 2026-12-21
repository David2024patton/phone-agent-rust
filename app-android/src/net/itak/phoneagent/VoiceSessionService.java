package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

/**
 * The voice foreground service (Phase 13 part one), in the
 * DownloadService shape: an ongoing notification on its own
 * channel and a partial wake lock with a bounded acquire, so
 * a dictation or a spoken reply survives the screen going
 * off mid-exchange. It owns no capture or playback logic:
 * VoiceController and TtsSpeaker start it for the length of
 * one exchange and stop it when the exchange settles.
 *
 * The manifest declares the microphone foreground service
 * type, and on API 30 and up the type is passed to
 * startForeground explicitly, as the platform requires for
 * a microphone service started while the app is in front.
 */
public class VoiceSessionService extends Service {

    private static final String CHANNEL_ID = "voice";
    private static final int NOTIFICATION_ID = 3;

    /** The wake lock never outlives one long exchange. */
    private static final long WAKE_LOCK_MAX_MS = 10 * 60 * 1000L;

    private static volatile boolean running = false;

    private PowerManager.WakeLock wakeLock;

    /** Starts the service for one voice exchange. */
    public static void start(Context ctx) {
        Intent i = new Intent(ctx, VoiceSessionService.class);
        if (Build.VERSION.SDK_INT >= 26) {
            ctx.startForegroundService(i);
        } else {
            ctx.startService(i);
        }
    }

    /** Stops the service; the exchange that started it has settled. */
    public static void stop(Context ctx) {
        ctx.stopService(new Intent(ctx, VoiceSessionService.class));
    }

    public static boolean isRunning() {
        return running;
    }

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    public void onCreate() {
        super.onCreate();
        Core.setup(this);
        Notification notification = buildNotification();
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                startForeground(NOTIFICATION_ID, notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
            } else {
                startForeground(NOTIFICATION_ID, notification);
            }
        } catch (Throwable t) {
            Core.nativeDiag("voice service: foreground start failed: "
                + t.getClass().getSimpleName());
            stopSelf();
            return;
        }
        PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
        if (pm != null) {
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK,
                "phoneagent:voice");
            wakeLock.acquire(WAKE_LOCK_MAX_MS);
        }
        running = true;
        Core.nativeDiag("voice service: running for one exchange");
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
        wakeLock = null;
        stopForeground(true);
        Core.nativeDiag("voice service: stopped");
        super.onDestroy();
    }

    private Notification buildNotification() {
        NotificationManager nm = (NotificationManager)
            getSystemService(NOTIFICATION_SERVICE);
        if (Build.VERSION.SDK_INT >= 26 && nm != null
                && nm.getNotificationChannel(CHANNEL_ID) == null) {
            nm.createNotificationChannel(new NotificationChannel(
                CHANNEL_ID, "Voice", NotificationManager.IMPORTANCE_LOW));
        }
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
            ? new Notification.Builder(this, CHANNEL_ID)
            : new Notification.Builder(this);
        return b.setContentTitle("AlphaAide")
            .setContentText("AlphaAide is listening or speaking. "
                + "It stops when this exchange ends.")
            .setSmallIcon(android.R.drawable.ic_btn_speak_now)
            .setOngoing(true)
            .build();
    }
}

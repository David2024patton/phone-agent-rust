package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

import org.json.JSONObject;

/**
 * The hands' emergency stop hub (Phase 8 part two). While
 * the hands are armed, a persistent notification says so and
 * carries a Stop action; the accessibility service's volume
 * key hold reaches the same stop. A stop always does three
 * things: it tells the Rust core (Core.nativeHandsStop), it
 * disarms and clears the notification, and it broadcasts
 * ACTION_HANDS_STOP inside the app so the current run can
 * halt. The stop's source word is one of our own fixed
 * words ("volume key", "notification", "capsule"), which is
 * all the diagnostic line ever carries.
 */
public final class HandsControl {

    /** Broadcast sent inside the app when a stop fires, so
     *  MainActivity can stop the current run. */
    public static final String ACTION_HANDS_STOP =
        "net.itak.phoneagent.HANDS_STOP";

    private static final String CHANNEL_ID = "hands";
    private static final int NOTIFICATION_ID = 7001;

    private static volatile boolean armed = false;

    private HandsControl() {}

    public static boolean isArmed() {
        return armed;
    }

    /** Whether the emergency stop is switched on, read from
     *  the core's actions config. Default true when the
     *  config cannot be read: a stop that cannot be checked
     *  stays on. */
    public static boolean isStopEnabled(Context ctx) {
        try {
            String json = Core.nativeActionsConfigJson();
            if (json != null && !json.isEmpty()) {
                return new JSONObject(json)
                    .optBoolean("emergency_stop_enabled", true);
            }
        } catch (Throwable ignored) {}
        return true;
    }

    /** Arms the hands and posts the persistent notification
     *  that says so, with its Stop action. */
    public static void arm(Context ctx) {
        armed = true;
        try {
            postNotification(ctx.getApplicationContext());
        } catch (Throwable ignored) {}
    }

    /** Disarms the hands and clears the notification. */
    public static void disarm(Context ctx) {
        armed = false;
        try {
            NotificationManager nm = (NotificationManager)
                ctx.getApplicationContext()
                    .getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) nm.cancel(NOTIFICATION_ID);
        } catch (Throwable ignored) {}
    }

    /** The emergency stop itself, from any source. Never
     *  throws: each step is attempted even if another fails. */
    public static void stopNow(Context ctx, String source) {
        try {
            Core.nativeHandsStop();
        } catch (Throwable ignored) {}
        Context app = ctx == null ? null : ctx.getApplicationContext();
        if (app != null) {
            disarm(app);
        } else {
            armed = false;
        }
        try {
            Core.nativeDiag("hands: emergency stop from " + source);
        } catch (Throwable ignored) {}
        if (app != null) {
            try {
                Intent stop = new Intent(ACTION_HANDS_STOP);
                stop.setPackage(app.getPackageName());
                app.sendBroadcast(stop);
            } catch (Throwable ignored) {}
        }
    }

    /** The no context stop entry the stop receiver's first
     *  shape called: the current activity stands in as the
     *  context when there is one, and the stop still lands
     *  (core halt, disarm) when there is not. */
    public static void requestStop() {
        Context ctx = null;
        try {
            ctx = CurrentActivity.get();
        } catch (Throwable ignored) {}
        stopNow(ctx, "notification");
    }

    private static void postNotification(Context ctx) {
        NotificationManager nm = (NotificationManager)
            ctx.getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm == null) return;
        if (Build.VERSION.SDK_INT >= 26) {
            NotificationChannel channel =
                nm.getNotificationChannel(CHANNEL_ID);
            if (channel == null) {
                channel = new NotificationChannel(CHANNEL_ID,
                    "Hands", NotificationManager.IMPORTANCE_LOW);
                nm.createNotificationChannel(channel);
            }
        }
        Intent stopIntent = new Intent(ctx, HandsStopReceiver.class);
        PendingIntent stopPending = PendingIntent.getBroadcast(ctx,
            0, stopIntent, PendingIntent.FLAG_IMMUTABLE
                | PendingIntent.FLAG_UPDATE_CURRENT);
        Intent openIntent = new Intent(ctx, MainActivity.class);
        openIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK
            | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent openPending = PendingIntent.getActivity(ctx,
            0, openIntent, PendingIntent.FLAG_IMMUTABLE
                | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder builder = Build.VERSION.SDK_INT >= 26
            ? new Notification.Builder(ctx, CHANNEL_ID)
            : new Notification.Builder(ctx);
        builder.setSmallIcon(android.R.drawable.ic_media_pause)
            .setContentTitle("AlphaAide is using its hands")
            .setContentText("Working on the phone. Tap Stop to "
                + "halt the hands at once.")
            .setOngoing(true)
            .setContentIntent(openPending)
            .addAction(android.R.drawable.ic_media_pause, "Stop",
                stopPending);
        nm.notify(NOTIFICATION_ID, builder.build());
    }
}

package net.itak.phoneagent;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/**
 * The pending-approval notification's Android half
 * (0.36.143, environment series part C): post and
 * cancel the one notification that carries a waiting
 * approval ask to the user.
 *
 * One notification id for every ask: a second ask
 * replaces the first one's notification, because only
 * one ask per run can wait at a time and the tap
 * lands on the run's conversation, where the waiting
 * card stands. The tap intent names the run's thread
 * and carries the waiting-ask flag, so MainActivity
 * re-presents the held ask on return instead of
 * relying on the park-time callback having shown it.
 *
 * The decision to post lives in ApprovalNoticePolicy;
 * this class only renders the outcome. Nothing here
 * carries ask content beyond the card's own title:
 * the notification text is the prompt's title, the
 * same words the card itself leads with.
 */
public final class ApprovalNotifier {
    private ApprovalNotifier() {}

    public static final String CHANNEL_ID = "approvals";
    public static final String CHANNEL_NAME = "Approvals";
    public static final int NOTIFICATION_ID = 8301;

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    /** Post (or replace) the waiting-ask notification
     *  for one run's thread. */
    public static void post(Context ctx, String threadId,
            String text) {
        try {
            Context app = ctx.getApplicationContext();
            NotificationManager nm = (NotificationManager)
                app.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) return;
            if (Build.VERSION.SDK_INT >= 26) {
                NotificationChannel channel =
                    nm.getNotificationChannel(CHANNEL_ID);
                if (channel == null) {
                    channel = new NotificationChannel(CHANNEL_ID,
                        CHANNEL_NAME,
                        NotificationManager.IMPORTANCE_HIGH);
                    channel.setDescription(
                        "A run is waiting on your answer to "
                            + "an approval ask.");
                    nm.createNotificationChannel(channel);
                }
            }
            Intent open = new Intent(app, MainActivity.class);
            if (threadId != null && !threadId.isEmpty()) {
                open.putExtra(MainActivity.EXTRA_THREAD_ID,
                    threadId);
            }
            open.putExtra(MainActivity.EXTRA_WAITING_ASK, true);
            open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            PendingIntent pending = PendingIntent.getActivity(
                app, NOTIFICATION_ID, open,
                PendingIntent.FLAG_IMMUTABLE
                    | PendingIntent.FLAG_UPDATE_CURRENT);
            Notification.Builder builder =
                Build.VERSION.SDK_INT >= 26
                    ? new Notification.Builder(app, CHANNEL_ID)
                    : new Notification.Builder(app);
            builder.setSmallIcon(
                    android.R.drawable.ic_dialog_alert)
                .setContentTitle(ApprovalNoticePolicy.TITLE)
                .setContentText(text)
                .setContentIntent(pending)
                .setAutoCancel(true);
            nm.notify(NOTIFICATION_ID, builder.build());
        } catch (Throwable t) {
            diag("approval notification: post failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** Cancel the waiting-ask notification: the ask
     *  was answered, or the run settled. */
    public static void cancel(Context ctx) {
        try {
            NotificationManager nm = (NotificationManager)
                ctx.getApplicationContext().getSystemService(
                    Context.NOTIFICATION_SERVICE);
            if (nm != null) nm.cancel(NOTIFICATION_ID);
        } catch (Throwable t) {
            diag("approval notification: cancel failed: "
                + t.getClass().getSimpleName());
        }
    }
}

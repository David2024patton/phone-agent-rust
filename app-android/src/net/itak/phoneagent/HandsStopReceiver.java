package net.itak.phoneagent;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * The hands emergency stop receiver (Phase 8 part two): the
 * Stop action on the persistent hands notification (posted
 * by HandsControl while the hands are armed) fires this
 * receiver, and the receiver hands the stop straight to
 * HandsControl.stopNow with the source word "notification",
 * one of the fixed source words the stop hub names. Declared
 * in the manifest as an internal receiver, exported false.
 */
public class HandsStopReceiver extends BroadcastReceiver {

    @Override
    public void onReceive(Context context, Intent intent) {
        try {
            HandsControl.stopNow(context, "notification");
        } catch (Throwable t) {
            try {
                Core.nativeDiag("hands: the notification stop "
                    + "could not be handed off ("
                    + t.getClass().getSimpleName() + ")");
            } catch (Throwable ignored) {}
        }
    }
}

package net.itak.phoneagent;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * The boot road for the privilege bridge (0.36.127,
 * David's rule: the user taps nothing of ours).
 *
 * The privileged server stops at every reboot; the
 * pairing persists. On BOOT_COMPLETED this receiver
 * hands the context to Alpha83PrivilegeAutoStart's
 * boot entry, which attempts the same silent raise
 * the app launch runs, from the saved pairing, as
 * long as wireless debugging is still enabled. No UI,
 * no notification, no tap: if the raise lands, the
 * bridge is simply on; if it cannot land, the state
 * is recorded and the next app start or hands action
 * retries with backoff.
 *
 * BOOT_COMPLETED is a protected broadcast: only the
 * system can send it, which is why the receiver is
 * exported in the manifest.
 */
public class PrivilegeBootReceiver extends BroadcastReceiver {

    @Override
    public void onReceive(Context context, Intent intent) {
        if (context == null || intent == null) return;
        String action = intent.getAction();
        if (!Intent.ACTION_BOOT_COMPLETED.equals(action)
                && !"android.intent.action.QUICKBOOT_POWERON".equals(action)) {
            return;
        }
        Alpha83PrivilegeAutoStart.onBoot(context);
    }
}

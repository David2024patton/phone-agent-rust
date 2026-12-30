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
 * the app launch runs, from the saved pairing. With
 * the secure-settings permission held (the
 * self-grant after the first successful start), the
 * raise turns wireless debugging back on itself
 * first; without it, the raise runs whenever
 * wireless debugging is already on and otherwise
 * stops with the state reported. No UI, no
 * notification, no tap.
 *
 * LOCKED_BOOT_COMPLETED arrives earlier, before the
 * phone is first unlocked. The pairing lives in
 * credential-encrypted storage, which Android does
 * not open until that first unlock, so the raise
 * itself cannot run there; the locked-boot arrival
 * only arms the recovery watchers (the slow recheck
 * and the network watch), and the raise runs at
 * BOOT_COMPLETED. That limit is Android's, stated
 * plainly rather than papered over.
 *
 * The recheck action is the slow timer's tick
 * (Alpha83PrivilegeAutoStart.armSlowRecheck): one
 * gated raise request, nothing more.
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
        if (Intent.ACTION_LOCKED_BOOT_COMPLETED.equals(action)) {
            Alpha83PrivilegeAutoStart.armSlowRecheck(context);
            Alpha83PrivilegeAutoStart.watchNetwork(context);
            return;
        }
        if (Alpha83PrivilegeAutoStart.ACTION_RECHECK
                .equals(action)) {
            Alpha83PrivilegeAutoStart.requestAutoRaise(context);
            return;
        }
        if (!Intent.ACTION_BOOT_COMPLETED.equals(action)
                && !"android.intent.action.QUICKBOOT_POWERON"
                    .equals(action)) {
            return;
        }
        Alpha83PrivilegeAutoStart.armSlowRecheck(context);
        Alpha83PrivilegeAutoStart.watchNetwork(context);
        Alpha83PrivilegeAutoStart.onBoot(context);
    }
}

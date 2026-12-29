package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;

import org.json.JSONObject;

/**
 * The failure notice for the launch auto-start
 * (David's refinement, 2026-12-26: "For the manual
 * start... if that makes the user hit a button...
 * It needs to notify the user it didn't start and
 * give them a button. I would rather it all be
 * auto though.").
 *
 * The rule this class lives by:
 * - When the auto-start works, there is no prompt,
 *   no button, no interruption at all. Nothing in
 *   this class runs.
 * - When the launch verification check fails, the
 *   failure is not silent and not buried in a small
 *   inline line: a plain popup box says the hands
 *   server did not start, with the reason from the
 *   check, and presents one button that runs the
 *   manual start. The button is the recovery path
 *   only; it appears only after a failed check,
 *   never as a normal step in the launch path.
 * - The popup shows once per failed launch. It is
 *   offered again only when a new launch fails
 *   again, or when the manual start it launched
 *   also fails (with the new reason).
 *
 * The pending failure is set by
 * Alpha83PrivilegeAutoStart when its check lands
 * down. The popup is shown from whichever surface
 * is in front: the auto-start tries the current
 * activity at once, and App's resume hook offers it
 * to the next activity that comes forward, so the
 * notice is never lost because the check finished
 * while no screen was up.
 *
 * Since 0.36.127 the offer itself is gated by
 * PrivilegeNoticePolicy: this notice is a failure
 * notice only. A never-set-up bridge (NEVER_STARTED)
 * never reaches it: no popup at launch, no
 * tap-to-begin gate, and the raise is attempted
 * automatically whenever the bridge is needed.
 */
public final class PrivilegeLaunchNotice {

    private static volatile String pendingLine;
    private static volatile boolean pendingNeedsPairing;
    private static volatile boolean showing;

    private PrivilegeLaunchNotice() {}

    /** Record a failed launch check for the popup.
     *  Called by the auto-start when its
     *  verification lands down, and tried on the
     *  current activity at once. */
    public static void offerFailure(String userLine,
                                    boolean needsPairing) {
        pendingLine = userLine;
        pendingNeedsPairing = needsPairing;
        Activity act = CurrentActivity.get();
        if (act != null) maybeShow(act);
    }

    /** Show the popup on the given activity when a
     *  failure is pending. Called from App's
     *  activity resume hook and from offerFailure. */
    public static void maybeShow(final Activity act) {
        final String line = pendingLine;
        if (line == null || showing || act == null) return;
        if (act.isFinishing()) return;
        // The opening activity is a forwarder: it
        // hands off to the home screen within a
        // moment, and a popup shown on it dies with
        // the hand-off (seen on the emulator proof:
        // the notice was consumed by the splash and
        // never reached the home screen). Leave the
        // failure pending; the resume hook offers it
        // to the first real screen that comes
        // forward.
        if (act instanceof OpeningActivity) return;
        final boolean needsPairing = pendingNeedsPairing;
        act.runOnUiThread(() -> {
            if (pendingLine == null || showing) return;
            if (act.isFinishing()
                    || act instanceof OpeningActivity) {
                // Do not consume the pending failure
                // on a screen that is going away.
                return;
            }
            showing = true;
            pendingLine = null;
            String buttonText = needsPairing
                ? "Open the Privilege bridge screen"
                : "Start the server";
            new AlertDialog.Builder(act)
                .setTitle("The hands server did not start")
                .setMessage(line)
                .setPositiveButton(buttonText, (dialog, which) -> {
                    showing = false;
                    if (needsPairing) {
                        act.startActivity(new Intent(act,
                            PrivilegeActivity.class));
                    } else {
                        runManualStart(act);
                    }
                })
                .setNegativeButton("Not now", (dialog, which) -> {
                    showing = false;
                })
                .setOnDismissListener(dialog -> showing = false)
                .show();
        });
    }

    /** The button's job: run the manual start (the
     *  recovery path) and report the outcome the
     *  same honest way: a popup when it lands, with
     *  the new state or the new reason. */
    private static void runManualStart(final Activity act) {
        new Thread(() -> {
            int port = PrivilegeDiscovery.discoverPort(act,
                PrivilegeDiscovery.TYPE_CONNECT, 4000);
            if (port <= 0) {
                try {
                    String text = Core.nativePrivilegeConfigJson();
                    if (text != null) {
                        port = new JSONObject(text)
                            .optInt("adb_default_port", 5555);
                    }
                } catch (Throwable ignored) {}
            }
            if (port <= 0) port = 5555;
            PrivilegeFlow.startWireless(act, port);
            JSONObject check =
                Alpha83PrivilegeAutoStart.checkJson(act);
            final boolean up = check.optBoolean("up", false);
            final String line = check.optString("user_line", "");
            act.runOnUiThread(() -> {
                if (up) {
                    new AlertDialog.Builder(act)
                        .setTitle("The hands server is on")
                        .setMessage(line)
                        .setPositiveButton("OK", null)
                        .show();
                } else {
                    // The recovery attempt failed too:
                    // say so in a popup again, with
                    // the new reason and the button.
                    pendingLine = line;
                    pendingNeedsPairing =
                        !PrivilegeFlow.pairingStored(act);
                    maybeShow(act);
                }
            });
        }).start();
    }
}

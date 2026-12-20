package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;

/**
 * The launch update pop-up. When the start-of-app check finds a
 * newer version on the feed, this dialog announces it on its own:
 * nobody should have to go hunting in a menu for an update
 * (David's order, 2026-12-20). "Update now" hands back to the
 * caller, which runs the one existing updater flow (the same one
 * the Check for updates menu item runs). "Later" dismisses for
 * this launch only. All copy lives here as named constants.
 */
public final class UpdatePrompt {
    private UpdatePrompt() {}

    public static final String TITLE = "Update available";
    public static final String BODY_READY = "Version %s is ready.";
    public static final String BTN_UPDATE_NOW = "Update now";
    public static final String BTN_LATER = "Later";

    /**
     * Show the pop-up. Exactly one of the two runnables runs:
     * onUpdateNow for the positive button, onLater for the
     * negative button, a back press, or a tap outside.
     */
    public static void show(Activity activity, String versionName, String notes,
                            Runnable onUpdateNow, Runnable onLater) {
        String body = String.format(BODY_READY, versionName);
        if (notes != null && !notes.isEmpty()) body += "\n\n" + notes;
        final boolean[] answered = {false};
        Runnable laterOnce = () -> {
            if (!answered[0]) { answered[0] = true; onLater.run(); }
        };
        new AlertDialog.Builder(activity)
            .setTitle(TITLE)
            .setMessage(body)
            .setPositiveButton(BTN_UPDATE_NOW, (d, w) -> {
                if (!answered[0]) { answered[0] = true; onUpdateNow.run(); }
            })
            .setNegativeButton(BTN_LATER, (d, w) -> laterOnce.run())
            .setOnCancelListener(d -> laterOnce.run())
            .show();
    }
}

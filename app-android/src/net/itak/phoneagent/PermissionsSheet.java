package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.app.KeyguardManager;
import android.content.Context;
import android.content.Intent;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The permission rung picker: the four standing rungs from
 * UiSettings, with the current one checked. The rung lives in
 * the Rust core's approvals settings (the seam in UiSettings):
 * opening the sheet refreshes the local mirror from the core,
 * and picking a rung saves it through the core first, so the
 * sheet always shows the rung actually in force.
 *
 * Full access is the one rung with a gate on the way in: it
 * asks for the device credential (the lock screen confirm the
 * platform provides) and is saved only when that comes back
 * OK. A phone with no secure lock screen cannot turn Full
 * access on at all, and the sheet says so in plain words. The
 * Full access row is drawn in the warning color.
 *
 * A footer names the non-waivable list: the things that ask at
 * every rung, Full access included, because no rung turns them
 * off.
 */
public final class PermissionsSheet {
    private PermissionsSheet() {}

    /** Request code for the Full access credential confirm.
     *  Host activities forward their onActivityResult to
     *  handleConfirmResult below. */
    public static final int REQ_CONFIRM_FULL_ACCESS = 71;

    public static final String FOOTER_NONWAIVABLE =
        "Some things always ask, and no rung turns them off: "
        + "blocked apps, your location, memory confirms, and "
        + "playbook installs.";

    public static final String NO_LOCK_LINE =
        "Full access needs a secure lock screen on this phone, "
        + "and this phone does not have one set up. Add a PIN, "
        + "pattern, or password in the phone settings first.";

    public static final String CONFIRM_TITLE = "Turn on Full access";
    public static final String CONFIRM_LINE =
        "Confirm it is you, and Full access turns on.";

    public static final String CANCELLED_LINE =
        "Full access was not turned on. The rung stays as it was.";

    public static final String SAVE_FAILED_LINE =
        "That change could not be saved. The rung stays as it was.";

    private static final int[] RUNG_ICONS = {
        R.drawable.ic_hand,
        R.drawable.ic_shield,
        R.drawable.ic_bolt,
        R.drawable.ic_lock_open,
    };

    private static final int[] RUNG_TINTS = {
        UiTheme.COLOR_TEXT,
        UiTheme.COLOR_ACCENT,
        UiTheme.COLOR_PALE_RED,
        UiTheme.COLOR_WARNING,
    };

    // The reference card gives the icons a wide zone before the
    // text column (drift 07 entry B4).
    private static final int ICON_ZONE_W = 48;

    // The Full access pick waiting on its credential confirm:
    // the change callback to finish with when the confirm
    // comes back through the host activity.
    private static Runnable pendingChanged;

    public static void show(final Activity act, final Runnable onChanged) {
        // The core holds the rung; refresh the mirror before
        // anything is drawn so the check mark is honest.
        UiSettings.refreshRungFromCore(act);

        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        // Reference title: body-plus size, regular weight, and no
        // subtitle line under it (entries B1 and B2).
        TextView title = UiTheme.text(act, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, false);
        title.setText("Permissions");
        content.addView(title);

        final Dialog[] box = new Dialog[1];
        final int current = UiSettings.rung(act);
        for (int i = 0; i < UiSettings.RUNG_NAMES.length; i++) {
            final int rung = i;
            boolean isFullAccess = rung == UiSettings.RUNG_FULL_ACCESS;
            LinearLayout row = new LinearLayout(act);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V),
                0, UiTheme.dp(act, UiTheme.ROW_PAD_V));
            row.setLayoutParams(new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT));

            android.widget.ImageView icon = UiTheme.iconView(act,
                RUNG_ICONS[rung], UiTheme.ICON_GLYPH, RUNG_TINTS[rung]);
            LinearLayout iconZone = new LinearLayout(act);
            iconZone.setGravity(Gravity.CENTER_VERTICAL);
            iconZone.setLayoutParams(new LinearLayout.LayoutParams(
                UiTheme.dp(act, ICON_ZONE_W),
                LinearLayout.LayoutParams.WRAP_CONTENT));
            iconZone.addView(icon);
            row.addView(iconZone);

            LinearLayout col = new LinearLayout(act);
            col.setOrientation(LinearLayout.VERTICAL);
            col.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            TextView name = UiTheme.text(act, UiTheme.TEXT_BODY,
                isFullAccess ? UiTheme.COLOR_WARNING : UiTheme.COLOR_TEXT,
                false);
            name.setText(UiSettings.RUNG_NAMES[rung]);
            col.addView(name);
            TextView blurb = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            blurb.setText(UiSettings.RUNG_BLURBS[rung]);
            col.addView(blurb);
            row.addView(col);

            if (rung == current) {
                row.addView(UiTheme.iconView(act, R.drawable.ic_check,
                    UiTheme.ICON_GLYPH,
                    isFullAccess ? UiTheme.COLOR_WARNING
                        : UiTheme.COLOR_ACCENT));
            }

            row.setOnClickListener(v -> {
                if (rung == UiSettings.RUNG_FULL_ACCESS
                        && rung != current) {
                    if (box[0] != null) box[0].dismiss();
                    askCredentialForFullAccess(act, onChanged);
                    return;
                }
                if (UiSettings.saveRung(act, rung)) {
                    Core.nativeDiag("permission rung set to "
                        + UiSettings.RUNG_NAMES[rung]);
                    if (box[0] != null) box[0].dismiss();
                    if (onChanged != null) onChanged.run();
                } else {
                    Core.nativeDiag("permission rung save refused "
                        + "by the core");
                    if (box[0] != null) box[0].dismiss();
                    showNote(act, SAVE_FAILED_LINE);
                }
            });
            content.addView(row);
        }

        TextView footer = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        footer.setText(FOOTER_NONWAIVABLE);
        footer.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams footerLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        footerLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        footer.setLayoutParams(footerLp);
        content.addView(footer);

        box[0] = SheetUi.offsetCard(act, content);
    }

    /**
     * The Full access gate: without a secure lock screen the
     * rung cannot be enabled at all; with one, the platform
     * credential confirm decides. The rung is saved only from
     * handleConfirmResult, on RESULT_OK.
     */
    private static void askCredentialForFullAccess(Activity act,
                                                   Runnable onChanged) {
        KeyguardManager km = (KeyguardManager)
            act.getSystemService(Context.KEYGUARD_SERVICE);
        if (km == null || !km.isDeviceSecure()) {
            Core.nativeDiag("full access refused: no secure lock screen");
            showNote(act, NO_LOCK_LINE);
            return;
        }
        Intent intent = km.createConfirmDeviceCredentialIntent(
            CONFIRM_TITLE, CONFIRM_LINE);
        if (intent == null) {
            Core.nativeDiag("full access refused: no credential "
                + "confirm available");
            showNote(act, NO_LOCK_LINE);
            return;
        }
        pendingChanged = onChanged;
        act.startActivityForResult(intent, REQ_CONFIRM_FULL_ACCESS);
    }

    /**
     * Finishes a Full access pick when the host activity's
     * onActivityResult carries the credential confirm back.
     * Returns true when the request code was this sheet's, so
     * the host can stop there. RESULT_OK saves the rung through
     * the core; anything else leaves the rung where it was and
     * says why in a popup.
     */
    public static boolean handleConfirmResult(Activity act, int requestCode,
                                              int resultCode) {
        if (requestCode != REQ_CONFIRM_FULL_ACCESS) return false;
        Runnable changed = pendingChanged;
        pendingChanged = null;
        if (resultCode == Activity.RESULT_OK) {
            if (UiSettings.saveRung(act, UiSettings.RUNG_FULL_ACCESS)) {
                Core.nativeDiag("permission rung set to "
                    + UiSettings.RUNG_NAMES[UiSettings.RUNG_FULL_ACCESS]);
                if (changed != null) changed.run();
            } else {
                Core.nativeDiag("permission rung save refused "
                    + "by the core");
                showNote(act, SAVE_FAILED_LINE);
            }
        } else {
            Core.nativeDiag("full access not confirmed; rung unchanged");
            showNote(act, CANCELLED_LINE);
        }
        return true;
    }

    /** A plain note in a popup box: a refusal or a failed save
     *  is never a small inline line. */
    static void showNote(Activity act, String line) {
        new AlertDialog.Builder(act)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
    }
}

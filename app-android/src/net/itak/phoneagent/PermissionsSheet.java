package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The permission rung picker: the four standing orders from
 * UiSettings, with the current one checked. Picking one saves it,
 * logs it, dismisses, and tells the caller through onChanged so
 * the composer lock button can redraw.
 */
public final class PermissionsSheet {
    private PermissionsSheet() {}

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

    public static void show(final Activity act, final Runnable onChanged) {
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
                UiSettings.setRung(act, rung);
                Core.nativeDiag("permission rung set to "
                    + UiSettings.RUNG_NAMES[rung]);
                if (box[0] != null) box[0].dismiss();
                if (onChanged != null) onChanged.run();
            });
            content.addView(row);
        }

        box[0] = SheetUi.offsetCard(act, content);
    }
}

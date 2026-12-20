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
        UiTheme.COLOR_BADGE_TEXT,
        UiTheme.COLOR_WARNING,
    };

    public static void show(final Activity act, final Runnable onChanged) {
        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Permissions");
        content.addView(title);

        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText("The standing order the app's tools will obey as tools land (Phase 7).");
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        slp.topMargin = UiTheme.dp(act, 4);
        slp.bottomMargin = UiTheme.dp(act, UiTheme.GAP);
        sub.setLayoutParams(slp);
        content.addView(sub);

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
            LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
                UiTheme.dp(act, UiTheme.ICON_GLYPH),
                UiTheme.dp(act, UiTheme.ICON_GLYPH));
            ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
            icon.setLayoutParams(ilp);
            row.addView(icon);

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

        box[0] = SheetUi.cardSheet(act, content);
    }
}

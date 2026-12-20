package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The composer's plus sheet: context facts, attach entries for
 * later phases, and the voice auto-send switch. Opened from the
 * plus button in the composer; slot rows dismiss the sheet first,
 * then open their placeholder screen.
 */
public final class PlusSheet {
    private PlusSheet() {}

    public static void show(final Activity act, boolean hasModel,
                            String composerText) {
        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        final Dialog[] box = new Dialog[1];

        // Context and usage: information only, not clickable.
        String contextSub = hasModel
            ? "Context window: 4,096 tokens. Tokens used are not reported by the local engine."
            : "No model loaded yet.";
        content.addView(row(act, R.drawable.ic_context, UiTheme.COLOR_MUTED,
            "Context and Usage", contextSub, null, null, false));

        content.addView(row(act, R.drawable.ic_image, UiTheme.COLOR_TEXT,
            "Photo or image", null, null, v -> {
                dismiss(box);
                SlotActivity.open(act, "Photo or image", "Phase 8",
                    "Attaching a photo for the model to see arrives with perception in Phase 8.");
            }, false));

        content.addView(row(act, R.drawable.ic_file, UiTheme.COLOR_TEXT,
            "Any file", null, null, v -> {
                dismiss(box);
                SlotActivity.open(act, "Any file", "Phase 6",
                    "Attaching files for the model to read arrives with tools in Phase 6.");
            }, false));

        // Auto send: a saved switch, live today, used by voice in
        // Phase 13. The state text updates in place.
        final TextView autoState = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        autoState.setText(UiSettings.autoSend(act) ? "ON" : "OFF");
        LinearLayout autoRow = rowLayout(act);
        autoRow.addView(UiTheme.iconView(act, R.drawable.ic_plane,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        LinearLayout autoCol = new LinearLayout(act);
        autoCol.setOrientation(LinearLayout.VERTICAL);
        autoCol.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView autoTitle = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        autoTitle.setText("Auto send");
        autoCol.addView(autoTitle);
        TextView autoSub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        autoSub.setText("Send the prompt automatically once you stop speaking, without waiting for the send button.");
        autoCol.addView(autoSub);
        autoRow.addView(autoCol);
        autoRow.addView(autoState);
        autoRow.setOnClickListener(v -> {
            boolean on = !UiSettings.autoSend(act);
            UiSettings.setAutoSend(act, on);
            Core.nativeDiag("auto send set to " + on);
            autoState.setText(on ? "ON" : "OFF");
        });
        content.addView(autoRow);

        // Schedule message: greyed until scheduling is built.
        String scheduleSub = (composerText == null || composerText.trim().isEmpty())
            ? "Write a message first"
            : "Scheduling is not built yet";
        content.addView(row(act, R.drawable.ic_clock, UiTheme.COLOR_MUTED,
            "Schedule message", scheduleSub, null, null, true));

        TextView footer = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        footer.setText("Auto send applies when voice input lands in Phase 13.");
        LinearLayout.LayoutParams flp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        flp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        footer.setLayoutParams(flp);
        content.addView(footer);

        box[0] = SheetUi.cardSheet(act, content);
    }

    private static void dismiss(Dialog[] box) {
        if (box[0] != null) box[0].dismiss();
    }

    private static LinearLayout rowLayout(Activity act) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V),
            0, UiTheme.dp(act, UiTheme.ROW_PAD_V));
        row.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        return row;
    }

    private static View row(Activity act, int iconRes, int iconTint,
                            String title, String subtitle, String rightText,
                            View.OnClickListener click, boolean muted) {
        LinearLayout row = rowLayout(act);
        android.widget.ImageView icon = UiTheme.iconView(act, iconRes,
            UiTheme.ICON_GLYPH, iconTint);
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
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            muted ? UiTheme.COLOR_MUTED : UiTheme.COLOR_TEXT, false);
        t.setText(title);
        col.addView(t);
        if (subtitle != null) {
            TextView s = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            s.setText(subtitle);
            col.addView(s);
        }
        row.addView(col);

        if (rightText != null) {
            TextView r = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, true);
            r.setText(rightText);
            row.addView(r);
        }
        if (click != null) row.setOnClickListener(click);
        return row;
    }
}

package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The composer's plus sheet: a floating card anchored to the
 * left above the composer (drift 07 entry A1). Its first row is
 * the context summary in the Context & limits sheet's own
 * formats, and tapping it opens that sheet. Hairlines divide the
 * card into the reference's groups (entry A2). Slot rows dismiss
 * the sheet first, then open their placeholder screen.
 */
public final class PlusSheet {
    private PlusSheet() {}

    /**
     * The window the summary line divides by. No active provider
     * record means the on-device model is serving, so its window
     * stands. With a record, the active model's window is
     * resolved by Router.resolveWindowTokens (shipped preset
     * default first, then the models.dev catalog); 0 comes back
     * when the window is published nowhere we can read, and the
     * caller words it that way instead of borrowing a number.
     */
    private static int summaryWindow(Activity act) {
        try {
            String activeId = ProviderStore.activeId(act);
            if (activeId == null || activeId.isEmpty()) {
                return LocalProvider.CTX_TOKENS;
            }
            ProviderStore.Record rec = ProviderStore.get(act, activeId);
            if (rec == null) return LocalProvider.CTX_TOKENS;
            String modelId = ProviderStore.activeModel(act);
            if (modelId == null || modelId.isEmpty()) {
                modelId = rec.defaultModel == null ? "" : rec.defaultModel;
            }
            return Router.resolveWindowTokens(act, rec, modelId);
        } catch (Exception e) {
            Core.nativeDiag("plus sheet window lookup failed: " + e);
            return LocalProvider.CTX_TOKENS;
        }
    }

    public static void show(final Activity act, boolean hasModel,
                            String composerText) {
        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        final Dialog[] box = new Dialog[1];

        // Context and Usage: the sheet's own wording. Before the
        // first request the reference line stands; after it, the
        // "<used> / <window> tokens used" format (entry A3). The
        // used count is the ContextSheet estimate, and the window
        // is the serving model's: the on-device window, or the
        // active provider model's window resolved the router's
        // way. A provider window nobody publishes is said so,
        // never filled in with the local number.
        int used = ContextSheet.estimatedUsedTokens(act);
        int window = summaryWindow(act);
        String contextSub;
        if (used <= 0) {
            contextSub = "Context usage will appear after the first request.";
        } else if (window > 0) {
            contextSub = used + " / " + ContextSheet.compact(window)
                + " tokens used";
        } else {
            contextSub = used + " tokens used \u00b7 window not published";
        }
        content.addView(contextRow(act, "Context and Usage", contextSub,
            v -> {
                dismiss(box);
                ContextSheet.show(act);
            }));

        content.addView(divider(act));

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

        content.addView(divider(act));

        // Auto send: a saved switch, live today, used by voice in
        // Phase 13. The state text is accent when ON, muted when
        // OFF (entry A10).
        boolean autoOn = UiSettings.autoSend(act);
        final TextView autoState = UiTheme.text(act, UiTheme.TEXT_SMALL,
            autoOn ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED, true);
        autoState.setText(autoOn ? "ON" : "OFF");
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
        // A tap dismisses the sheet first, then flips the
        // setting, matching the reference row (entry A10). The
        // stored setting itself does not change.
        autoRow.setOnClickListener(v -> {
            dismiss(box);
            boolean on = !UiSettings.autoSend(act);
            UiSettings.setAutoSend(act, on);
            Core.nativeDiag("auto send set to " + on);
        });
        content.addView(autoRow);

        content.addView(divider(act));

        // Live Mode: in the reference the row sits after Auto
        // send, divider above, titled "Live Mode" with subtitle
        // "Experimental" and the four bar Live glyph (entry A8).
        // Ours is the Phase 13 slot, same as the Settings row:
        // it opens the labeled slot note, not a working toggle.
        // The ic_wave glyph is the sheet's four bar wave mark,
        // the same icon the Settings Live Mode row uses.
        content.addView(row(act, R.drawable.ic_wave,
            UiTheme.COLOR_TEXT, "Live Mode", "Experimental", null, v -> {
                dismiss(box);
                SlotActivity.open(act, "Live Mode", "Phase 13",
                    "Live Mode is hands-free voice on a fast model. It arrives with voice in Phase 13.");
            }, false));

        content.addView(divider(act));

        // Schedule message follows the composer state exactly
        // (entry A6, captures 17 and 50). Empty composer: the
        // whole row container is disabled, with the subtitle
        // "Write a message first". Text present: the row is
        // enabled at full brightness with no subtitle at all,
        // and tapping it opens the labeled slot for the feature.
        boolean hasText = composerText != null
            && !composerText.trim().isEmpty();
        if (hasText) {
            content.addView(row(act, R.drawable.ic_clock,
                UiTheme.COLOR_TEXT, "Schedule message", null, null, v -> {
                    dismiss(box);
                    SlotActivity.open(act, "Schedule message", "Phase 6",
                        "Scheduling a message to send later arrives with the tool set in Phase 6.");
                }, false));
        } else {
            View schedule = row(act, R.drawable.ic_clock,
                UiTheme.COLOR_MUTED, "Schedule message",
                "Write a message first", null, null, true);
            schedule.setEnabled(false);
            content.addView(schedule);
        }

        box[0] = SheetUi.leftCard(act, content);
    }

    private static void dismiss(Dialog[] box) {
        if (box[0] != null) box[0].dismiss();
    }

    private static View divider(Activity act) {
        View line = new View(act);
        line.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(act, 1));
        line.setLayoutParams(lp);
        return line;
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

    /**
     * The context row: its icon is the two-tone ring drawable
     * (grey ring, light-blue arc, entry A7), so it is added
     * without a color tint.
     */
    private static View contextRow(Activity act, String title, String subtitle,
                                   View.OnClickListener click) {
        LinearLayout row = rowLayout(act);
        android.widget.ImageView icon = new android.widget.ImageView(act);
        icon.setImageResource(R.drawable.ic_context_ring);
        int s = UiTheme.dp(act, UiTheme.ICON_GLYPH);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(s, s);
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(title);
        col.addView(t);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(subtitle);
        col.addView(sub);
        row.addView(col);
        if (click != null) row.setOnClickListener(click);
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

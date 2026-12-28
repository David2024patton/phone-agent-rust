package net.itak.phoneagent;

import android.content.Context;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * One capability card in the first-run flow (KG42), in
 * the original's PowerCard shape: a drawn icon badge, a
 * bold title, a one-line status body, and at the right
 * either a done badge (a filled circle with a check,
 * no button) or a small button labeled with that row's
 * own verb. Used by the storage step, the restore step,
 * and the PowerUps checklist; the words and the verb
 * come from the caller, and the caller only passes a
 * done state it read live off the device.
 */
public final class PowerCard {
    private PowerCard() {}

    public static View card(Context ctx, int iconRes, String title,
                            String body, boolean done, String verb,
                            View.OnClickListener action) {
        LinearLayout card = UiTheme.rowCard(ctx);
        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardLp.setMargins(0, UiTheme.dp(ctx, 12), 0, 0);
        card.setLayoutParams(cardLp);

        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(android.view.Gravity.CENTER_VERTICAL);

        LinearLayout badge = new LinearLayout(ctx);
        badge.setGravity(android.view.Gravity.CENTER);
        badge.setBackground(UiTheme.pill(ctx,
            done ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_BADGE_BG));
        int size = UiTheme.dp(ctx, 40);
        LinearLayout.LayoutParams badgeLp = new LinearLayout.LayoutParams(size, size);
        badgeLp.setMargins(0, 0, UiTheme.dp(ctx, 12), 0);
        badge.setLayoutParams(badgeLp);
        badge.addView(UiTheme.iconView(ctx,
            done ? R.drawable.ic_check : iconRes,
            UiTheme.ICON_GLYPH,
            done ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_TEXT));
        row.addView(badge);

        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        t.setText(title);
        col.addView(t);
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
        b.setText(body);
        col.addView(b);
        row.addView(col);

        if (!done && verb != null && !verb.isEmpty() && action != null) {
            Button btn = UiTheme.secondaryButton(ctx, verb);
            LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            btnLp.setMargins(UiTheme.dp(ctx, 10), 0, 0, 0);
            btn.setLayoutParams(btnLp);
            btn.setOnClickListener(action);
            row.addView(btn);
        }
        card.addView(row);
        return card;
    }
}

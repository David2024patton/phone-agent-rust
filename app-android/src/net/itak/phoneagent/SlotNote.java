package net.itak.phoneagent;

import android.content.Context;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The honest placeholder card for a feature that lands in a later
 * phase: a badge naming the phase, then one plain note about what
 * will live here. Used inline by screens and by SlotActivity.
 */
public final class SlotNote {
    private SlotNote() {}

    public static View build(Context ctx, String phase, String body) {
        LinearLayout card = UiTheme.rowCard(ctx);

        TextView badge = UiTheme.badge(ctx, "Arrives with " + phase);
        badge.setText("Arrives with " + phase);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.bottomMargin = UiTheme.dp(ctx, UiTheme.GAP);
        badge.setLayoutParams(blp);
        card.addView(badge);

        TextView note = UiTheme.text(ctx, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        note.setText(body);
        note.setLineSpacing(0, 1.3f);
        card.addView(note);

        return card;
    }
}

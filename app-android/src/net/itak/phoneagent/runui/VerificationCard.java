package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.UiTheme;

/**
 * The Verification card shape (drift 06 entry 10): a grey
 * rounded card, plainer than the Work summary card, with a
 * question mark tile at the left, one single line reading
 * "Verification, middle dot, <state>", and an expand chevron. No pill and
 * no bar. The state stays in the title line itself. Shape
 * primitive only; nothing expands.
 */
public final class VerificationCard {
    private VerificationCard() {}

    public static final String TITLE = "Verification";
    public static final String SEPARATOR = " \u00B7 ";

    public static View build(Context ctx, String state) {
        LinearLayout card = RunUi.card(ctx);

        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        FrameLayout tile = new FrameLayout(ctx);
        int s = UiTheme.dp(ctx, RunUi.BLOB_DP);
        tile.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        tile.setBackground(UiTheme.rounded(ctx, RunUi.COLOR_TILE_BG,
            RunUi.TILE_RADIUS_DP));
        View glyph = RunGlyphs.question(ctx, RunUi.GLYPH_DP,
            RunUi.COLOR_GLYPH_ON_TINT);
        FrameLayout.LayoutParams glp = new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.WRAP_CONTENT,
            FrameLayout.LayoutParams.WRAP_CONTENT);
        glp.gravity = Gravity.CENTER;
        glyph.setLayoutParams(glp);
        tile.addView(glyph);
        row.addView(tile);

        TextView line = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        line.setText(TITLE + SEPARATOR + state);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        line.setLayoutParams(llp);
        row.addView(line);

        row.addView(RunUi.spacer(ctx));
        row.addView(RunUi.chevron(ctx));
        card.addView(row);
        return card;
    }
}

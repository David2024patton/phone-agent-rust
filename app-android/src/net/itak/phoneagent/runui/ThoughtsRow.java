package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.UiTheme;

/**
 * The Thoughts row shape (drift 06 entry 6): a borderless row
 * with a sparkle glyph in a grey circle, the label, an expand
 * chevron, and a right aligned meta reading
 * "<seconds>s, middle dot, <tokens> tokens". When the token count is an
 * estimate the count carries a "~" prefix in the visible text
 * and "(estimated)" in the accessibility text; an exact count
 * carries neither. Shape primitive only; nothing expands.
 */
public final class ThoughtsRow {
    private ThoughtsRow() {}

    public static final String LABEL = "Thoughts";
    public static final String SEPARATOR = " \u00B7 ";
    public static final String ESTIMATE_MARK = "~";
    public static final String ESTIMATED_SUFFIX = " (estimated)";

    public static View build(Context ctx, long seconds, long tokens,
                             boolean estimated) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int v = UiTheme.dp(ctx, RunUi.ROW_PAD_V_DP);
        row.setPadding(0, v, 0, v);

        // Compact: a small muted sparkle and small muted text,
        // not the 40dp circle and body text it used to carry.
        row.addView(RunGlyphs.sparkle(ctx, 14, UiTheme.COLOR_MUTED));

        TextView label = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        label.setText(LABEL);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(ctx, 6);
        label.setLayoutParams(llp);
        row.addView(label);

        row.addView(RunUi.chevron(ctx));
        row.addView(RunUi.spacer(ctx));

        String meta = seconds + "s" + SEPARATOR
            + (estimated ? ESTIMATE_MARK : "") + tokens + " tokens";
        TextView metaView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        metaView.setText(meta);
        metaView.setContentDescription(estimated ? meta + ESTIMATED_SUFFIX : meta);
        row.addView(metaView);

        return row;
    }

    /**
     * A Thoughts row with no token figure at all (0.36.144):
     * the step thought, but its door reported no reasoning
     * split and no reasoning bytes were counted, so there is
     * nothing honest to count from. The row shows only the
     * step's seconds; no number is invented.
     */
    public static View buildBare(Context ctx, long seconds) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int v = UiTheme.dp(ctx, RunUi.ROW_PAD_V_DP);
        row.setPadding(0, v, 0, v);

        row.addView(RunGlyphs.sparkle(ctx, 14, UiTheme.COLOR_MUTED));

        TextView label = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        label.setText(LABEL);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(ctx, 6);
        label.setLayoutParams(llp);
        row.addView(label);

        row.addView(RunUi.chevron(ctx));
        row.addView(RunUi.spacer(ctx));

        TextView metaView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        metaView.setText(seconds + "s");
        row.addView(metaView);

        return row;
    }
}

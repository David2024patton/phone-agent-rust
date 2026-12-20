package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.R;
import net.itak.phoneagent.UiTheme;

/**
 * The Work summary card shape (drift 06 entry 9): a grey
 * rounded card with a double check glyph in a light blue
 * circle, the bold title, a "Worked for <total>s" subtitle, a
 * "<done> / <total>" pill, an expand chevron, and a segmented
 * bar with one segment per step, green for each completed
 * step. Shape primitive only; nothing expands.
 *
 * The app drawable set has a single check only, so the double
 * check is two overlapping check drawables offset sideways.
 */
public final class WorkSummaryCard {
    private WorkSummaryCard() {}

    public static final String TITLE = "Work summary";
    public static final String SUBTITLE_PREFIX = "Worked for ";

    // Double check overlap, in dp.
    private static final int CHECK_DP = 16;
    private static final int CHECK_OFFSET_DP = 7;

    public static View build(Context ctx, long totalSeconds, int done,
                             int total) {
        LinearLayout card = RunUi.card(ctx);

        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(doubleCheckCircle(ctx));

        LinearLayout texts = new LinearLayout(ctx);
        texts.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams xlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        xlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        texts.setLayoutParams(xlp);
        TextView title = UiTheme.text(ctx, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE);
        texts.addView(title);
        TextView subtitle = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subtitle.setText(SUBTITLE_PREFIX + totalSeconds + "s");
        texts.addView(subtitle);
        header.addView(texts);

        header.addView(RunUi.spacer(ctx));
        header.addView(RunUi.pillLabel(ctx, done + " / " + total,
            RunUi.COLOR_CIRCLE_GREY, UiTheme.COLOR_TEXT, true));
        header.addView(RunUi.chevron(ctx));
        card.addView(header);

        card.addView(segmentBar(ctx, done, total));
        return card;
    }

    private static View doubleCheckCircle(Context ctx) {
        FrameLayout circle = new FrameLayout(ctx);
        int s = UiTheme.dp(ctx, RunUi.BLOB_DP);
        circle.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        circle.setBackground(UiTheme.pill(ctx, RunUi.COLOR_CIRCLE_BLUE_BG));
        int base = (RunUi.BLOB_DP - CHECK_DP) / 2;
        circle.addView(checkAt(ctx, base - CHECK_OFFSET_DP / 2, base));
        circle.addView(checkAt(ctx, base + CHECK_OFFSET_DP / 2, base));
        return circle;
    }

    private static View checkAt(Context ctx, int leftDp, int topDp) {
        View check = UiTheme.iconView(ctx, R.drawable.ic_check, CHECK_DP,
            UiTheme.COLOR_ON_ACCENT);
        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
            UiTheme.dp(ctx, CHECK_DP), UiTheme.dp(ctx, CHECK_DP));
        lp.leftMargin = UiTheme.dp(ctx, leftDp);
        lp.topMargin = UiTheme.dp(ctx, topDp);
        check.setLayoutParams(lp);
        return check;
    }

    private static View segmentBar(Context ctx, int done, int total) {
        LinearLayout bar = new LinearLayout(ctx);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setLayoutParams(RunUi.belowGap(ctx));
        for (int i = 0; i < total; i++) {
            View seg = new View(ctx);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                0, UiTheme.dp(ctx, RunUi.SEG_H_DP), 1f);
            if (i > 0) lp.leftMargin = UiTheme.dp(ctx, RunUi.SEG_GAP_DP);
            seg.setLayoutParams(lp);
            seg.setBackground(UiTheme.pill(ctx,
                i < done ? RunUi.COLOR_SEG_DONE : RunUi.COLOR_SEG_TODO));
            bar.addView(seg);
        }
        return bar;
    }
}

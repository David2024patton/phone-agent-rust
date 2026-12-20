package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;

/**
 * The onboarding progress indicator, in the reference shape: a
 * centered row of small dots with one elongated pill for the
 * current step. Completed steps are small filled accent dots,
 * upcoming steps are small pale dots, and only the current step
 * stretches into a pill. The row carries a "Step N of M" content
 * description so accessibility announces the position the dots
 * show. Pure view; the onboarding activity owns which step is
 * current and how many steps the flow really has.
 */
public class StepDots {
    // Named sizes for the indicator, in dp.
    private static final int DOT_DP = 8;
    private static final int PILL_W_DP = 24;
    private static final int GAP_DP = 8;

    private final Context ctx;
    private final LinearLayout row;
    private final View[] marks;
    private final int count;

    public StepDots(Context ctx, int count) {
        this.ctx = ctx;
        this.count = count;
        row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER);
        marks = new View[count];
        for (int i = 0; i < count; i++) {
            View mark = new View(ctx);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                UiTheme.dp(ctx, DOT_DP), UiTheme.dp(ctx, DOT_DP));
            if (i > 0) lp.setMargins(UiTheme.dp(ctx, GAP_DP), 0, 0, 0);
            mark.setLayoutParams(lp);
            marks[i] = mark;
            row.addView(mark);
        }
        setStep(0);
    }

    public View view() {
        return row;
    }

    public void setStep(int current) {
        for (int i = 0; i < marks.length; i++) {
            LinearLayout.LayoutParams lp = (LinearLayout.LayoutParams) marks[i].getLayoutParams();
            if (i == current) {
                lp.width = UiTheme.dp(ctx, PILL_W_DP);
                marks[i].setBackground(UiTheme.pill(ctx, UiTheme.COLOR_ACCENT));
            } else if (i < current) {
                lp.width = UiTheme.dp(ctx, DOT_DP);
                marks[i].setBackground(UiTheme.pill(ctx, UiTheme.COLOR_ACCENT));
            } else {
                lp.width = UiTheme.dp(ctx, DOT_DP);
                marks[i].setBackground(UiTheme.pill(ctx, UiTheme.COLOR_EDGE));
            }
            marks[i].setLayoutParams(lp);
        }
        row.setContentDescription("Step " + (current + 1) + " of " + count);
    }
}

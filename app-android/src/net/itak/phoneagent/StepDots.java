package net.itak.phoneagent;

import android.content.Context;
import android.view.View;
import android.widget.LinearLayout;

/**
 * The onboarding progress indicator: a row of small rounded bars,
 * one per step. Bars up to and including the current step burn in
 * the accent color; the rest sit in the edge color. Pure view; the
 * onboarding activity owns which step is current.
 */
public class StepDots {
    private final Context ctx;
    private final LinearLayout row;
    private final View[] bars;

    public StepDots(Context ctx, int count) {
        this.ctx = ctx;
        row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        bars = new View[count];
        for (int i = 0; i < count; i++) {
            View bar = new View(ctx);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                UiTheme.dp(ctx, UiTheme.STEP_BAR_W), UiTheme.dp(ctx, UiTheme.STEP_BAR_H));
            if (i > 0) lp.setMargins(UiTheme.dp(ctx, UiTheme.STEP_BAR_GAP), 0, 0, 0);
            bar.setLayoutParams(lp);
            bars[i] = bar;
            row.addView(bar);
        }
        setStep(0);
    }

    public View view() {
        return row;
    }

    public void setStep(int current) {
        for (int i = 0; i < bars.length; i++) {
            bars[i].setBackground(UiTheme.pill(ctx,
                i <= current ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_EDGE));
        }
    }
}

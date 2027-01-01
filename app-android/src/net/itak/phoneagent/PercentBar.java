package net.itak.phoneagent;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.view.Gravity;
import android.widget.FrameLayout;
import android.widget.ProgressBar;
import android.widget.TextView;

/**
 * A horizontal progress bar that carries its percent on
 * the bar itself (0.36.146), the treatment David asked
 * for after watching the 0.36.142 update download: the
 * number rides the bar, not only the text line under it.
 *
 * One widget for every surface with a true percent: the
 * update dialog and the Settings Updates row (the logo
 * gradient or the accent tint, set by the caller), the
 * model download bar, and the environment install bar.
 * The math is ProgressPercent's; this class only draws.
 *
 * Honesty rule: a surface with no true percent calls
 * setIndeterminate and the label hides. The widget never
 * prints a number it was not given the bytes for, which
 * is why the installing shape (Android reports no
 * install percent) stays an animated bar with no label.
 */
public final class PercentBar extends FrameLayout {

    /** Tall enough for the label to sit on the bar. A
     *  named size, like every other size in the app. */
    public static final int BAR_HEIGHT_DP = 20;

    private final ProgressBar bar;
    private final TextView label;

    public PercentBar(Context ctx) {
        super(ctx);
        bar = new ProgressBar(ctx, null,
            android.R.attr.progressBarStyleHorizontal);
        bar.setMax(1000);
        addView(bar, new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT));
        label = new TextView(ctx);
        label.setGravity(Gravity.CENTER);
        label.setTextSize(UiTheme.TEXT_SMALL);
        label.setTypeface(Typeface.DEFAULT_BOLD);
        label.setTextColor(UiTheme.COLOR_ON_ACCENT);
        // A soft dark shadow so the white number reads on
        // the pale track as well as on the colored fill.
        label.setShadowLayer(3f, 0f, 1f, 0x99000000);
        label.setVisibility(GONE);
        addView(label, new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT));
        setMinimumHeight(UiTheme.dp(ctx, BAR_HEIGHT_DP));
    }

    /** The fill drawable, for the update dialog's logo
     *  gradient. Pass-through to the inner bar. */
    public void setProgressDrawable(Drawable d) {
        bar.setProgressDrawable(d);
    }

    /** The fill tint, for the accent-tinted bars.
     *  Pass-through to the inner bar. */
    public void setProgressTintList(ColorStateList tint) {
        bar.setProgressTintList(tint);
    }

    /** Animated, numberless: the honest shape for a phase
     *  with no true percent (verifying, installing). */
    public void setIndeterminate(boolean indeterminate) {
        bar.setIndeterminate(indeterminate);
        if (indeterminate) label.setVisibility(GONE);
    }

    /** Show the true percent of done out of total, on the
     *  bar. An unknown or non-positive total reads as no
     *  true percent and the bar goes indeterminate. */
    public void setFraction(long done, long total) {
        int pct = ProgressPercent.percent(done, total);
        if (pct < 0) {
            setIndeterminate(true);
            return;
        }
        bar.setIndeterminate(false);
        bar.setProgress(ProgressPercent.permille(done, total));
        label.setText(ProgressPercent.label(done, total));
        label.setVisibility(VISIBLE);
    }

    /** Show a percent the caller already holds as a whole
     *  number (the environment install's byte percent).
     *  A negative value reads as no true percent. */
    public void setPercent(int pct) {
        if (pct < 0) {
            setIndeterminate(true);
            return;
        }
        int clamped = Math.min(100, Math.max(0, pct));
        bar.setIndeterminate(false);
        bar.setProgress(clamped * 10);
        label.setText(clamped + "%");
        label.setVisibility(VISIBLE);
    }
}

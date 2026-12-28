package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewParent;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * The settings search landing (KG40, 0.36.96): what
 * happens when a search result or deep link names a page
 * plus an anchor. Ported from the original's
 * SettingsAnchor: the page opens with the anchor label,
 * the sections holding it are expanded, the anchor is
 * scrolled to near the top of the viewport, and it keeps
 * a highlight tint for a named duration before the tint
 * clears.
 *
 * The anchor is matched by rendered label text (the
 * original's text-matched anchor overload): the first
 * TextView whose text equals the anchor label is the
 * target, and the row it sits in (its parent layout) is
 * what scrolls and tints, the way the original tints the
 * row a shared anchor wraps. Expansion in this tree means
 * un-hiding: our settings pages keep their sections
 * expanded and hide nothing, so the reveal step walks the
 * anchor's ancestors and any section titled in the within
 * list and sets every hidden one visible, the same
 * contract the original's disclosure reveal performs.
 *
 * The landing retries while the anchor settles (the
 * original waits for the anchor to stop moving, up to
 * about 1,200 ms): pages that rebuild their rows on
 * resume replace the view the first attempt found, so a
 * later attempt re-finds it in the live tree.
 *
 * Every value comes from the named settings through
 * SettingsSearchIndex.Config. Diagnostics and pulses
 * carry event names and counts only: the anchor label is
 * user-facing content and never rides either channel.
 */
public final class SettingsAnchorLand {

    private SettingsAnchorLand() {}

    /** Apply the landing an intent asks for. A page level
     *  intent (no anchor) does nothing. Safe to call more
     *  than once for one intent (a page that refreshes on
     *  resume calls it again after the refresh); the tint
     *  clear is keyed to the view it lands on. */
    public static void apply(final Activity act,
            final ScrollView scroll, Intent intent) {
        final String anchor = SettingsDestination.anchorOf(intent);
        if (anchor == null || scroll == null) return;
        final List<String> within =
            SettingsDestination.withinOf(intent);
        final SettingsSearchIndex.Config cfg =
            SettingsSearchIndex.config();
        Core.nativeDiag("settings search: landing started");
        Core.nativePulse("settings_search_landing");
        final Handler handler =
            new Handler(Looper.getMainLooper());
        final int[] attempt = {0};
        final Runnable[] step = new Runnable[1];
        step[0] = () -> {
            attempt[0]++;
            boolean landed = tryLand(act, scroll, anchor, within, cfg);
            if (!landed && attempt[0] < cfg.settleAttempts) {
                handler.postDelayed(step[0], 150);
            } else if (!landed) {
                Core.nativeDiag("settings search: anchor not found");
                Core.nativePulse("settings_search_miss");
            }
        };
        scroll.post(step[0]);
    }

    /** One landing attempt. Returns true when the anchor
     *  was found, expanded, scrolled to, and tinted. */
    private static boolean tryLand(Activity act, ScrollView scroll,
            String anchor, List<String> within,
            SettingsSearchIndex.Config cfg) {
        View root = scroll.getChildAt(0);
        if (root == null) return false;
        // Expand the sections the within list names, then
        // the anchor's own ancestors, before measuring
        // anything: a hidden section moves the anchor.
        for (String section : within) {
            View header = findText(root, section);
            if (header != null) unhideAncestors(header, scroll);
        }
        View label = findText(root, anchor);
        if (label == null) return false;
        unhideAncestors(label, scroll);
        View row = rowOf(label);
        // Scroll so the row sits at the named margin below
        // the top of the viewport, the original's landing.
        int[] loc = new int[2];
        row.getLocationInWindow(loc);
        int[] scrollLoc = new int[2];
        scroll.getLocationInWindow(scrollLoc);
        int margin = UiTheme.dp(act, cfg.scrollMarginDp);
        int target = scroll.getScrollY()
            + (loc[1] - scrollLoc[1]) - margin;
        if (target < 0) target = 0;
        scroll.smoothScrollTo(0, target);
        tint(row, cfg);
        Core.nativeDiag("settings search: landed");
        Core.nativePulse("settings_search_landed");
        return true;
    }

    /** The first TextView in the tree whose text equals
     *  the label, depth first, visible or not. */
    private static View findText(View view, String label) {
        if (view instanceof TextView) {
            CharSequence t = ((TextView) view).getText();
            if (t != null && label.equals(t.toString())) return view;
        }
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                View found = findText(group.getChildAt(i), label);
                if (found != null) return found;
            }
        }
        return null;
    }

    /** Set every hidden ancestor of the view visible, up
     *  to (not including) the scroll view itself. */
    private static void unhideAncestors(View view, View stop) {
        ViewParent p = view.getParent();
        while (p instanceof View && p != stop) {
            View parent = (View) p;
            if (parent.getVisibility() != View.VISIBLE) {
                parent.setVisibility(View.VISIBLE);
            }
            p = parent.getParent();
        }
    }

    /** The row a label sits in: its parent layout, or the
     *  label itself when it has no layout parent. */
    private static View rowOf(View label) {
        ViewParent p = label.getParent();
        if (p instanceof View) return (View) p;
        return label;
    }

    /** Tint the row with the accent at the named alpha,
     *  then restore its background after the named
     *  duration. A row already tinted by an earlier
     *  landing keeps its original background saved. */
    private static void tint(final View row,
            SettingsSearchIndex.Config cfg) {
        Object saved = row.getTag();
        final Drawable original;
        if (saved instanceof Drawable) {
            original = (Drawable) saved;
        } else {
            original = row.getBackground();
            if (original != null) row.setTag(original);
        }
        int alpha = (int) (255L * cfg.highlightAlphaPercent / 100L);
        int color = (UiTheme.COLOR_ACCENT & 0x00FFFFFF)
            | (alpha << 24);
        row.setBackground(new ColorDrawable(color));
        new Handler(Looper.getMainLooper()).postDelayed(() -> {
            row.setBackground(original);
            row.setTag(null);
        }, cfg.highlightMs);
    }

    /** The within list as data, for callers that hold the
     *  extras separately. */
    public static List<String> withinList(String joined) {
        List<String> out = new ArrayList<>();
        if (joined == null || joined.isEmpty()) return out;
        for (String part : joined.split(
                SettingsDestination.WITHIN_SEP)) {
            if (!part.isEmpty()) out.add(part);
        }
        return out;
    }
}

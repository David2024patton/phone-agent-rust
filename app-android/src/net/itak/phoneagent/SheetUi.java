package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.widget.LinearLayout;
import android.widget.ScrollView;

/**
 * The sheet shapes of the harness face: a full-width bottom sheet
 * with rounded top corners and a drag handle, a centered floating
 * card sheet, and the anchored floating cards the reference uses
 * for the plus sheet, the permissions sheet,
 * and the more-options menu. Anchors and widths are fractions of
 * the screen, taken from the reference capture bounds in
 * docs/drift/07-sheets.md (entries A1, B4, D1, E1). Every shape
 * builds the chrome around the caller's content, shows the
 * dialog, and returns it. Tapping outside dismisses every shape
 * except the centered card, whose dismissal is its caller's call
 * (the update download card must not click away mid-download).
 *
 * Every shape also caps its height and scrolls (see
 * scrollableContent): a dialog window sized WRAP_CONTENT has no
 * height limit of its own, so tall content ran straight past the
 * edge of the screen with no way to reach the lower rows. That
 * is the trap that cut the Terminal row off the more-options
 * menu on a real phone. SheetUi has no diagnostics channel of
 * its own and none is invented here; this comment is the record.
 */
public final class SheetUi {
    private SheetUi() {}

    private static final int HANDLE_W = 30;
    private static final int HANDLE_H = 4;
    private static final int HANDLE_GAP = 10;
    // A flexible spacer's height in a horizontal row: fixed at
    // zero, never WRAP_CONTENT (see hSpacer).
    private static final int SPACER_H = 0;

    // Anchored card geometry, as fractions of the screen size.
    private static final float CARD_W_WIDE = 0.71f;
    private static final float PLUS_LEFT = 0.054f;
    private static final float PERMS_LEFT = 0.176f;
    private static final float CARD_BOTTOM_GAP = 0.12f;
    private static final float MENU_RIGHT = 0.024f;
    private static final float MENU_TOP = 0.053f;

    // Height caps. A bottom sheet may take at most this fraction
    // of the screen height; a floating card gets the space left
    // between its anchor offset and the far edge of the screen,
    // minus CARD_EDGE_MARGIN dp of breathing room at that edge.
    private static final float SHEET_MAX_FRACTION = 0.92f;
    private static final int CARD_EDGE_MARGIN = 16;
    // The centered card's gradient border thickness: the logo
    // gradient frame the sheet ground sits inside.
    private static final int CARD_BORDER_DP = 2;

    public static Dialog bottomSheet(Activity act, View content) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(UiTheme.COLOR_SHEET_BG);
        float r = UiTheme.dp(act, UiTheme.RADIUS_SHEET);
        bg.setCornerRadii(new float[]{r, r, r, r, 0, 0, 0, 0});
        wrap.setBackground(bg);
        wrap.addView(handle(act));
        // The handle stays pinned above the scroll area, so the
        // scroll cap leaves room for it inside the sheet cap.
        int screenH = act.getResources().getDisplayMetrics().heightPixels;
        int cap = (int) (screenH * SHEET_MAX_FRACTION);
        int handleReserve = UiTheme.dp(act, HANDLE_H + 2 * HANDLE_GAP);
        wrap.addView(scrollableContent(act, content, cap - handleReserve));

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        placeWindow(d, Gravity.BOTTOM, 0);
        d.setCanceledOnTouchOutside(true);
        d.show();
        capWindowHeight(wrap, d,
            WindowManager.LayoutParams.MATCH_PARENT, cap);
        // The scrim around the sheet closes it; name it for
        // accessibility, as the reference does ("Close sheet").
        Window w = d.getWindow();
        if (w != null) {
            w.getDecorView().setContentDescription("Close sheet");
        }
        return d;
    }

    public static Dialog cardSheet(Activity act, View content) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setBackground(
            UiTheme.rounded(act, UiTheme.COLOR_SHEET_BG, UiTheme.RADIUS_CARD));
        int margin = UiTheme.dp(act, UiTheme.PAD_ROOT);
        int screenH = act.getResources().getDisplayMetrics().heightPixels;
        int cap = (int) (screenH * SHEET_MAX_FRACTION) - margin;
        wrap.addView(scrollableContent(act, content, cap));

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        placeWindow(d, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL, margin);
        d.setCanceledOnTouchOutside(true);
        d.show();
        // Width is only known once the window exists: match the
        // parent minus the side margins, bottom margin included.
        Window w = d.getWindow();
        if (w != null) {
            int width = act.getResources().getDisplayMetrics().widthPixels
                - 2 * margin;
            w.setLayout(width, WindowManager.LayoutParams.WRAP_CONTENT);
            capWindowHeight(wrap, d, width, cap);
        }
        return d;
    }

    /**
     * Centered card: the same floating card family, placed in
     * the middle of the screen over the dialog dim, framed by a
     * border running the logo gradient (green on the left to
     * blue on the right) so the card stands clear of the page
     * behind it instead of blending into it. Built for the
     * update download card (David's order, 2026-12-24: centered,
     * noticeable, logo colors). Dismissal is the caller's call:
     * this shape sets neither the outside-tap nor the back
     * behavior, so a caller that must not be clicked out of
     * locks both on the returned dialog.
     */
    public static Dialog centerCard(Activity act, View content) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        float r = UiTheme.dp(act, UiTheme.RADIUS_CARD);
        GradientDrawable frame = new GradientDrawable(
            GradientDrawable.Orientation.LEFT_RIGHT,
            new int[]{UiTheme.COLOR_LOGO_GREEN, UiTheme.COLOR_LOGO_BLUE});
        frame.setCornerRadius(r);
        GradientDrawable ground = new GradientDrawable();
        ground.setColor(UiTheme.COLOR_SHEET_BG);
        ground.setCornerRadius(r);
        LayerDrawable border = new LayerDrawable(
            new android.graphics.drawable.Drawable[]{frame, ground});
        int bw = UiTheme.dp(act, CARD_BORDER_DP);
        border.setLayerInset(1, bw, bw, bw, bw);
        wrap.setBackground(border);
        int margin = UiTheme.dp(act, UiTheme.PAD_ROOT);
        int screenH = act.getResources().getDisplayMetrics().heightPixels;
        int cap = (int) (screenH * SHEET_MAX_FRACTION) - margin;
        wrap.addView(scrollableContent(act, content, cap));

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        placeWindow(d, Gravity.CENTER, 0);
        d.show();
        Window w = d.getWindow();
        if (w != null) {
            int width = act.getResources().getDisplayMetrics().widthPixels
                - 2 * margin;
            w.setLayout(width, WindowManager.LayoutParams.WRAP_CONTENT);
            capWindowHeight(wrap, d, width, cap);
        }
        return d;
    }

    /** Plus sheet: floating card anchored left, above the composer. */
    public static Dialog leftCard(Activity act, View content) {
        return floatingCard(act, content, Gravity.BOTTOM | Gravity.LEFT,
            CARD_W_WIDE, PLUS_LEFT, CARD_BOTTOM_GAP);
    }

    /** Permissions: floating card right of center, above the composer. */
    public static Dialog offsetCard(Activity act, View content) {
        return floatingCard(act, content, Gravity.BOTTOM | Gravity.LEFT,
            CARD_W_WIDE, PERMS_LEFT, CARD_BOTTOM_GAP);
    }

    /** More-options menu: floating card dropping from the top right. */
    public static Dialog topRightCard(Activity act, View content) {
        return floatingCard(act, content, Gravity.TOP | Gravity.RIGHT,
            CARD_W_WIDE, MENU_RIGHT, MENU_TOP);
    }

    /**
     * A floating card rounded on all four corners, no drag handle.
     * xFraction and yFraction position it: for a bottom gravity
     * yFraction is the gap above the screen bottom, for a top
     * gravity the drop below the screen top.
     */
    private static Dialog floatingCard(Activity act, View content, int gravity,
                                       float widthFraction, float xFraction,
                                       float yFraction) {
        android.util.DisplayMetrics dm =
            act.getResources().getDisplayMetrics();
        // The space actually available to the card: the screen
        // height minus the offset from the gravity edge (the drop
        // below the top, or the gap above the bottom), minus a
        // small margin at the far edge. The formula is the same
        // for both gravities because yFraction is measured from
        // the gravity edge in each case.
        int offset = (int) (dm.heightPixels * yFraction);
        int cap = dm.heightPixels - offset
            - UiTheme.dp(act, CARD_EDGE_MARGIN);

        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setBackground(
            UiTheme.rounded(act, UiTheme.COLOR_SHEET_BG, UiTheme.RADIUS_CARD));
        wrap.addView(scrollableContent(act, content, cap));

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        placeWindow(d, gravity, 0);
        d.setCanceledOnTouchOutside(true);
        d.show();
        Window w = d.getWindow();
        if (w != null) {
            WindowManager.LayoutParams lp = w.getAttributes();
            lp.x = (int) (dm.widthPixels * xFraction);
            lp.y = offset;
            w.setAttributes(lp);
            int width = (int) (dm.widthPixels * widthFraction);
            w.setLayout(width, WindowManager.LayoutParams.WRAP_CONTENT);
            capWindowHeight(wrap, d, width, cap);
        }
        return d;
    }

    /**
     * Make caller content fit a capped sheet or card. Content
     * that already scrolls is returned as it stands: a ScrollView
     * itself, or a root holding a direct ScrollView child (the
     * model picker, whose inner ScrollView carries weight 1, the
     * fixed-height scroll areas of the Add provider list, the
     * context sheet, and the provider form, and the update card,
     * whose pinned action row must not scroll away). Wrapping one
     * of those in a second ScrollView would measure it with no
     * height limit and starve its own scroll area, the same trap
     * hSpacer documents. Those shapes rely on the window cap
     * alone, which their inner scroll area then shrinks to fit.
     * Anything else is plain content that can grow past the cap,
     * so it goes inside a CappedScrollView: short content keeps
     * its natural height and look, tall content scrolls inside
     * the card, and the rounded background stays on the outer
     * wrap where it already was.
     */
    private static View scrollableContent(Activity act, View content,
                                          int scrollCap) {
        if (content instanceof ScrollView || hasOwnScroll(content)) {
            return content;
        }
        CappedScrollView scroll = new CappedScrollView(act, scrollCap);
        ViewGroup.LayoutParams old = content.getLayoutParams();
        ScrollView.LayoutParams lp = new ScrollView.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT);
        if (old instanceof ViewGroup.MarginLayoutParams) {
            ViewGroup.MarginLayoutParams m =
                (ViewGroup.MarginLayoutParams) old;
            lp.setMargins(m.leftMargin, m.topMargin,
                m.rightMargin, m.bottomMargin);
        }
        scroll.addView(content, lp);
        scroll.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        return scroll;
    }

    private static boolean hasOwnScroll(View content) {
        if (!(content instanceof ViewGroup)) return false;
        ViewGroup group = (ViewGroup) content;
        for (int i = 0; i < group.getChildCount(); i++) {
            if (group.getChildAt(i) instanceof ScrollView) return true;
        }
        return false;
    }

    /**
     * Backstop for the shapes scrollableContent leaves unwrapped
     * and for the wrap itself: once the dialog has laid out, if
     * the wrap is taller than the cap, pin the window to the cap.
     * Content that already fits keeps WRAP_CONTENT and its exact
     * current look. The wrapped shapes do not need this (their
     * scroll area is capped at measure time, on every layout,
     * even if the content grows after the sheet opens), but the
     * self-scrolling shapes size themselves only at show time.
     */
    private static void capWindowHeight(final View wrap, final Dialog d,
                                        final int width, final int cap) {
        wrap.post(() -> {
            if (wrap.getHeight() <= cap) return;
            Window w = d.getWindow();
            if (w != null) w.setLayout(width, cap);
        });
    }

    /**
     * A ScrollView that never measures taller than its cap.
     * A plain ScrollView inside a WRAP_CONTENT window is not
     * enough on its own: the window asks the content how tall it
     * wants to be, so the scroll area must refuse height past the
     * cap at measure time, every time, not just when first shown.
     */
    private static final class CappedScrollView extends ScrollView {
        private final int maxHeight;

        CappedScrollView(Context ctx, int maxHeight) {
            super(ctx);
            this.maxHeight = maxHeight;
        }

        @Override
        protected void onMeasure(int widthMeasureSpec,
                                 int heightMeasureSpec) {
            int capped = MeasureSpec.makeMeasureSpec(
                maxHeight, MeasureSpec.AT_MOST);
            super.onMeasure(widthMeasureSpec, capped);
        }
    }

    /**
     * The one flexible spacer for horizontal rows: width 0 with
     * weight 1, height fixed at SPACER_H. A bare View built with
     * WRAP_CONTENT height is a trap: View's default measure
     * returns the full measure-spec size under AT_MOST, so the
     * spacer claims the row's whole available height, the row
     * claims the whole column it sits in, and any weighted
     * sibling sharing that column (a page host, a ScrollView)
     * is starved to zero height and renders blank. That one
     * idiom blanked the onboarding pages, the model picker's
     * scroll area, and the Add provider list; every row that
     * needs a push-apart spacer takes this one instead.
     */
    public static View hSpacer(Context ctx) {
        View spacer = new View(ctx);
        spacer.setLayoutParams(new LinearLayout.LayoutParams(
            0, SPACER_H, 1f));
        return spacer;
    }

    private static View handle(Activity act) {
        View pill = new View(act);
        pill.setBackground(
            UiTheme.pill(act, UiTheme.COLOR_MUTED));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, HANDLE_W), UiTheme.dp(act, HANDLE_H));
        lp.gravity = Gravity.CENTER_HORIZONTAL;
        lp.topMargin = UiTheme.dp(act, HANDLE_GAP);
        lp.bottomMargin = UiTheme.dp(act, HANDLE_GAP);
        pill.setLayoutParams(lp);
        return pill;
    }

    private static void placeWindow(Dialog d, int gravity, int bottomMargin) {
        Window w = d.getWindow();
        if (w == null) return;
        w.setBackgroundDrawableResource(android.R.color.transparent);
        WindowManager.LayoutParams lp = w.getAttributes();
        lp.gravity = gravity;
        lp.width = WindowManager.LayoutParams.MATCH_PARENT;
        lp.height = WindowManager.LayoutParams.WRAP_CONTENT;
        if (bottomMargin > 0) lp.y = bottomMargin;
        w.setAttributes(lp);
    }
}

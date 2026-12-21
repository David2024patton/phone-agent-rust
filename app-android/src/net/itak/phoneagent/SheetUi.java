package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.widget.LinearLayout;

/**
 * The sheet shapes of the harness face: a full-width bottom sheet
 * with rounded top corners and a drag handle, a centered floating
 * card sheet, and the anchored floating cards the reference uses
 * for the plus sheet, the permissions sheet, the thinking popup,
 * and the more-options menu. Anchors and widths are fractions of
 * the screen, taken from the reference capture bounds in
 * docs/drift/07-sheets.md (entries A1, B4, D1, E1). Every shape
 * builds the chrome around the caller's content, shows the
 * dialog, and returns it. Tapping outside dismisses every shape.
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
    private static final float CARD_W_THINKING = 0.60f;
    private static final float PLUS_LEFT = 0.054f;
    private static final float PERMS_LEFT = 0.176f;
    private static final float CARD_BOTTOM_GAP = 0.12f;
    private static final float THINKING_LEFT = 0.046f;
    private static final float THINKING_TOP = 0.104f;
    private static final float MENU_RIGHT = 0.024f;
    private static final float MENU_TOP = 0.053f;

    public static Dialog bottomSheet(Activity act, View content) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(UiTheme.COLOR_SHEET_BG);
        float r = UiTheme.dp(act, UiTheme.RADIUS_SHEET);
        bg.setCornerRadii(new float[]{r, r, r, r, 0, 0, 0, 0});
        wrap.setBackground(bg);
        wrap.addView(handle(act));
        wrap.addView(content);

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        placeWindow(d, Gravity.BOTTOM, 0);
        d.setCanceledOnTouchOutside(true);
        d.show();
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
        wrap.addView(content);

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        int margin = UiTheme.dp(act, UiTheme.PAD_ROOT);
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

    /** Thinking popup: floating card dropping from the top left. */
    public static Dialog topLeftCard(Activity act, View content) {
        return floatingCard(act, content, Gravity.TOP | Gravity.LEFT,
            CARD_W_THINKING, THINKING_LEFT, THINKING_TOP);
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
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setBackground(
            UiTheme.rounded(act, UiTheme.COLOR_SHEET_BG, UiTheme.RADIUS_CARD));
        wrap.addView(content);

        Dialog d = new Dialog(act);
        d.setContentView(wrap);
        placeWindow(d, gravity, 0);
        d.setCanceledOnTouchOutside(true);
        d.show();
        Window w = d.getWindow();
        if (w != null) {
            android.util.DisplayMetrics dm =
                act.getResources().getDisplayMetrics();
            WindowManager.LayoutParams lp = w.getAttributes();
            lp.x = (int) (dm.widthPixels * xFraction);
            lp.y = (int) (dm.heightPixels * yFraction);
            w.setAttributes(lp);
            w.setLayout((int) (dm.widthPixels * widthFraction),
                WindowManager.LayoutParams.WRAP_CONTENT);
        }
        return d;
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

package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.widget.LinearLayout;

/**
 * The two sheet shapes of the harness face: a full-width bottom
 * sheet with rounded top corners and a drag handle, and a floating
 * card sheet inset by the root padding. Both build the chrome
 * around the caller's content, show the dialog, and return it.
 */
public final class SheetUi {
    private SheetUi() {}

    private static final int HANDLE_W = 40;
    private static final int HANDLE_H = 4;
    private static final int HANDLE_GAP = 10;

    public static Dialog bottomSheet(Activity act, View content) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(UiTheme.COLOR_SURFACE);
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
        return d;
    }

    public static Dialog cardSheet(Activity act, View content) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setBackground(
            UiTheme.rounded(act, UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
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

    private static View handle(Activity act) {
        View pill = new View(act);
        pill.setBackground(
            UiTheme.pill(act, UiTheme.COLOR_EDGE));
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

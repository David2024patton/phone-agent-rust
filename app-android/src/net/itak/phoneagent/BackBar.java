package net.itak.phoneagent;

import android.app.Activity;
import android.view.Gravity;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The shared top bar for full-screen settings-style pages: a
 * real back arrow icon (the straight arrow drawable, rotated
 * to point left) with the content description "Back", plus the
 * screen title. One job, shared by SettingsActivity and
 * GuideActivity so both screens carry the same chrome.
 */
public final class BackBar {
    private BackBar() {}

    public static LinearLayout build(final Activity activity,
                                     String title, int color) {
        LinearLayout top = new LinearLayout(activity);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout backBox = new LinearLayout(activity);
        backBox.setGravity(Gravity.CENTER);
        int backSize = UiTheme.dp(activity, UiTheme.ICON_BTN);
        backBox.setLayoutParams(new LinearLayout.LayoutParams(
            backSize, backSize));
        backBox.setContentDescription("Back");
        ImageView arrow = UiTheme.iconView(activity,
            R.drawable.ic_arrow_up, UiTheme.ICON_GLYPH, color);
        arrow.setRotation(-90f);
        backBox.addView(arrow);
        backBox.setOnClickListener(v -> activity.finish());
        top.addView(backBox);

        TextView titleView = UiTheme.text(activity,
            UiTheme.TEXT_TITLE, color, true);
        titleView.setText(title);
        top.addView(titleView);
        return top;
    }
}

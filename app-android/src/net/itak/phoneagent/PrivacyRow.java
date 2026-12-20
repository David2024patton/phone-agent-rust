package net.itak.phoneagent;

import android.content.Context;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * One icon row on the onboarding privacy step: a drawn icon tile,
 * a bold title, and a plain-words body line under it. Static
 * factory only; the onboarding activity owns the words, and the
 * words must stay true to what the app actually does.
 */
public final class PrivacyRow {
    private PrivacyRow() {}

    public static View row(Context ctx, int iconRes, String title, String body) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rowLp.setMargins(0, UiTheme.dp(ctx, 14), 0, UiTheme.dp(ctx, 14));
        row.setLayoutParams(rowLp);

        ImageView icon = new ImageView(ctx);
        icon.setImageResource(iconRes);
        int tile = UiTheme.dp(ctx, UiTheme.TILE_ICON);
        LinearLayout.LayoutParams iconLp = new LinearLayout.LayoutParams(tile, tile);
        iconLp.setMargins(0, 0, UiTheme.dp(ctx, 14), 0);
        icon.setLayoutParams(iconLp);
        row.addView(icon);

        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        t.setText(title);
        col.addView(t);
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
        b.setText(body);
        col.addView(b);
        row.addView(col);
        return row;
    }
}

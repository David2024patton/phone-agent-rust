package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.R;
import net.itak.phoneagent.UiTheme;

/**
 * Named colors, sizes, and small shared shape helpers for the
 * chat run primitives in this package. Run specific values live
 * here as constants; everything else defers to UiTheme so the
 * run shapes follow the app palette. No raw colors or sizes in
 * the component files.
 */
public final class RunUi {
    private RunUi() {}

    // Card and preview surfaces. The approval preview box is a
    // literal white inset, as in the reference captures, so its
    // text colors are dark on purpose.
    public static final int COLOR_CARD = 0xFF242A33;
    public static final int COLOR_PREVIEW_BG = 0xFFFFFFFF;
    public static final int COLOR_PREVIEW_TEXT = 0xFF20242B;
    public static final int COLOR_PREVIEW_MUTED = 0xFF6B7280;
    public static final int COLOR_DIFF_BG = 0xFFDFF3E2;
    public static final int COLOR_DIFF_MARK = 0xFF1E7D32;
    // Shield blob: a dark pink tint ground with a pale pink glyph.
    public static final int COLOR_BLOB_BG = 0xFF4A2E3B;
    public static final int COLOR_BLOB_GLYPH = 0xFFF0B8C6;
    // Approval buttons: light lavender pill for the middle grant,
    // the app primary slate for the filled Allow pill.
    public static final int COLOR_PILL_LIGHT_BG = 0xFFE4E7F0;
    public static final int COLOR_PILL_LIGHT_TEXT = 0xFF20242B;
    public static final int COLOR_ALLOW_BG = UiTheme.COLOR_PRIMARY;
    // Icon circles and tiles.
    public static final int COLOR_CIRCLE_GREY = UiTheme.COLOR_SELECT_SLATE;
    public static final int COLOR_CIRCLE_BLUE_BG = 0xFF2C4A73;
    public static final int COLOR_TILE_BG = UiTheme.COLOR_SELECT_SLATE;
    public static final int COLOR_GLYPH_ON_TINT = UiTheme.COLOR_TEXT;
    // Segmented work bar.
    public static final int COLOR_SEG_DONE = 0xFF35B558;
    public static final int COLOR_SEG_TODO = UiTheme.COLOR_EDGE;
    /** A failed step's segment and marks (0.36.144): the
     *  failure color, used in place on the step bar and the
     *  summary's failure count. */
    public static final int COLOR_SEG_FAILED = 0xFFE5534B;

    // Sizes, in dp.
    public static final int BLOB_DP = 40;
    public static final int GLYPH_DP = 22;
    public static final int CHEV_DP = 20;
    public static final int TILE_RADIUS_DP = 10;
    public static final int PREVIEW_RADIUS_DP = 12;
    public static final int DIFF_RADIUS_DP = 6;
    public static final int PREVIEW_PAD_DP = 10;
    public static final int DIFF_PAD_H_DP = 6;
    public static final int DIFF_PAD_V_DP = 4;
    public static final int DIFF_CELL_GAP_DP = 10;
    public static final int BTN_PAD_H_DP = 16;
    public static final int BTN_PAD_V_DP = 8;
    public static final int SEG_H_DP = 6;
    public static final int SEG_GAP_DP = 6;
    public static final int ROW_PAD_V_DP = 4;

    /** A vertical grey rounded card, the run primitive ground. */
    public static LinearLayout card(Context ctx) {
        LinearLayout card = new LinearLayout(ctx);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(ctx, COLOR_CARD, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(ctx, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        return card;
    }

    /** A circle of BLOB_DP holding one centered glyph view. */
    public static FrameLayout circle(Context ctx, int bgColor, View glyph) {
        FrameLayout circle = new FrameLayout(ctx);
        int s = UiTheme.dp(ctx, BLOB_DP);
        circle.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        circle.setBackground(UiTheme.pill(ctx, bgColor));
        FrameLayout.LayoutParams glp = new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.WRAP_CONTENT,
            FrameLayout.LayoutParams.WRAP_CONTENT);
        glp.gravity = Gravity.CENTER;
        glyph.setLayoutParams(glp);
        circle.addView(glyph);
        return circle;
    }

    /** The expand chevron shared by the row and card primitives. */
    public static ImageView chevron(Context ctx) {
        ImageView iv = UiTheme.iconView(ctx, R.drawable.ic_chev_down,
            CHEV_DP, UiTheme.COLOR_MUTED);
        iv.setContentDescription("Expand");
        return iv;
    }

    /** A rounded pill label with the given ground and text color. */
    public static TextView pillLabel(Context ctx, String label, int bgColor,
                                     int textColor, boolean bold) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_SMALL, textColor, bold);
        t.setText(label);
        t.setBackground(UiTheme.pill(ctx, bgColor));
        int h = UiTheme.dp(ctx, BTN_PAD_H_DP);
        int v = UiTheme.dp(ctx, BTN_PAD_V_DP);
        t.setPadding(h, v, h, v);
        return t;
    }

    /** A weighted spacer that pushes trailing content right. */
    public static View spacer(Context ctx) {
        View v = new View(ctx);
        v.setLayoutParams(new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        return v;
    }

    /** Layout params with a top margin of one standard gap. */
    public static LinearLayout.LayoutParams belowGap(Context ctx) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(ctx, UiTheme.GAP);
        return lp;
    }
}

package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * All colors, sizes, and shapes for the AlphaAide face live here
 * as named constants. No other UI file carries a raw color or a
 * raw size: change the look here and the whole app follows.
 */
public final class UiTheme {
    private UiTheme() {}

    // Palette: dark slate, one blue accent, AlphaFlux family feel.
    public static final int COLOR_BG = 0xFF0E1116;
    public static final int COLOR_SURFACE = 0xFF1A1F27;
    public static final int COLOR_EDGE = 0xFF2B323C;
    public static final int COLOR_ACCENT = 0xFF3B82F6;
    public static final int COLOR_USER_BUBBLE = 0xFF2563EB;
    public static final int COLOR_TEXT = 0xFFF2F4F7;
    public static final int COLOR_MUTED = 0xFF9AA4B0;
    public static final int COLOR_ON_ACCENT = 0xFFFFFFFF;
    // Onboarding gradient ground and the Recommended badge.
    public static final int COLOR_GRAD_TOP = 0xFF182635;
    public static final int COLOR_GRAD_BOTTOM = 0xFF0E1116;
    public static final int COLOR_BADGE_BG = 0xFF27354D;
    public static final int COLOR_BADGE_TEXT = 0xFF9CC2FF;
    public static final int COLOR_SEG_SELECTED = 0xFF404A5E;
    public static final int COLOR_PRIMARY = 0xFF2A4A7F;
    // Drawer scrim over the home surface, and the muted blue of
    // the scalloped blob tiles (Tools card, workspace groups).
    public static final int COLOR_SCRIM = 0x66000000;
    public static final int COLOR_TILE_BLOB = 0xFF31435F;
    // Warning callouts and the solid blue icon tiles.
    public static final int COLOR_WARNING = 0xFFF59E0B;
    public static final int COLOR_WARNING_BG = 0xFF3A2B10;
    public static final int COLOR_TILE_BG = 0xFF2563EB;
    // Sheet family colors, pixel-sampled from the reference dark
    // captures (drift 07 entries C2, C9, C23, B3): the near-black
    // sheet ground, the muted slate used for a selected tab and
    // the current model card, and the pale red of the Full auto
    // bolt. (The disabled footer button fill went with the
    // picker's footer in 0.36.13; nothing else used it.)
    public static final int COLOR_SHEET_BG = 0xFF121316;
    public static final int COLOR_SELECT_SLATE = 0xFF3F4759;
    public static final int COLOR_PALE_RED = 0xFFF2B8B5;
    // Context breakdown dots (drift 01 entry 10), in row order:
    // Messages, Tool definitions, System Prompt, Meta Context,
    // Free space.
    public static final int COLOR_DOT_MESSAGES = 0xFF2563EB;
    public static final int COLOR_DOT_TOOLS = 0xFFA78BFA;
    public static final int COLOR_DOT_SYSTEM = 0xFF64748B;
    public static final int COLOR_DOT_META = 0xFF6B7280;
    public static final int COLOR_DOT_FREE = 0xFFD1D5DB;
    // The logo colors: the two ends of the lit edge on David's
    // triangular 83 emblem, green on the left running to blue on
    // the right. Sampled from the settled frame of his supplied
    // emblem artwork (the brightest saturated pixels in each edge
    // band), not invented: green #5EB3A0, blue #3B85B3. The
    // update download card's border and progress fill run this
    // gradient (David's order, 2026-12-24).
    public static final int COLOR_LOGO_GREEN = 0xFF5EB3A0;
    public static final int COLOR_LOGO_BLUE = 0xFF3B85B3;

    // Sizes, in dp (text sizes in sp).
    public static final int PAD_ROOT = 16;
    public static final int PAD_CARD = 14;
    public static final int GAP = 10;
    // The widest the top bar model pill may grow: the pill fits
    // its label and stops here, so a long model name ellipsizes
    // instead of pushing the bar's buttons off the screen.
    public static final int MODEL_PILL_MAX_W = 240;
    public static final int RADIUS_CARD = 16;
    public static final int RADIUS_BUBBLE = 18;
    public static final int RADIUS_INPUT = 24;
    public static final int BUBBLE_INSET = 56;
    public static final int TILE_ICON = 56;
    public static final int STEP_BAR_W = 40;
    public static final int STEP_BAR_H = 4;
    public static final int STEP_BAR_GAP = 8;
    public static final int MENU_BTN = 40;
    public static final int RADIUS_SHEET = 28;
    public static final int ICON_BTN = 44;
    // Home drawer: width, rounded right corners, slide timing.
    // The radius matches the harness drawer sheet shape
    // (Material DrawerDefaults: 16 dp end corners).
    public static final int DRAWER_W = 360;
    public static final int DRAWER_RADIUS = 16;
    public static final int DRAWER_ANIM_MS = 240;
    public static final int ICON_TILE = 40;
    public static final int ICON_GLYPH = 22;
    // List row marks (0.36.137): the square tile at a Pros
    // or Crews row's left, its glyph, and its corner radius.
    public static final int LIST_MARK = 44;
    public static final int LIST_MARK_GLYPH = 22;
    public static final int LIST_MARK_RADIUS = 14;
    public static final int ROW_PAD_V = 12;
    public static final float TEXT_TITLE = 20f;
    public static final float TEXT_SHEET_TITLE = 17f;
    public static final float TEXT_BODY = 16f;
    public static final float TEXT_SMALL = 13f;
    public static final float TEXT_CHIP = 12f;
    public static final float TEXT_HEADLINE = 30f;
    public static final float TEXT_NOTE = 14f;
    public static final float TEXT_GLYPH = 18f;

    public static int dp(Context ctx, int value) {
        return (int) (value * ctx.getResources().getDisplayMetrics().density + 0.5f);
    }

    public static GradientDrawable rounded(Context ctx, int color, int radiusDp) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(ctx, radiusDp));
        return d;
    }

    public static GradientDrawable roundedEdge(Context ctx, int color, int edge,
                                                 int radiusDp, boolean accentEdge) {
        GradientDrawable d = rounded(ctx, color, radiusDp);
        d.setStroke(dp(ctx, 1), accentEdge ? COLOR_ACCENT : edge);
        return d;
    }

    public static GradientDrawable pill(Context ctx, int color) {
        return rounded(ctx, color, 999);
    }

    /** A surface rounded on its right corners only: the drawer ground. */
    public static GradientDrawable rightRounded(Context ctx, int color, int radiusDp) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        float r = dp(ctx, radiusDp);
        d.setCornerRadii(new float[]{0, 0, r, r, r, r, 0, 0});
        return d;
    }

    /** Vertical gradient ground for the onboarding pages. */
    public static GradientDrawable gradientBg() {
        return new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
            new int[]{COLOR_GRAD_TOP, COLOR_GRAD_BOTTOM});
    }

    /** Small pill badge, e.g. the Recommended tag on a tier card. */
    public static TextView badge(Context ctx, String label) {
        TextView t = text(ctx, TEXT_CHIP, COLOR_BADGE_TEXT, true);
        t.setBackground(pill(ctx, COLOR_BADGE_BG));
        int h = dp(ctx, 10);
        int v = dp(ctx, 4);
        t.setPadding(h, v, h, v);
        return t;
    }

    public static TextView text(Context ctx, float sizeSp, int color, boolean bold) {
        TextView t = new TextView(ctx);
        t.setTextSize(sizeSp);
        t.setTextColor(color);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        return t;
    }

    public static Button primaryButton(Context ctx, String label) {
        Button b = new Button(ctx);
        b.setText(label);
        b.setTextSize(TEXT_BODY);
        b.setTextColor(COLOR_ON_ACCENT);
        b.setAllCaps(false);
        b.setBackground(pill(ctx, COLOR_ACCENT));
        return b;
    }

    /** A generated line icon, tinted, in a square of the given dp. */
    public static ImageView iconView(Context ctx, int resId, int sizeDp, int tint) {
        ImageView iv = new ImageView(ctx);
        iv.setImageResource(resId);
        iv.setColorFilter(tint);
        int s = dp(ctx, sizeDp);
        iv.setLayoutParams(new ViewGroup.LayoutParams(s, s));
        iv.setPadding(0, 0, 0, 0);
        return iv;
    }

    /** One segment of a segmented control: filled pill when selected. */
    public static TextView segButton(Context ctx, String label, boolean selected) {
        TextView t = text(ctx, TEXT_SMALL,
            selected ? COLOR_ON_ACCENT : COLOR_MUTED, selected);
        t.setText(label);
        if (selected) t.setBackground(pill(ctx, COLOR_SELECT_SLATE));
        t.setGravity(Gravity.CENTER);
        int h = dp(ctx, 14);
        int v = dp(ctx, 8);
        t.setPadding(h, v, h, v);
        return t;
    }

    /** A vertical card surface for one settings or list row group. */
    public static LinearLayout rowCard(Context ctx) {
        LinearLayout card = new LinearLayout(ctx);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(rounded(ctx, COLOR_SURFACE, RADIUS_CARD));
        int p = dp(ctx, PAD_CARD);
        card.setPadding(p, p, p, p);
        return card;
    }

    public static Button secondaryButton(Context ctx, String label) {
        Button b = new Button(ctx);
        b.setText(label);
        b.setTextSize(TEXT_BODY);
        b.setTextColor(COLOR_TEXT);
        b.setAllCaps(false);
        b.setBackground(roundedEdge(ctx, COLOR_SURFACE, COLOR_EDGE, RADIUS_CARD, false));
        return b;
    }
}

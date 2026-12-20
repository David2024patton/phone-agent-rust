package net.itak.phoneagent;

import android.content.Context;
import android.graphics.drawable.GradientDrawable;

/**
 * Named colors and shapes for the Settings face only. The
 * reference settings captures (22 to 26) are a light theme, so
 * they supplied this screen's structure, text, and ordering.
 * The colors follow the app's dark face instead: the dark
 * capture set and David's phone run the harness dark, and the
 * rest of AlphaAide is dark. Grouped row blocks, section
 * headers, and per-section blue or pink icon tiles mirror the
 * reference layout in dark values. These values live here,
 * named, so the settings screen can be re-skinned in one
 * place without touching the shared UiTheme palette.
 */
public final class SettingsPalette {
    private SettingsPalette() {}

    public static final int COLOR_BG = 0xFF0E1116;
    public static final int COLOR_GROUP = 0xFF1A1F27;
    public static final int COLOR_TEXT = 0xFFF2F4F7;
    public static final int COLOR_MUTED = 0xFF9AA4B0;
    public static final int COLOR_HEADER = 0xFF9CC2FF;
    public static final int COLOR_GUIDE_FILL = 0xFF27354D;
    public static final int COLOR_GUIDE_TILE = 0xFF10182B;
    public static final int COLOR_TILE_BLUE = 0xFF27354D;
    public static final int COLOR_TILE_PINK = 0xFF4A2C3A;
    public static final int COLOR_TILE_GLYPH = 0xFFF2F4F7;
    public static final int COLOR_SEARCH_FILL = 0xFF1A1F27;

    public static final int GUIDE_RADIUS = 24;
    public static final int GUIDE_TILE_SIZE = 44;
    public static final int GUIDE_TILE_RADIUS = 12;
    public static final int GROUP_RADIUS = 20;
    public static final int GROUP_PAD = 6;

    /**
     * An irregular blob tile: each corner gets a different
     * radius, so the tile reads as a soft wavy shape rather
     * than a rounded rectangle, matching the reference tiles.
     */
    public static GradientDrawable blob(Context ctx, int color) {
        GradientDrawable d = new GradientDrawable();
        d.setShape(GradientDrawable.RECTANGLE);
        d.setColor(color);
        float big = UiTheme.dp(ctx, 16);
        float small = UiTheme.dp(ctx, 7);
        d.setCornerRadii(new float[]{
            big, big, small, small,
            big, big, small, small});
        return d;
    }
}

package net.itak.phoneagent;

import android.graphics.drawable.Drawable;

/**
 * Named colors and shapes for the Settings face only. The
 * reference settings captures (22 to 26) are a light theme, so
 * they supplied this screen's structure, text, and ordering.
 * The colors follow the app's dark face instead: the dark
 * capture set and David's phone run the harness dark, and the
 * rest of Alpha83 is dark. Since 0.36.149 the menu follows
 * the Gemini app's settings shape: one rounded card per
 * section under a muted heading, plain drawn icons at the
 * left of each row, hairline separators between rows, and
 * the row's control (switch, current value, chevron) at the
 * right. The pale tile fills stay for the sign-in list,
 * which still draws blob tiles. These values live here,
 * named, so the settings screen can be re-skinned in one
 * place without touching the shared UiTheme palette.
 */
public final class SettingsPalette {
    private SettingsPalette() {}

    public static final int COLOR_BG = 0xFF0E1116;
    public static final int COLOR_GROUP = 0xFF1A1F27;
    public static final int COLOR_TEXT = 0xFFF2F4F7;
    public static final int COLOR_MUTED = 0xFF9AA4B0;
    public static final int COLOR_HAIRLINE = 0xFF2A313B;
    public static final int COLOR_GUIDE_FILL = 0xFF27354D;
    public static final int COLOR_GUIDE_TILE = 0xFF10182B;
    public static final int COLOR_TILE_BLUE = 0xFFDCE9F7;
    public static final int COLOR_TILE_PINK = 0xFFF6DCE1;
    public static final int COLOR_TILE_GLYPH = 0xFF16233B;
    public static final int COLOR_SEARCH_FILL = 0xFF1A1F27;

    public static final int GUIDE_RADIUS = 24;
    public static final int GUIDE_TILE_SIZE = 44;
    public static final int GUIDE_TILE_RADIUS = 12;
    public static final int GROUP_RADIUS = 20;
    public static final int GROUP_PAD = 6;

    // The Gemini-shaped menu's rhythm (0.36.149): the muted
    // section heading sits this far above its card and this
    // far below the previous card, and each hairline inside
    // a card starts under the row labels, at the card's row
    // padding plus the icon plus the icon gap (UiTheme
    // PAD_CARD + ICON_GLYPH + GAP = 14 + 22 + 10).
    public static final int SECTION_HEAD_TOP = 20;
    public static final int SECTION_HEAD_BOTTOM = 8;
    public static final int HAIRLINE_LEFT = 46;

    // Blob tile shape, drawn by BlobDrawable: the number of
    // anchors around the outline, and each anchor's radius as
    // a fraction of the tile half size, from BLOB_WAVE_MIN up
    // to BLOB_WAVE_MIN + BLOB_WAVE_SPAN (at most 1, so the
    // wave never spills outside the tile's bounds).
    public static final int BLOB_ANCHORS = 8;
    public static final float BLOB_WAVE_MIN = 0.88f;
    public static final float BLOB_WAVE_SPAN = 0.12f;

    /**
     * One row's blob tile in its section color. The seed is
     * the row's own stable value (SettingsActivity passes the
     * row title hash), so the tile keeps the same shape every
     * time the list rebuilds, including while searching.
     */
    public static Drawable blob(int color, int seed) {
        return new BlobDrawable(color, seed);
    }
}

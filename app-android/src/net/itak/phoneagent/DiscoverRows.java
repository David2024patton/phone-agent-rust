package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The Discover surface's rows (0.36.150), in the app's
 * list language (ListRows): one rounded surface row per
 * entry, a mark tile at the left, a name and one-line
 * description column, and at the right the row's state:
 * a plus box when the entry can be added, the state
 * word when it is already connected or installed, or
 * an overflow box on the Installed sections where the
 * management actions live.
 *
 * The tile carries the service's real brand mark where
 * the tree holds one (the forge logos), a drawn letter
 * tile in the app's icon language where it does not,
 * and a glyph tile for the built-in doors (MCP, Telegram)
 * and for skills (the document tile). No image is ever
 * fetched at runtime.
 */
public final class DiscoverRows {
    private DiscoverRows() {}

    /** Row callbacks, one per right-end affordance. */
    public interface Listener {
        void onRowTap(DiscoverCatalog.Entry entry);
        void onPlus(DiscoverCatalog.Entry entry);
        void onOverflow(DiscoverCatalog.Entry entry);
    }

    /** One catalog row. withOverflow swaps the state
     *  word for the overflow box (the Installed
     *  sections); the state word still shows on the
     *  row's meta line there when it says something the
     *  name does not. */
    public static LinearLayout row(final Context ctx,
                                   final DiscoverCatalog.Entry e,
                                   DiscoverState.ForgeRoutes routes,
                                   boolean withOverflow,
                                   final Listener listener) {
        LinearLayout row = ListRows.rowShell(ctx);
        row.addView(tile(ctx, e, routes));

        TextView badge = null;
        if (e.badge != null && !e.badge.isEmpty()) {
            badge = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_WARNING, true);
            badge.setText(e.badge);
            badge.setBackground(UiTheme.rounded(ctx,
                UiTheme.COLOR_WARNING_BG, UiTheme.RADIUS_CARD));
            int hp = UiTheme.dp(ctx, 8);
            int vp = UiTheme.dp(ctx, 2);
            badge.setPadding(hp, vp, hp, vp);
        }
        String meta = "";
        if (e.kind == DiscoverCatalog.KIND_SKILL && !e.enabled) {
            meta = DiscoverConfig.STATE_OFF;
        }
        row.addView(ListRows.textColumn(ctx, e.name, badge,
            e.description, meta, ""));

        if (withOverflow) {
            row.addView(ListRows.overflowBox(ctx,
                e.name + " options",
                v -> { if (listener != null) listener.onOverflow(e); }));
        } else if (e.state == DiscoverCatalog.STATE_ADD) {
            row.addView(plusBox(ctx, e, listener));
        } else if (e.stateWord != null && !e.stateWord.isEmpty()) {
            row.addView(stateWord(ctx, e.stateWord));
        }
        row.setOnClickListener(v -> {
            if (listener != null) listener.onRowTap(e);
        });
        return row;
    }

    /** The plus box: a rounded surface square carrying
     *  the plus glyph, the add action for one entry. */
    private static LinearLayout plusBox(final Context ctx,
                                        final DiscoverCatalog.Entry e,
                                        final Listener listener) {
        LinearLayout box = new LinearLayout(ctx);
        box.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.MENU_BTN);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        box.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        box.setContentDescription("Add " + e.name);
        box.addView(UiTheme.iconView(ctx, R.drawable.ic_plus,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        box.setOnClickListener(v -> {
            if (listener != null) listener.onPlus(e);
        });
        return box;
    }

    /** The state word as a small pill in the badge
     *  colors: Connected, Active, Installed, Built-in. */
    private static TextView stateWord(Context ctx, String word) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, true);
        t.setText(word);
        t.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_BADGE_BG,
            UiTheme.RADIUS_CARD));
        int hp = UiTheme.dp(ctx, 10);
        int vp = UiTheme.dp(ctx, 4);
        t.setPadding(hp, vp, hp, vp);
        return t;
    }

    /** The entry's mark tile, by logo key. */
    public static View tile(Context ctx, DiscoverCatalog.Entry e,
                            DiscoverState.ForgeRoutes routes) {
        String key = e.logoKey == null ? "" : e.logoKey;
        if (key.startsWith("logo:")) {
            String name = key.substring("logo:".length());
            Integer res = routes == null ? null : routes.iconByName.get(name);
            if (res != null) {
                LinearLayout tile = new LinearLayout(ctx);
                tile.setGravity(Gravity.CENTER);
                int s = UiTheme.dp(ctx, UiTheme.LIST_MARK);
                LinearLayout.LayoutParams lp =
                    new LinearLayout.LayoutParams(s, s);
                lp.rightMargin = UiTheme.dp(ctx, UiTheme.GAP);
                tile.setLayoutParams(lp);
                tile.setBackground(UiTheme.rounded(ctx,
                    UiTheme.COLOR_TILE_BLOB, UiTheme.LIST_MARK_RADIUS));
                ImageView iv = new ImageView(ctx);
                iv.setImageResource(res);
                int g = UiTheme.dp(ctx, 26);
                iv.setLayoutParams(new LinearLayout.LayoutParams(g, g));
                tile.addView(iv);
                return tile;
            }
        }
        if (key.startsWith("icon:")) {
            String name = key.substring("icon:".length());
            int res = R.drawable.ic_file;
            if ("router".equals(name)) res = R.drawable.ic_router;
            else if ("plane".equals(name)) res = R.drawable.ic_plane;
            return ListRows.markTile(ctx, res);
        }
        String initials = key.startsWith("letter:")
            ? key.substring("letter:".length()) : "?";
        LinearLayout tile = new LinearLayout(ctx);
        tile.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.LIST_MARK);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(s, s);
        lp.rightMargin = UiTheme.dp(ctx, UiTheme.GAP);
        tile.setLayoutParams(lp);
        tile.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_TILE_BLOB,
            UiTheme.LIST_MARK_RADIUS));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        t.setText(initials);
        tile.addView(t);
        return tile;
    }

    /** A muted section heading ("Installed (3)", "All
     *  (10)", a category label), Gemini's shape in the
     *  app's type. */
    public static TextView sectionHeading(Context ctx, String label) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        return t;
    }

    /** A tappable category heading: the muted label and
     *  a chevron at the right, opening the category's
     *  full list page. */
    public static LinearLayout categoryHeading(final Context ctx,
                                               String label,
                                               View.OnClickListener onClick) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        t.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(t);
        row.addView(UiTheme.iconView(ctx, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(onClick);
        row.setContentDescription(label + ", open the full list");
        return row;
    }
}

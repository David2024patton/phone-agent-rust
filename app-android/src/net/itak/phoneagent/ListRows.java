package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The shared list face for the Pros and Crews screens
 * (0.36.137): a screen header with a compact add action,
 * and list rows in the home screens' own language, the
 * shape HomeRows.chatRow set for the chat lists. One
 * rounded surface row per item: a drawn mark tile at the
 * left, a text column (a bold name line, a description
 * line, a small muted meta line), and a compact overflow
 * box at the right. The row itself carries the primary
 * action; the overflow carries the rest.
 *
 * Why this file exists: the Pros and Crews surfaces were
 * built as stacks of full-width buttons and oversized
 * cards, each card carrying its own pair of big buttons,
 * a shape nothing else in the app uses. David called
 * the look AI slop (2026-12-31). These builders give
 * both screens the home screens' row shape instead,
 * with every size and color from UiTheme.
 *
 * The words a row says are composed by ListRowText,
 * the pure half, pinned by ListRowsTest; this class is
 * the drawn half only.
 */
public final class ListRows {
    private ListRows() {}

    // ---- Drawn marks ----

    /**
     * The avatar key to icon mapping, the same table the
     * home surface uses for a Pal's starter cards and hero
     * mark, and the original's agentIcon table before it:
     * study a book, write a compose glyph, research a
     * search chart, idea a bolt, travel a plane, and the
     * default spark a star.
     */
    public static int avatarIcon(String avatar) {
        if ("study".equals(avatar)) return R.drawable.ic_book;
        if ("write".equals(avatar)) return R.drawable.ic_compose;
        if ("research".equals(avatar)) return R.drawable.ic_chart_search;
        if ("idea".equals(avatar)) return R.drawable.ic_bolt;
        if ("travel".equals(avatar)) return R.drawable.ic_plane;
        return R.drawable.ic_star;
    }

    /** A drawn mark tile: a rounded square in the home
     *  tiles' muted blue, carrying one glyph of the app's
     *  one icon set. */
    public static LinearLayout markTile(Context ctx, int iconRes) {
        LinearLayout tile = new LinearLayout(ctx);
        tile.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.LIST_MARK);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(s, s);
        lp.rightMargin = UiTheme.dp(ctx, UiTheme.GAP);
        tile.setLayoutParams(lp);
        tile.setBackground(UiTheme.rounded(ctx,
            UiTheme.COLOR_TILE_BLOB, UiTheme.LIST_MARK_RADIUS));
        tile.addView(UiTheme.iconView(ctx, iconRes,
            UiTheme.LIST_MARK_GLYPH, UiTheme.COLOR_TEXT));
        return tile;
    }

    // ---- Header ----

    /**
     * A screen header in the modules' shape: the BackBar
     * (back box and title) with a compact add box at its
     * right end, a plus glyph in a rounded surface box,
     * in place of a full-width New button. A null listener
     * leaves the box out entirely; a disabled add keeps
     * the box but muted and inert, the header form of the
     * old disabled New Pro button at the library cap.
     */
    public static LinearLayout header(final Activity act, String title,
                                      String addDescription,
                                      boolean addEnabled,
                                      View.OnClickListener onAdd) {
        LinearLayout bar = BackBar.build(act, title, UiTheme.COLOR_TEXT);
        if (onAdd == null) return bar;
        View spacer = new View(act);
        spacer.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        bar.addView(spacer);
        LinearLayout add = new LinearLayout(act);
        add.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(act, UiTheme.MENU_BTN);
        add.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        add.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        add.setContentDescription(addDescription);
        add.addView(UiTheme.iconView(act, R.drawable.ic_plus,
            UiTheme.ICON_GLYPH,
            addEnabled ? UiTheme.COLOR_TEXT : UiTheme.COLOR_MUTED));
        if (addEnabled) add.setOnClickListener(onAdd);
        bar.addView(add);
        return bar;
    }

    // ---- Row pieces ----

    /** The row shell itself: a horizontal rounded surface
     *  row with the home rows' padding, vertically centered. */
    public static LinearLayout rowShell(Context ctx) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int padH = UiTheme.dp(ctx, UiTheme.PAD_CARD);
        int padV = UiTheme.dp(ctx, UiTheme.ROW_PAD_V);
        row.setPadding(padH, padV, padH, padV);
        return row;
    }

    /** The row's text column: a name line (with an optional
     *  badge at its right), a description line when the text
     *  is non-empty, then the small muted meta line, then a
     *  note line when one was composed. */
    public static LinearLayout textColumn(Context ctx, String name,
                                          TextView badgeOrNull,
                                          String description,
                                          String meta,
                                          String note) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        LinearLayout nameRow = new LinearLayout(ctx);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        nameRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView nameView = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        nameView.setText(name);
        nameView.setMaxLines(1);
        nameView.setEllipsize(TextUtils.TruncateAt.END);
        nameRow.addView(nameView);
        if (badgeOrNull != null) {
            LinearLayout.LayoutParams blp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            blp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
            badgeOrNull.setLayoutParams(blp);
            nameRow.addView(badgeOrNull);
        }
        col.addView(nameRow);

        if (description != null && !description.isEmpty()) {
            TextView desc = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            desc.setText(description);
            desc.setMaxLines(2);
            desc.setEllipsize(TextUtils.TruncateAt.END);
            col.addView(desc);
        }
        if (meta != null && !meta.isEmpty()) {
            TextView metaView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            metaView.setText(meta);
            metaView.setMaxLines(1);
            metaView.setEllipsize(TextUtils.TruncateAt.END);
            col.addView(metaView);
        }
        if (note != null && !note.isEmpty()) {
            TextView noteView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            noteView.setText(note);
            col.addView(noteView);
        }
        return col;
    }

    /** The compact overflow box at a row's right end, the
     *  home chat rows' shape: a 40 dp box carrying the
     *  horizontal dots glyph. */
    public static LinearLayout overflowBox(Context ctx,
                                           String description,
                                           View.OnClickListener onClick) {
        LinearLayout box = new LinearLayout(ctx);
        box.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.MENU_BTN);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        box.setContentDescription(description);
        box.addView(UiTheme.iconView(ctx, R.drawable.ic_dots_h,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        box.setOnClickListener(onClick);
        return box;
    }

    /** A quiet full-width door row: a glyph, a label, and a
     *  right chevron on the row surface, the shape the home
     *  screens' doors use, for a secondary action that is
     *  not a list item (Propose a new Pro on the Pros screen). */
    public static LinearLayout doorRow(Context ctx, int iconRes,
                                       String label,
                                       View.OnClickListener onClick) {
        LinearLayout row = rowShell(ctx);
        ImageView icon = UiTheme.iconView(ctx, iconRes,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(ctx, UiTheme.ICON_GLYPH),
            UiTheme.dp(ctx, UiTheme.ICON_GLYPH));
        ilp.rightMargin = UiTheme.dp(ctx, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label);
        t.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(t);
        row.addView(UiTheme.iconView(ctx, R.drawable.ic_chev_right,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        row.setOnClickListener(onClick);
        return row;
    }
}

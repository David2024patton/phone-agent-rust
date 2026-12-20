package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Locale;

/**
 * The row builders for the home screen: segmented control halves,
 * chat list rows with search matching and the delete confirm, the
 * Projects and Tools cards, and the bottom door buttons. Kept out
 * of HomeActivity so that file stays the launcher and lifecycle
 * only. All colors and sizes come from UiTheme.
 */
public final class HomeRows {
    private HomeRows() {}

    private static final int SEG_ICON = 18;
    private static final int ROW_ICON = 20;
    private static final int TILE_RADIUS = 10;
    private static final int DOOR_H = 52;

    public interface ChatListener {
        void onOpen(ChatStore.ThreadData thread);
        void onDeleted(ChatStore.ThreadData thread);
    }

    public static LinearLayout segContainer(Context ctx) {
        LinearLayout seg = new LinearLayout(ctx);
        seg.setOrientation(LinearLayout.HORIZONTAL);
        seg.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SURFACE));
        int p = UiTheme.dp(ctx, 4);
        seg.setPadding(p, p, p, p);
        return seg;
    }

    // One half of a segmented control: icon plus label in a row,
    // the selected half filled with the user bubble color.
    public static LinearLayout segHalf(Context ctx, int iconRes, String label,
                                       boolean selected, View.OnClickListener onClick) {
        LinearLayout half = new LinearLayout(ctx);
        half.setOrientation(LinearLayout.HORIZONTAL);
        half.setGravity(Gravity.CENTER);
        if (selected) half.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_USER_BUBBLE));
        int v = UiTheme.dp(ctx, 8);
        half.setPadding(0, v, 0, v);
        half.setLayoutParams(new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        half.addView(UiTheme.iconView(ctx, iconRes, SEG_ICON,
            selected ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            selected ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_MUTED, selected);
        t.setText(label);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(ctx, 6);
        t.setLayoutParams(tlp);
        half.addView(t);
        half.setOnClickListener(onClick);
        return half;
    }

    private static boolean matches(Context ctx, ChatStore.ThreadData t, String q) {
        if (q.isEmpty()) return true;
        String needle = q.toLowerCase(Locale.US);
        if (t.title != null && t.title.toLowerCase(Locale.US).contains(needle)) return true;
        if (t.lastText != null && t.lastText.toLowerCase(Locale.US).contains(needle)) return true;
        if (q.length() >= 2) {
            ChatStore.ThreadData full = ChatStore.load(ctx, t.id);
            if (full != null) {
                for (ChatStore.Msg m : full.messages) {
                    if (m.text != null && m.text.toLowerCase(Locale.US).contains(needle)) return true;
                }
            }
        }
        return false;
    }

    public static LinearLayout chatList(final Activity act, String query,
                                        final ChatListener listener) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        String q = query == null ? "" : query.trim();
        int shown = 0;
        for (ChatStore.ThreadData t : ChatStore.list(act)) {
            if (!matches(act, t, q)) continue;
            shown++;
            LinearLayout card = chatRow(act, t, listener);
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            if (shown > 1) clp.topMargin = UiTheme.dp(act, UiTheme.GAP);
            card.setLayoutParams(clp);
            col.addView(card);
        }
        if (shown == 0) {
            TextView empty = UiTheme.text(act, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            empty.setGravity(Gravity.CENTER);
            empty.setText(q.isEmpty() ? "No chats yet. Start one with New chat."
                : "No chats match your search.");
            LinearLayout.LayoutParams elp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            elp.topMargin = UiTheme.dp(act, UiTheme.GAP);
            empty.setLayoutParams(elp);
            col.addView(empty);
        }
        return col;
    }

    private static LinearLayout chatRow(Activity act, final ChatStore.ThreadData t,
                                        final ChatListener listener) {
        LinearLayout card = UiTheme.rowCard(act);
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        title.setText(t.title == null || t.title.isEmpty() ? ChatStore.DEFAULT_TITLE : t.title);
        title.setMaxLines(1);
        title.setEllipsize(TextUtils.TruncateAt.END);
        col.addView(title);
        TextView preview = UiTheme.text(act, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        preview.setText(t.lastText == null ? "" : t.lastText);
        preview.setMaxLines(1);
        preview.setEllipsize(TextUtils.TruncateAt.END);
        col.addView(preview);
        row.addView(col);
        TextView time = UiTheme.text(act, UiTheme.TEXT_CHIP, UiTheme.COLOR_MUTED, false);
        time.setText(timeLabel(t.updatedMs));
        row.addView(time);
        card.addView(row);
        card.setOnClickListener(v -> listener.onOpen(t));
        card.setOnLongClickListener(v -> {
            confirmDelete(act, t, listener);
            return true;
        });
        return card;
    }

    private static void confirmDelete(final Activity act, final ChatStore.ThreadData t,
                                      final ChatListener listener) {
        new AlertDialog.Builder(act)
            .setTitle("Delete this chat?")
            .setMessage(t.title == null ? "" : t.title)
            .setPositiveButton("Delete", (d, w) -> {
                ChatStore.delete(act, t.id);
                Core.nativeDiag("thread deleted: " + t.id);
                listener.onDeleted(t);
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private static String timeLabel(long ms) {
        Calendar then = Calendar.getInstance();
        then.setTimeInMillis(ms);
        Calendar now = Calendar.getInstance();
        boolean today = then.get(Calendar.YEAR) == now.get(Calendar.YEAR)
            && then.get(Calendar.DAY_OF_YEAR) == now.get(Calendar.DAY_OF_YEAR);
        return new SimpleDateFormat(today ? "h:mm a" : "MMM d", Locale.US).format(then.getTime());
    }

    // A rounded tile with a white glyph, shared by the cards below.
    private static LinearLayout iconTile(Context ctx, int iconRes) {
        LinearLayout tile = new LinearLayout(ctx);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_TILE_BG, TILE_RADIUS));
        int s = UiTheme.dp(ctx, UiTheme.ICON_TILE);
        tile.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        tile.addView(UiTheme.iconView(ctx, iconRes, 22, UiTheme.COLOR_ON_ACCENT));
        return tile;
    }

    private static LinearLayout titledCard(Context ctx, int iconRes, String title,
                                           String bodyText, boolean chevron,
                                           View.OnClickListener onClick) {
        LinearLayout card = UiTheme.rowCard(ctx);
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.addView(iconTile(ctx, iconRes));
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        clp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        col.setLayoutParams(clp);
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        t.setText(title);
        col.addView(t);
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        b.setText(bodyText);
        col.addView(b);
        row.addView(col);
        if (chevron) {
            ImageView chev = UiTheme.iconView(ctx, R.drawable.ic_chev_down,
                ROW_ICON, UiTheme.COLOR_MUTED);
            LinearLayout.LayoutParams chlp = new LinearLayout.LayoutParams(
                UiTheme.dp(ctx, ROW_ICON), UiTheme.dp(ctx, ROW_ICON));
            chlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
            chev.setLayoutParams(chlp);
            row.addView(chev);
        }
        card.addView(row);
        card.setOnClickListener(onClick);
        return card;
    }

    public static LinearLayout projectsCard(Context ctx, View.OnClickListener onClick) {
        return titledCard(ctx, R.drawable.ic_layers, "Projects",
            "Group chats around a folder of work.", false, onClick);
    }

    public static LinearLayout toolsCard(Context ctx, View.OnClickListener onClick) {
        return titledCard(ctx, R.drawable.ic_nodes, "Tools",
            "No workspace yet. Tools arrive with Phase 6.", true, onClick);
    }

    public static LinearLayout door(Context ctx, int iconRes, String label,
                                    View.OnClickListener onClick) {
        LinearLayout d = new LinearLayout(ctx);
        d.setOrientation(LinearLayout.HORIZONTAL);
        d.setGravity(Gravity.CENTER);
        d.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SURFACE));
        d.setLayoutParams(new LinearLayout.LayoutParams(
            0, UiTheme.dp(ctx, DOOR_H), 1f));
        d.addView(UiTheme.iconView(ctx, iconRes, ROW_ICON, UiTheme.COLOR_TEXT));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, false);
        t.setText(label);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        t.setLayoutParams(tlp);
        d.addView(t);
        d.setOnClickListener(onClick);
        return d;
    }
}

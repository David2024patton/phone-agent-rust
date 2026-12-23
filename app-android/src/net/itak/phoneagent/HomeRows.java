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
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The row builders for the home screen: segmented control halves,
 * the Archived chip and the bare archive button, chat list rows
 * with search matching, the workspace grouping used in Code mode,
 * the expandable Tools card, and the bottom door buttons. Kept out
 * of HomeActivity so that file stays the launcher and lifecycle
 * only. All colors and sizes come from UiTheme; the workspace name
 * comes from UiSettings and the count below is the one workspace
 * this app knows today; both move to a real workspace store when
 * one lands.
 */
public final class HomeRows {
    private HomeRows() {}

    private static final int SEG_ICON = 18;
    private static final int ROW_ICON = 20;
    private static final int TILE_GLYPH = 22;
    private static final int DOOR_H = 48;
    private static final int ARCHIVE_CHIP_H = 48;
    private static final int ARCHIVE_CHIP_PAD_H = 16;
    private static final int GROUP_TILE = 36;
    private static final int GROUP_TILE_GLYPH = 20;
    private static final int TREE_LINE_W = 2;
    private static final int TREE_LINE_INSET = 17;
    private static final int ROW_PAD_H = 16;
    private static final int ROW_PAD_V = 12;
    // Chat row corners, from the harness SidebarChatRow: 16 dp
    // resting, 28 dp for the selected (open) chat.
    private static final int ROW_RADIUS = 16;
    private static final int ROW_RADIUS_SELECTED = 28;
    private static final int OVERFLOW_BTN = 40;
    private static final int TOOL_ROW_H = 56;
    // Expanded Tools tiles are rounded rectangles in the harness
    // SidebarToolTile (16 dp corners at 56 dp tall), not pills.
    private static final int TOOL_RADIUS = 16;
    private static final int TOOL_TILE = 32;
    private static final int TOOL_TILE_GLYPH = 18;
    private static final int TOOL_ROW_PAD_V = 10;
    private static final long MIN_MS = 60_000L;
    private static final long HOUR_MS = 60L * MIN_MS;
    private static final long DAY_MS = 24L * HOUR_MS;
    private static final long WEEK_MS = 7L * DAY_MS;

    // The single workspace the app works in today. The count is
    // named here so a real workspace store can replace it in one
    // place; the name itself lives in UiSettings.
    public static final int WORKSPACE_COUNT = 1;

    // Expanded Tools row keys, passed to the ToolListener.
    public static final String TOOL_TERMINAL = "terminal";
    public static final String TOOL_BUILD = "build";
    public static final String TOOL_SCHEDULED = "scheduled";
    public static final String TOOL_WORKSPACES = "workspaces";

    // The Code mode workspace group starts open; the chevron flips it.
    private static boolean workspaceGroupOpen = true;

    public interface ChatListener {
        void onOpen(ChatStore.ThreadData thread);
        void onDeleted(ChatStore.ThreadData thread);
        void onArchived(ChatStore.ThreadData thread);
        /** A row action changed the list in place (pin, rename,
         *  or a selection change): the caller rebuilds the list. */
        void onChanged();
    }

    // Multi-select state for the chat lists, held here because
    // the lists are rebuilt from scratch on every change: the
    // set of selected thread ids. Selection mode is on exactly
    // while the set is non-empty, the way the reference sidebar
    // derives it. Entering selection always starts from a row
    // menu, so the set is never empty in selection mode.
    private static final Set<String> SELECTED = new HashSet<>();

    private static final int SELECT_BOX = 26;
    private static final int SELECT_CHECK = 14;
    private static final int PIN_GLYPH = 13;

    private static boolean selecting() { return !SELECTED.isEmpty(); }

    /** Ends selection mode without acting on the selection, for
     *  when the caller leaves the list the selection came from
     *  (archived view toggle, section switch): a selection is
     *  only ever acted on in the list where it was made. */
    public static void clearSelection() { SELECTED.clear(); }

    /** Supplies a run state label for one thread id, or null. */
    public interface RunStateProvider {
        String stateFor(String threadId);
    }

    /** Appends a quiet run state line under a chat row's text
     *  column when a state string was passed in. Chat rows that
     *  pass no state are unchanged. */
    public static void appendRunStateLine(Context ctx, LinearLayout col,
                                          String state) {
        if (col == null || state == null || state.isEmpty()) return;
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        t.setText(state);
        t.setMaxLines(1);
        t.setEllipsize(TextUtils.TruncateAt.END);
        col.addView(t);
    }

    private static void toggleSelected(String id) {
        if (id == null) return;
        if (!SELECTED.remove(id)) SELECTED.add(id);
    }

    public interface ToolListener {
        void onTool(String toolKey);
    }

    /**
     * The collapsed Tools subtitle and the Workspaces row subtitle.
     * This is the one binding point for that line: today it reports
     * the workspace summary, and when a files-changed count source
     * exists it is read here and nowhere else (drift 03 entry 16).
     */
    public static String workspaceSummary(Context ctx) {
        return WORKSPACE_COUNT + (WORKSPACE_COUNT == 1 ? " workspace" : " workspaces")
            + " \u00B7 Primary: " + UiSettings.workspaceName(ctx);
    }

    public static LinearLayout segContainer(Context ctx) {
        LinearLayout seg = new LinearLayout(ctx);
        seg.setOrientation(LinearLayout.HORIZONTAL);
        seg.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SURFACE));
        int p = UiTheme.dp(ctx, 4);
        seg.setPadding(p, p, p, p);
        return seg;
    }

    // One half of a segmented control: icon plus body-size label,
    // the selected half filled with the muted slate seg color.
    public static LinearLayout segHalf(Context ctx, int iconRes, String label,
                                       boolean selected, View.OnClickListener onClick) {
        LinearLayout half = new LinearLayout(ctx);
        half.setOrientation(LinearLayout.HORIZONTAL);
        half.setGravity(Gravity.CENTER);
        if (selected) half.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SEG_SELECTED));
        int v = UiTheme.dp(ctx, 8);
        half.setPadding(0, v, 0, v);
        half.setLayoutParams(new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        int tint = selected ? UiTheme.COLOR_TEXT : UiTheme.COLOR_MUTED;
        half.addView(UiTheme.iconView(ctx, iconRes, SEG_ICON, tint));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, tint, selected);
        t.setText(label);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(ctx, 6);
        t.setLayoutParams(tlp);
        half.addView(t);
        half.setOnClickListener(onClick);
        return half;
    }

    // Chat mode replaces the Chats/Projects toggle with this one
    // labeled pill chip, filled with the seg selected tint.
    public static LinearLayout archivedChip(Context ctx, View.OnClickListener onClick) {
        LinearLayout chip = new LinearLayout(ctx);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SEG_SELECTED));
        int h = UiTheme.dp(ctx, ARCHIVE_CHIP_PAD_H);
        chip.setPadding(h, 0, h, 0);
        chip.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, UiTheme.dp(ctx, ARCHIVE_CHIP_H)));
        chip.addView(UiTheme.iconView(ctx, R.drawable.ic_archive, ROW_ICON, UiTheme.COLOR_TEXT));
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, false);
        t.setText("Archived");
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        t.setLayoutParams(tlp);
        chip.addView(t);
        chip.setOnClickListener(onClick);
        return chip;
    }

    // Code mode keeps the archive affordance as a bare icon beside
    // the toggle: no circle, no fill, no label. While the archived
    // view is showing it becomes the back affordance, the way the
    // harness swaps its archive icon for a back arrow.
    public static LinearLayout bareArchiveButton(Context ctx, boolean showingArchived,
                                                 View.OnClickListener onClick) {
        LinearLayout btn = new LinearLayout(ctx);
        btn.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.ICON_BTN);
        btn.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        btn.addView(UiTheme.iconView(ctx,
            showingArchived ? R.drawable.ic_undo : R.drawable.ic_archive,
            ROW_ICON, showingArchived ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_TEXT));
        btn.setOnClickListener(onClick);
        return btn;
    }

    /** A list section header in the sidebar shape: small, bold, muted. */
    public static TextView sectionHeader(Context ctx, String label) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, true);
        t.setText(label);
        return t;
    }

    // With a query present the chats sections match on the
    // thread title only: the folded whole query as a substring
    // of the title. Message text matching lives in the separate
    // Messages hits section (messageHits below), never here.
    private static boolean matches(Context ctx, ChatStore.ThreadData t, String q) {
        if (q.isEmpty()) return true;
        String needle = q.toLowerCase(Locale.US);
        return t.title != null && t.title.toLowerCase(Locale.US).contains(needle);
    }

    /** A tap on one message hit row in the Messages section. */
    public interface MessageHitListener {
        void onHit(ChatSearch.Hit hit);
    }

    /**
     * The Messages section for the drawer search: one row per
     * message hit across the threads eligible in this view
     * (the archived flag and the Code flag both matching the
     * view), newest first. Each row shows the session title
     * (Chat when blank) and the relative time above a two line
     * snippet with the query needles highlighted in the accent
     * color at bold weight. Null when the query is blank or
     * there are no hits, so the caller can skip the section.
     */
    public static View messageHits(final Activity act, String query, boolean fuzzy,
                                   boolean codeOnly, boolean archivedView,
                                   final MessageHitListener listener) {
        if (query == null || query.trim().isEmpty()) return null;
        List<ChatStore.ThreadData> summaries = archivedView
            ? ChatStore.listArchived(act) : ChatStore.list(act);
        org.json.JSONArray ids = new org.json.JSONArray();
        for (ChatStore.ThreadData t : summaries) {
            if (t.archived != archivedView) continue;
            if (RunStore.isCodeThread(act, t.id) != codeOnly) continue;
            ids.put(t.id);
        }
        List<ChatSearch.Hit> hits = ChatSearch.search(act, query, fuzzy, ids);
        if (hits.isEmpty()) return null;
        List<String> needles = ChatSearch.highlightNeedles(query, fuzzy);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.addView(sectionHeader(act, "Messages"));
        boolean firstRow = true;
        for (final ChatSearch.Hit hit : hits) {
            col.addView(messageHitRow(act, hit, needles, listener),
                rowLp(act, firstRow));
            firstRow = false;
        }
        return col;
    }

    private static LinearLayout messageHitRow(Activity act, final ChatSearch.Hit hit,
                                              List<String> needles,
                                              final MessageHitListener listener) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE, ROW_RADIUS));
        int padH = UiTheme.dp(act, ROW_PAD_H);
        int padV = UiTheme.dp(act, ROW_PAD_V);
        row.setPadding(padH, padV, padH, padV);
        LinearLayout head = new LinearLayout(act);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        title.setText(hit.title == null || hit.title.isEmpty() ? "Chat" : hit.title);
        title.setMaxLines(1);
        title.setEllipsize(TextUtils.TruncateAt.END);
        head.addView(title, new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        String rel = relativeLabel(hit.tsMs);
        if (!rel.isEmpty()) {
            TextView time = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            time.setText(rel);
            LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            tlp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
            time.setLayoutParams(tlp);
            head.addView(time);
        }
        row.addView(head);
        ChatSearch.Snippet snip = ChatSearch.snippet(
            hit.text, needles, ChatSearch.SNIPPET_MAX_CHARS);
        android.text.SpannableStringBuilder sb =
            new android.text.SpannableStringBuilder(snip.text);
        for (int[] range : snip.ranges) {
            int start = Math.max(0, Math.min(range[0], sb.length()));
            int end = Math.max(start, Math.min(range[1], sb.length()));
            if (end <= start) continue;
            sb.setSpan(new android.text.style.ForegroundColorSpan(
                    UiTheme.COLOR_ACCENT), start, end,
                android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            sb.setSpan(new android.text.style.StyleSpan(
                    android.graphics.Typeface.BOLD), start, end,
                android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        TextView snippetView = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        snippetView.setText(sb);
        snippetView.setMaxLines(2);
        snippetView.setEllipsize(TextUtils.TruncateAt.END);
        row.addView(snippetView);
        row.setOnClickListener(v -> {
            if (listener != null) listener.onHit(hit);
        });
        return row;
    }

    private static List<ChatStore.ThreadData> matched(Context ctx, String query) {
        return matched(ctx, query, null);
    }

    /** matched with a Code filter: TRUE keeps only Code threads,
     *  FALSE keeps only non-Code threads, null keeps all. */
    private static List<ChatStore.ThreadData> matched(Context ctx, String query,
                                                      Boolean codeOnly) {
        String q = query == null ? "" : query.trim();
        List<ChatStore.ThreadData> out = new ArrayList<>();
        for (ChatStore.ThreadData t : ChatStore.list(ctx)) {
            if (codeOnly != null
                    && RunStore.isCodeThread(ctx, t.id) != codeOnly.booleanValue()) {
                continue;
            }
            if (matches(ctx, t, q)) out.add(t);
        }
        return out;
    }

    private static List<ChatStore.ThreadData> matchedArchived(Context ctx, String query) {
        return matchedArchived(ctx, query, null);
    }

    private static List<ChatStore.ThreadData> matchedArchived(Context ctx, String query,
                                                              Boolean codeOnly) {
        String q = query == null ? "" : query.trim();
        List<ChatStore.ThreadData> out = new ArrayList<>();
        for (ChatStore.ThreadData t : ChatStore.listArchived(ctx)) {
            if (codeOnly != null
                    && RunStore.isCodeThread(ctx, t.id) != codeOnly.booleanValue()) {
                continue;
            }
            if (matches(ctx, t, q)) out.add(t);
        }
        return out;
    }

    // Pinned chats first, then the rest, each side ordered by
    // updatedMs desc, the reference SidebarChats grouping: a
    // pinned chat appears once, in the pinned group, and an
    // archived chat never reaches this split (the archived list
    // is built separately and keeps its own shape).
    private static List<ChatStore.ThreadData> pinnedFirst(
            List<ChatStore.ThreadData> threads, boolean pinnedWanted) {
        List<ChatStore.ThreadData> out = new ArrayList<>();
        for (ChatStore.ThreadData t : threads) {
            if (t.pinned == pinnedWanted) out.add(t);
        }
        Collections.sort(out, new Comparator<ChatStore.ThreadData>() {
            @Override public int compare(ChatStore.ThreadData a,
                                         ChatStore.ThreadData b) {
                return Long.compare(b.updatedMs, a.updatedMs);
            }
        });
        return out;
    }

    /**
     * The selection header shown above a chat list while
     * selection mode is on: the count, Archive (Unarchive in the
     * archived list), Delete, and Done. Archive and Delete act on
     * every selected thread, then selection mode ends.
     */
    private static LinearLayout selectionHeader(final Activity act,
                                                final ChatListener listener,
                                                final boolean archivedMode) {
        LinearLayout bar = new LinearLayout(act);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SEG_SELECTED,
            ROW_RADIUS));
        int padH = UiTheme.dp(act, ROW_PAD_H);
        int padV = UiTheme.dp(act, ROW_PAD_V);
        bar.setPadding(padH, padV, padH, padV);
        TextView count = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        count.setText(SELECTED.size() + " selected");
        bar.addView(count, new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        bar.addView(selectionAction(act,
            archivedMode ? "Unarchive" : "Archive",
            v -> batchArchive(act, listener, archivedMode)));
        bar.addView(selectionAction(act, "Delete",
            v -> confirmBatchDelete(act, listener)));
        bar.addView(selectionAction(act, "Done", v -> {
            SELECTED.clear();
            listener.onChanged();
        }));
        return bar;
    }

    private static TextView selectionAction(Activity act, String label,
                                            View.OnClickListener onClick) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label);
        int h = UiTheme.dp(act, UiTheme.GAP);
        int v = UiTheme.dp(act, 6);
        t.setPadding(h, v, h, v);
        t.setOnClickListener(onClick);
        return t;
    }

    private static void batchArchive(Activity act, ChatListener listener,
                                     boolean archivedMode) {
        List<String> ids = new ArrayList<>(SELECTED);
        int done = 0;
        for (String id : ids) {
            if (ChatStore.setArchived(act, id, !archivedMode)) done++;
        }
        Core.nativeDiag("threads batch " + (archivedMode ? "unarchived: "
            : "archived: ") + done + " of " + ids.size());
        SELECTED.clear();
        listener.onChanged();
    }

    private static void confirmBatchDelete(final Activity act,
                                           final ChatListener listener) {
        final List<String> ids = new ArrayList<>(SELECTED);
        new AlertDialog.Builder(act)
            .setTitle("Delete " + ids.size()
                + (ids.size() == 1 ? " chat?" : " chats?"))
            .setMessage("This deletes " + ids.size()
                + (ids.size() == 1 ? " chat" : " chats") + " for good.")
            .setPositiveButton("Delete", (d, w) -> {
                for (String id : ids) ChatStore.delete(act, id);
                Core.nativeDiag("threads batch deleted: " + ids.size());
                SELECTED.clear();
                listener.onChanged();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private static TextView emptyLine(Context ctx, String query) {
        String q = query == null ? "" : query.trim();
        TextView empty = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
        empty.setText(q.isEmpty() ? "Your conversations will appear here."
            : "No chats match your search.");
        LinearLayout.LayoutParams elp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        elp.topMargin = UiTheme.dp(ctx, UiTheme.GAP);
        empty.setLayoutParams(elp);
        return empty;
    }

    private static LinearLayout.LayoutParams rowLp(Context ctx, boolean first) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        if (!first) lp.topMargin = UiTheme.dp(ctx, UiTheme.GAP);
        return lp;
    }

    /**
     * The flat chat list used in Chat mode: pinned chats grouped
     * at the top under a Pinned header, the rest under Recent
     * chats, each group ordered newest first. While selection
     * mode is on, the selection header sits above both groups.
     */
    public static LinearLayout chatList(final Activity act, String query,
                                        final ChatListener listener) {
        return chatList(act, query, listener, null, null);
    }

    public static LinearLayout chatList(final Activity act, String query,
                                        final ChatListener listener,
                                        Boolean codeOnly,
                                        final RunStateProvider runStates) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        List<ChatStore.ThreadData> threads = matched(act, query, codeOnly);
        if (selecting()) {
            col.addView(selectionHeader(act, listener, false));
        }
        boolean firstRow = true;
        List<ChatStore.ThreadData> pinned = pinnedFirst(threads, true);
        List<ChatStore.ThreadData> rest = pinnedFirst(threads, false);
        if (!pinned.isEmpty()) {
            col.addView(sectionHeader(act, "Pinned"));
            for (ChatStore.ThreadData t : pinned) {
                col.addView(chatRow(act, t, listener, false, true,
                    runStates == null ? null : runStates.stateFor(t.id)),
                    rowLp(act, firstRow));
                firstRow = false;
            }
        }
        if (!rest.isEmpty()) {
            col.addView(sectionHeader(act, "Recent chats"));
            for (ChatStore.ThreadData t : rest) {
                col.addView(chatRow(act, t, listener, false, true,
                    runStates == null ? null : runStates.stateFor(t.id)),
                    rowLp(act, firstRow));
                firstRow = false;
            }
        }
        if (threads.isEmpty()) col.addView(emptyLine(act, query));
        return col;
    }

    /**
     * The archived chats list: the same pill rows in archived
     * mode, where the overflow offers Unarchive instead of
     * Archive. An empty archive gets its own plain line.
     */
    public static LinearLayout archivedList(final Activity act, String query,
                                              final ChatListener listener) {
        return archivedList(act, query, listener, null);
    }

    public static LinearLayout archivedList(final Activity act, String query,
                                              final ChatListener listener,
                                              Boolean codeOnly) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        List<ChatStore.ThreadData> threads = matchedArchived(act, query, codeOnly);
        if (selecting()) {
            col.addView(selectionHeader(act, listener, true));
        }
        for (int i = 0; i < threads.size(); i++) {
            col.addView(chatRow(act, threads.get(i), listener, true, true, null),
                rowLp(act, i == 0 && !selecting()));
        }
        if (threads.isEmpty()) {
            TextView empty = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_MUTED, false);
            empty.setText("No archived chats yet.");
            col.addView(empty);
        }
        return col;
    }

    /**
     * The Code mode list: a Recent Code chats header, then the chats
     * grouped under the workspace row (chevron, tile, name, count
     * badge) with a tree line down the left into the child rows.
     * The group chevron collapses and reopens the group in place.
     */
    public static LinearLayout groupedChatList(final Activity act, String query,
                                               final ChatListener listener) {
        return groupedChatList(act, query, listener, null, null);
    }

    public static LinearLayout groupedChatList(final Activity act, String query,
                                               final ChatListener listener,
                                               Boolean codeOnly,
                                               final RunStateProvider runStates) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        List<ChatStore.ThreadData> threads = matched(act, query, codeOnly);
        if (selecting()) {
            col.addView(selectionHeader(act, listener, false));
        }
        if (threads.isEmpty()) {
            if (Boolean.TRUE.equals(codeOnly)
                    && (query == null || query.trim().isEmpty())) {
                TextView none = UiTheme.text(act, UiTheme.TEXT_BODY,
                    UiTheme.COLOR_MUTED, false);
                none.setText("No code chats yet.");
                col.addView(none);
            } else {
                col.addView(emptyLine(act, query));
            }
            return col;
        }
        // Pinned chats sit flat under their own header, above the
        // workspace group, the same grouping as Chat mode; the
        // group below holds only the unpinned chats.
        List<ChatStore.ThreadData> pinned = pinnedFirst(threads, true);
        List<ChatStore.ThreadData> rest = pinnedFirst(threads, false);
        boolean firstRow = true;
        if (!pinned.isEmpty()) {
            col.addView(sectionHeader(act, "Pinned"));
            for (ChatStore.ThreadData t : pinned) {
                col.addView(chatRow(act, t, listener, false, true,
                    runStates == null ? null : runStates.stateFor(t.id)),
                    rowLp(act, firstRow));
                firstRow = false;
            }
        }
        if (rest.isEmpty()) return col;
        col.addView(sectionHeader(act, "Recent Code chats"));
        LinearLayout rowsHost = new LinearLayout(act);
        rowsHost.setOrientation(LinearLayout.VERTICAL);
        fillGroupRows(act, rowsHost, rest, listener, runStates);
        LinearLayout group = groupRow(act, rest.size(), rowsHost);
        LinearLayout.LayoutParams glp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        glp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        group.setLayoutParams(glp);
        col.addView(group);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        rowsHost.setLayoutParams(rlp);
        rowsHost.setVisibility(workspaceGroupOpen ? View.VISIBLE : View.GONE);
        col.addView(rowsHost);
        return col;
    }

    private static void fillGroupRows(Activity act, LinearLayout host,
                                      List<ChatStore.ThreadData> threads,
                                      ChatListener listener,
                                      RunStateProvider runStates) {
        host.removeAllViews();
        LinearLayout tree = new LinearLayout(act);
        tree.setOrientation(LinearLayout.HORIZONTAL);
        View line = new View(act);
        line.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, TREE_LINE_W), LinearLayout.LayoutParams.MATCH_PARENT);
        llp.leftMargin = UiTheme.dp(act, TREE_LINE_INSET);
        llp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        line.setLayoutParams(llp);
        tree.addView(line);
        LinearLayout rows = new LinearLayout(act);
        rows.setOrientation(LinearLayout.VERTICAL);
        rows.setLayoutParams(new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        for (int i = 0; i < threads.size(); i++) {
            rows.addView(chatRow(act, threads.get(i), listener, false, false,
                runStates == null ? null : runStates.stateFor(threads.get(i).id)),
                rowLp(act, i == 0));
        }
        tree.addView(rows);
        host.addView(tree);
    }

    private static LinearLayout groupRow(final Activity act, int count,
                                         final LinearLayout rowsHost) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        final ImageView chev = UiTheme.iconView(act,
            workspaceGroupOpen ? R.drawable.ic_chev_down : R.drawable.ic_chev_right,
            ROW_ICON, UiTheme.COLOR_MUTED);
        row.addView(chev);
        LinearLayout tile = new LinearLayout(act);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(new BlobDrawable(UiTheme.COLOR_TILE_BLOB,
            R.drawable.ic_phone));
        int s = UiTheme.dp(act, GROUP_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(s, s);
        tlp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(act, R.drawable.ic_phone,
            GROUP_TILE_GLYPH, UiTheme.COLOR_TEXT));
        row.addView(tile);
        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        name.setText(UiSettings.workspaceName(act));
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        nlp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        name.setLayoutParams(nlp);
        row.addView(name);
        row.addView(UiTheme.badge(act, String.valueOf(count)));
        row.setOnClickListener(v -> {
            workspaceGroupOpen = !workspaceGroupOpen;
            rowsHost.setVisibility(workspaceGroupOpen ? View.VISIBLE : View.GONE);
            chev.setImageResource(workspaceGroupOpen
                ? R.drawable.ic_chev_down : R.drawable.ic_chev_right);
        });
        return row;
    }

    // A chat row in the harness SidebarChatRow shape: rounded
    // rectangle (16 dp corners, 28 dp for the selected chat),
    // bold title, and a second line composed the way theirs is:
    // the workspace name when the list shows it, the Archived
    // marker in the archived view, and the relative time, joined
    // with middle dots. A pinned chat carries the small pin glyph
    // at the end of the row, as theirs does, and a chat with its
    // own model override names that model on a quiet third line.
    // The row for the chat last opened from home carries the
    // selected slate fill. Tap opens the chat; the overflow
    // button and long-press both open the row menu (Select,
    // Rename, Pin, Chat details, Archive, Delete, in the
    // reference menu's order after Open). In archived mode the
    // menu offers Unarchive instead of Archive. While selection
    // mode is on, the overflow is gone, a check box leads the
    // row, and a tap toggles the row's selection instead of
    // opening the chat, so a chat is never opened out of the
    // list mid-selection.
    private static LinearLayout chatRow(Activity act, final ChatStore.ThreadData t,
                                        final ChatListener listener,
                                        final boolean archivedMode,
                                        final boolean showWorkspace,
                                        final String runState) {
        final boolean inSelection = selecting();
        final boolean checked = SELECTED.contains(t.id);
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        boolean selected = checked || (t.id != null
            && t.id.equals(UiSettings.lastOpenedThread(act)));
        row.setBackground(UiTheme.rounded(act,
            selected ? UiTheme.COLOR_SEG_SELECTED : UiTheme.COLOR_SURFACE,
            selected ? ROW_RADIUS_SELECTED : ROW_RADIUS));
        int padH = UiTheme.dp(act, ROW_PAD_H);
        int padV = UiTheme.dp(act, ROW_PAD_V);
        row.setPadding(padH, padV, padH, padV);
        if (inSelection) row.addView(selectBox(act, checked));
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        title.setText(t.title == null || t.title.isEmpty() ? ChatStore.DEFAULT_TITLE : t.title);
        title.setMaxLines(1);
        title.setEllipsize(TextUtils.TruncateAt.END);
        col.addView(title);
        TextView time = UiTheme.text(act, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        time.setText(secondLine(act, t, archivedMode, showWorkspace));
        col.addView(time);
        appendRunStateLine(act, col, runState);
        String modelName = ChatDetailsSheet.rowModelName(act, t);
        if (!modelName.isEmpty()) {
            TextView model = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            model.setText(modelName);
            model.setMaxLines(1);
            model.setEllipsize(TextUtils.TruncateAt.END);
            col.addView(model);
        }
        row.addView(col);
        if (t.pinned && !inSelection) {
            LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
                UiTheme.dp(act, PIN_GLYPH), UiTheme.dp(act, PIN_GLYPH));
            plp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
            row.addView(UiTheme.iconView(act, R.drawable.ic_pin,
                PIN_GLYPH, UiTheme.COLOR_MUTED), plp);
        }
        if (!inSelection) {
            LinearLayout overflow = new LinearLayout(act);
            overflow.setGravity(Gravity.CENTER);
            int ob = UiTheme.dp(act, OVERFLOW_BTN);
            overflow.setLayoutParams(new LinearLayout.LayoutParams(ob, ob));
            overflow.addView(UiTheme.iconView(act, R.drawable.ic_dots_h,
                ROW_ICON, UiTheme.COLOR_MUTED));
            overflow.setOnClickListener(v -> showRowMenu(act, t, listener, archivedMode));
            row.addView(overflow);
        }
        row.setOnClickListener(v -> {
            if (inSelection) {
                toggleSelected(t.id);
                listener.onChanged();
            } else {
                listener.onOpen(t);
            }
        });
        row.setOnLongClickListener(v -> {
            if (inSelection) {
                toggleSelected(t.id);
                listener.onChanged();
            } else {
                showRowMenu(act, t, listener, archivedMode);
            }
            return true;
        });
        return row;
    }

    // The selection check box: a small rounded square, filled
    // with the accent and carrying the check glyph when the row
    // is selected, an outlined empty square when it is not.
    private static LinearLayout selectBox(Activity act, boolean checked) {
        LinearLayout box = new LinearLayout(act);
        box.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(act, SELECT_BOX);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(s, s);
        blp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        box.setLayoutParams(blp);
        if (checked) {
            box.setBackground(UiTheme.rounded(act, UiTheme.COLOR_ACCENT,
                UiTheme.RADIUS_CARD));
            box.addView(UiTheme.iconView(act, R.drawable.ic_check,
                SELECT_CHECK, UiTheme.COLOR_ON_ACCENT));
        } else {
            box.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
        }
        return box;
    }

    // Row menu action slots, in menu order.
    private static final int MENU_OPEN = 0;
    private static final int MENU_SELECT = 1;
    private static final int MENU_RENAME = 2;
    private static final int MENU_PIN = 3;
    private static final int MENU_DETAILS = 4;
    private static final int MENU_ARCHIVE = 5;
    private static final int MENU_DELETE = 6;

    private static void showRowMenu(final Activity act, final ChatStore.ThreadData t,
                                    final ChatListener listener,
                                    final boolean archivedMode) {
        String archiveLabel = archivedMode ? "Unarchive" : "Archive";
        String pinLabel = t.pinned ? "Unpin" : "Pin";
        new AlertDialog.Builder(act)
            .setTitle(t.title == null ? "" : t.title)
            .setItems(new String[]{"Open", "Select", "Rename", pinLabel,
                "Chat details", archiveLabel, "Delete chat"}, (d, which) -> {
                if (which == MENU_OPEN) {
                    listener.onOpen(t);
                } else if (which == MENU_SELECT) {
                    SELECTED.add(t.id);
                    Core.nativeDiag("thread selection started: " + t.id);
                    listener.onChanged();
                } else if (which == MENU_RENAME) {
                    ChatRenameDialog.show(act, t, () -> listener.onChanged());
                } else if (which == MENU_PIN) {
                    ChatStore.setPinned(act, t.id, !t.pinned);
                    Core.nativeDiag("thread " + (t.pinned ? "unpinned: " : "pinned: ")
                        + t.id);
                    listener.onChanged();
                } else if (which == MENU_DETAILS) {
                    ChatDetailsSheet.show(act, t);
                } else if (which == MENU_ARCHIVE) {
                    if (ChatStore.setArchived(act, t.id, !archivedMode)) {
                        Core.nativeDiag("thread " + (archivedMode ? "unarchived: " : "archived: ")
                            + t.id);
                        listener.onArchived(t);
                    }
                } else if (which == MENU_DELETE) {
                    confirmDelete(act, t, listener);
                }
            })
            .show();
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

    // The row second line, composed like the harness
    // SidebarChatRow: workspace name (in the lists that show it),
    // then the Archived marker in the archived view, then the
    // relative time, joined with middle dots, empty parts left out.
    private static String secondLine(Context ctx, ChatStore.ThreadData t,
                                     boolean archivedMode, boolean showWorkspace) {
        StringBuilder sb = new StringBuilder();
        if (showWorkspace) sb.append(UiSettings.workspaceName(ctx));
        if (archivedMode) {
            if (sb.length() > 0) sb.append(" \u00B7 ");
            sb.append("Archived");
        }
        String rel = relativeLabel(t.updatedMs);
        if (!rel.isEmpty()) {
            if (sb.length() > 0) sb.append(" \u00B7 ");
            sb.append(rel);
        }
        return sb.toString();
    }

    // Relative time in the reference shape, matching the
    // harness formatRelativeTime: just now, 5m ago, 2h ago,
    // Yesterday, 3d ago, then a date.
    private static String relativeLabel(long ms) {
        if (ms <= 0) return "";
        long diff = System.currentTimeMillis() - ms;
        if (diff < MIN_MS) return "just now";
        if (diff < HOUR_MS) return (diff / MIN_MS) + "m ago";
        if (diff < DAY_MS) return (diff / HOUR_MS) + "h ago";
        if (diff < 2 * DAY_MS) return "Yesterday";
        if (diff < WEEK_MS) return (diff / DAY_MS) + "d ago";
        Calendar then = Calendar.getInstance();
        then.setTimeInMillis(ms);
        return new SimpleDateFormat("MMM d", Locale.US).format(then.getTime());
    }

    // A scalloped blob tile in the muted blue with a light glyph
    // tinted to contrast it, shared by the Tools card header and
    // its expanded rows. The tile shape is the shared BlobDrawable
    // the settings lane built, seeded by the icon so each tile
    // keeps one stable shape.
    private static LinearLayout iconTile(Context ctx, int iconRes, int tileDp, int glyphDp) {
        LinearLayout tile = new LinearLayout(ctx);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(new BlobDrawable(UiTheme.COLOR_TILE_BLOB, iconRes));
        int s = UiTheme.dp(ctx, tileDp);
        tile.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        tile.addView(UiTheme.iconView(ctx, iconRes, glyphDp, UiTheme.COLOR_TEXT));
        return tile;
    }

    /**
     * The Tools card: a header row (tile, title, workspace summary,
     * chevron) that expands in place. Expanded, it carries the
     * Terminal and Build & test half-width pair, the Scheduled
     * tasks pill, and the Workspaces for this chat pill. Row taps
     * go to the ToolListener; the header tap toggles expansion
     * through onToggle, and the caller rebuilds the card.
     */
    public static LinearLayout toolsCard(Context ctx, boolean expanded,
                                         View.OnClickListener onToggle,
                                         final ToolListener toolListener) {
        LinearLayout card = UiTheme.rowCard(ctx);
        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(iconTile(ctx, R.drawable.ic_widgets, UiTheme.ICON_TILE, TILE_GLYPH));
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        clp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        col.setLayoutParams(clp);
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        t.setText("Tools");
        col.addView(t);
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        b.setText(workspaceSummary(ctx));
        col.addView(b);
        header.addView(col);
        ImageView chev = UiTheme.iconView(ctx, expanded
            ? R.drawable.ic_chev_up : R.drawable.ic_chev_down,
            ROW_ICON, UiTheme.COLOR_MUTED);
        LinearLayout.LayoutParams chlp = new LinearLayout.LayoutParams(
            UiTheme.dp(ctx, ROW_ICON), UiTheme.dp(ctx, ROW_ICON));
        chlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        chev.setLayoutParams(chlp);
        header.addView(chev);
        header.setOnClickListener(onToggle);
        card.addView(header);
        if (!expanded) return card;
        LinearLayout pair = new LinearLayout(ctx);
        pair.setOrientation(LinearLayout.HORIZONTAL);
        pair.addView(toolPill(ctx, R.drawable.ic_terminal, "Terminal",
            v -> toolListener.onTool(TOOL_TERMINAL)));
        LinearLayout build = toolPill(ctx, R.drawable.ic_wrench, "Build & test",
            v -> toolListener.onTool(TOOL_BUILD));
        LinearLayout.LayoutParams blp = (LinearLayout.LayoutParams) build.getLayoutParams();
        blp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        build.setLayoutParams(blp);
        pair.addView(build);
        card.addView(pair, gapLp(ctx));
        card.addView(toolPillFull(ctx, R.drawable.ic_clock, "Scheduled tasks",
            v -> toolListener.onTool(TOOL_SCHEDULED)), gapLp(ctx));
        card.addView(workspacesPill(ctx,
            v -> toolListener.onTool(TOOL_WORKSPACES)), gapLp(ctx));
        return card;
    }

    private static LinearLayout.LayoutParams gapLp(Context ctx) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(ctx, UiTheme.GAP);
        return lp;
    }

    private static LinearLayout toolPill(Context ctx, int iconRes, String label,
                                         View.OnClickListener onClick) {
        LinearLayout pill = new LinearLayout(ctx);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER_VERTICAL);
        pill.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_SURFACE, TOOL_RADIUS));
        int h = UiTheme.dp(ctx, 12);
        pill.setPadding(h, 0, h, 0);
        pill.setLayoutParams(new LinearLayout.LayoutParams(
            0, UiTheme.dp(ctx, TOOL_ROW_H), 1f));
        pill.addView(iconTile(ctx, iconRes, TOOL_TILE, TOOL_TILE_GLYPH));
        pill.addView(toolLabel(ctx, label));
        pill.setOnClickListener(onClick);
        return pill;
    }

    private static LinearLayout toolPillFull(Context ctx, int iconRes, String label,
                                             View.OnClickListener onClick) {
        LinearLayout pill = toolPill(ctx, iconRes, label, onClick);
        pill.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(ctx, TOOL_ROW_H)));
        return pill;
    }

    private static TextView toolLabel(Context ctx, String label) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, false);
        t.setText(label);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        t.setLayoutParams(tlp);
        return t;
    }

    // The last expanded Tools row: taller, two lines, subtitle bound
    // to the same workspace summary as the collapsed card.
    private static LinearLayout workspacesPill(Context ctx, View.OnClickListener onClick) {
        LinearLayout pill = new LinearLayout(ctx);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER_VERTICAL);
        pill.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_SURFACE, TOOL_RADIUS));
        int h = UiTheme.dp(ctx, 12);
        int v = UiTheme.dp(ctx, TOOL_ROW_PAD_V);
        pill.setPadding(h, v, h, v);
        pill.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        pill.addView(iconTile(ctx, R.drawable.ic_folder, TOOL_TILE, TOOL_TILE_GLYPH));
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        clp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        col.setLayoutParams(clp);
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        t.setText("Workspaces for this chat");
        col.addView(t);
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        b.setText(workspaceSummary(ctx));
        col.addView(b);
        pill.addView(col);
        pill.setOnClickListener(onClick);
        return pill;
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

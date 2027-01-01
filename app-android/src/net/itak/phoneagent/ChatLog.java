package net.itak.phoneagent;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.BackgroundColorSpan;
import android.text.style.TypefaceSpan;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The chat message list: a scrolling column of messages. User
 * messages sit right in a blue bubble; assistant replies
 * are plain full width text under a small caps app name label,
 * with no bubble fill and no inset. This class owns only the
 * message views; MainActivity owns what goes in them.
 *
 * It also owns the meta row under an assistant reply (copy,
 * speak, details, the Save toggle, plus time and model lines)
 * and the second
 * pill row under it, and find-in-chat search over the live
 * message texts, with one highlighted match.
 */
public class ChatLog {

    private static final String ASSISTANT_LABEL = "Alpha83";
    private static final int PILL_ICON_DP = 16;
    private static final int PILL_PAD_H_DP = 10;
    private static final int PILL_PAD_V_DP = 4;
    private static final int PILL_TEXT_GAP_DP = 4;

    /** Facts shown in and under one assistant reply's meta row. */
    public static final class MetaInfo {
        public String timeLine;
        public String modelLine;
        public String detail;
        public String copyText;
        /**
         * Save identity for this reply, set by MainActivity:
         * the owning thread's id and its current title, plus
         * this message's tsMs within the thread (the answeredMs
         * a SavedStore record is keyed by). Left unset (null id
         * or 0 ms) the meta row renders no Save action: a save
         * with no thread or no message time could never be
         * found again, so the row says so through diag instead.
         */
        public String saveThreadId;
        public String saveThreadTitle;
        public long saveAnsweredMs;
        /**
         * Fork identity for this reply (KG5), set by
         * MainActivity alongside the save identity: the owning
         * thread's id and this message's index within the
         * thread. Left unset (null id or negative index) the
         * meta row renders no Fork action.
         */
        public String forkThreadId;
        public int forkIndex = -1;
        /**
         * Optional second row pill text, left aligned. Set only
         * when the value is a number we truly have for this reply
         * (a measured duration); leave null when it is not, for
         * example on a restored thread, and no pill row renders.
         */
        public String pillLine;
        /**
         * The run's per-request usage rows for this reply
         * (0.36.145), from the run record's usageRows, set
         * by MainActivity on the run's final reply. Null or
         * empty renders no cache pill: a reply whose door
         * reported no usage split carries no cache figure,
         * and none is invented for it.
         */
        public org.json.JSONArray cacheRows;
        /**
         * True when the record behind cacheRows still
         * stands running, so the cache pill speaks of the
         * last completed request instead of the whole run.
         */
        public boolean cacheRunning;
        /**
         * Answer version actions (KG3, 0.36.65), set only on
         * the latest reply's meta row: when true the row
         * gains a version row under it with the Regenerate
         * and Retry with another model actions, their labels
         * read from the named settings by the screen. When
         * versionIds holds two or more ids (oldest first)
         * and currentVersionId names one of them, the row
         * also carries the version switcher: previous and
         * next buttons around the count label built from
         * versionCountFormat. Left false (or a null list)
         * the meta row renders exactly as before.
         */
        public boolean versionActions;
        public String regenerateLabel;
        public String retryModelLabel;
        public java.util.List<String> versionIds;
        public String currentVersionId;
        public String versionCountFormat;
        public String versionPreviousLabel;
        public String versionNextLabel;
    }

    public interface MetaListener {
        /** Speak this reply aloud: the reply's own text. */
        void onSpeak(String text);
        void onDetails(String detail);
        /** Fork this reply's thread at this message index
         *  into a new session (KG5). */
        void onFork(String threadId, int messageIndex);
    }

    /** The answer version actions of the latest reply's
     *  version row (KG3): regenerate it, retry it on
     *  another model, or switch the shown version. */
    public interface VersionListener {
        void onRegenerate();
        void onRetryWithModel();
        void onSwitchVersion(String targetVersionId);
    }

    private final ScrollView scroller;
    private final LinearLayout messages;
    private final Context ctx;
    private final List<TextView> bubbles = new ArrayList<>();
    private final List<Boolean> bubbleIsUser = new ArrayList<>();
    /** Thread message index per bubble, or -1 when the
     *  bubble carries no stored message (KG4 edit surface). */
    private final List<Integer> bubbleMsgIndex = new ArrayList<>();

    /** Long press on a user bubble (KG4): the stored
     *  message's index in its thread and its visible text. */
    public interface UserEditListener {
        void onUserEdit(int messageIndex, String visibleText);
    }

    private UserEditListener userEditListener;

    public void setUserEditListener(UserEditListener l) {
        userEditListener = l;
    }

    /** Drops every message view, for a thread reload after
     *  an edit truncation (KG4). */
    public void clearMessages() {
        messages.removeAllViews();
        bubbles.clear();
        bubbleIsUser.clear();
        bubbleMsgIndex.clear();
        matches.clear();
        highlighted = -1;
        liveBubble = null;
        liveParts = null;
        liveGroups = null;
        liveViewIndex = 0;
        liveBubbleIndex = 0;
    }
    private final List<Integer> matches = new ArrayList<>();
    private int highlighted = -1;
    private MetaListener metaListener;
    private VersionListener versionListener;

    public ChatLog(Context ctx) {
        this.ctx = ctx;
        messages = new LinearLayout(ctx);
        messages.setOrientation(LinearLayout.VERTICAL);
        messages.setPadding(0, UiTheme.dp(ctx, UiTheme.GAP), 0, UiTheme.dp(ctx, UiTheme.GAP));
        scroller = new ScrollView(ctx);
        scroller.addView(messages);
    }

    public View view() {
        return scroller;
    }

    /** Adds an arbitrary run view (plan steps, tool rows, run
     *  cards) into the message flow at the current end. Used by
     *  the Phase 5 run rendering in MainActivity. */
    public void addRunView(View v) {
        if (v == null) return;
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        lp.setMargins(0, gap, 0, gap);
        if (v.getLayoutParams() == null) v.setLayoutParams(lp);
        messages.addView(v);
        scrollToBottom();
    }

    /** Removes a run view added with addRunView (0.36.144):
     *  the live surfaces (the speed pill, the write card)
     *  leave the flow when their moment ends. */
    public void removeRunView(View v) {
        if (v == null) return;
        messages.removeView(v);
    }

    /** The bottom slop, in dp, inside which the scroll
     *  counts as sitting at the live edge. */
    private static final int LIVE_EDGE_SLOP_DP = 48;

    /** True when the scroll sits at (or within the named
     *  slop of) the bottom of the message list. Measured
     *  against the list's own height, so an empty or short
     *  thread counts as at the edge. */
    private boolean isAtLiveEdge() {
        int range = messages.getHeight() - scroller.getHeight();
        if (range <= 0) return true;
        return scroller.getScrollY()
            >= range - UiTheme.dp(ctx, LIVE_EDGE_SLOP_DP);
    }

    public void setMetaListener(MetaListener l) {
        metaListener = l;
    }

    public void setVersionListener(VersionListener l) {
        versionListener = l;
    }

    private TextView bubble(boolean user) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        int gap = UiTheme.dp(ctx, 4);
        LinearLayout.LayoutParams lp;
        if (user) {
            // David ordered blue user bubbles in 0.29.0 so his
            // own messages stand apart from replies at a glance.
            t.setTextColor(UiTheme.COLOR_ON_ACCENT);
            t.setPadding(UiTheme.dp(ctx, 12), UiTheme.dp(ctx, 9),
                         UiTheme.dp(ctx, 12), UiTheme.dp(ctx, 9));
            t.setBackground(UiTheme.rounded(ctx,
                UiTheme.COLOR_USER_BUBBLE, UiTheme.RADIUS_BUBBLE));
            lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            lp.gravity = Gravity.RIGHT;
            lp.setMargins(UiTheme.dp(ctx, UiTheme.BUBBLE_INSET), gap, 0, gap);
        } else {
            // Plain full width reply text: no bubble fill, no
            // padding, no inset on either side.
            lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            lp.gravity = Gravity.LEFT;
            lp.setMargins(0, gap, 0, gap);
        }
        t.setLayoutParams(lp);
        messages.addView(t);
        bubbles.add(t);
        bubbleIsUser.add(user);
        bubbleMsgIndex.add(-1);
        if (user) {
            t.setOnLongClickListener(v -> {
                int bi = bubbles.indexOf(t);
                int mi = bi >= 0 && bi < bubbleMsgIndex.size()
                    ? bubbleMsgIndex.get(bi) : -1;
                if (mi >= 0 && userEditListener != null) {
                    userEditListener.onUserEdit(mi,
                        t.getText().toString());
                    return true;
                }
                return false;
            });
        }
        scrollToBottom();
        return t;
    }

    public void addUser(String text) {
        bubble(true).setText(FileAttach.splitForDisplay(text));
    }

    /** A user bubble bound to its stored message index, so
     *  a long press can offer the KG4 edit for that message. */
    public void addUser(String text, String mediaJson, int msgIndex) {
        TextView b = bubble(true);
        b.setText(FileAttach.splitForDisplay(text));
        int bi = bubbles.indexOf(b);
        if (bi >= 0) bubbleMsgIndex.set(bi, msgIndex);
        java.util.List<MediaItems.Item> items = MediaItems.parse(mediaJson);
        if (items.isEmpty()) return;
        View column = attachmentColumn(items);
        if (column != null) {
            messages.addView(column);
            scrollToBottom();
        }
    }

    /**
     * A user bubble with its attachments shown as content
     * boxes under the text (0.36.139): one box per item, in
     * the box of its kind (picture, PDF, sheet, file). An
     * item whose file is gone keeps the older plain chip,
     * which names it. The boxes are plain column views, not
     * bubbles, so find and copy keep reading only the
     * message text. The bubble text itself is folded
     * (FileAttach.splitForDisplay): a file attachment's inline
     * content blocks stay in the stored message for the model
     * and never render as a wall of file text here.
     */
    public void addUser(String text, String mediaJson) {
        bubble(true).setText(FileAttach.splitForDisplay(text));
        java.util.List<MediaItems.Item> items = MediaItems.parse(mediaJson);
        if (items.isEmpty()) return;
        View column = attachmentColumn(items);
        if (column != null) {
            messages.addView(column);
            scrollToBottom();
        }
    }

    /** One attachment chip: drawn icon, kind label, file name. */
    private View mediaChip(MediaItems.Item it) {
        LinearLayout chip = new LinearLayout(ctx);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setBackground(UiTheme.rounded(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_BUBBLE));
        int h = UiTheme.dp(ctx, 8);
        int v = UiTheme.dp(ctx, 4);
        chip.setPadding(h, v, h, v);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.leftMargin = UiTheme.dp(ctx, 4);
        chip.setLayoutParams(clp);
        chip.addView(UiTheme.iconView(ctx, MediaItems.kindIcon(it.kind),
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        TextView label = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        label.setText(" " + MediaItems.kindLabel(it.kind) + ": " + it.name);
        label.setSingleLine(true);
        label.setEllipsize(android.text.TextUtils.TruncateAt.END);
        label.setMaxWidth(UiTheme.dp(ctx, 220));
        chip.addView(label);
        return chip;
    }

    /** The column of attachment boxes under a user
     *  bubble, right-inset like the bubble itself. Null
     *  when no item produced anything. */
    private View attachmentColumn(List<MediaItems.Item> items) {
        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        clp.setMargins(UiTheme.dp(ctx, UiTheme.BUBBLE_INSET),
            0, 0, gap);
        col.setLayoutParams(clp);
        boolean any = false;
        for (MediaItems.Item it : items) {
            View box = attachmentBox(it);
            if (box == null) {
                // The naming chip keeps its own shape;
                // only real boxes take the column width.
                col.addView(mediaChip(it));
                any = true;
                continue;
            }
            LinearLayout.LayoutParams blp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            blp.topMargin = gap;
            box.setLayoutParams(blp);
            col.addView(box);
            any = true;
        }
        return any ? col : null;
    }

    /** One attachment's box, by its kind and its file's
     *  kind. Null when the item's file is not on disk:
     *  the caller falls back to the naming chip, because
     *  a box for a missing file would be a fake. */
    private View attachmentBox(MediaItems.Item it) {
        if (it.path == null || it.path.isEmpty()) return null;
        File file = new File(it.path);
        if (!file.isFile()) return null;
        if (MediaItems.KIND_IMAGE.equals(it.kind)) {
            return new PictureBoxView(ctx, file, it.name).view();
        }
        if (MediaItems.KIND_AUDIO.equals(it.kind)) {
            return new FileBoxView(ctx, file, it.name,
                "Audio").view();
        }
        Part part = filePart(file, it.name);
        return part.root;
    }

    /** The small caps app name label above an assistant reply. */
    private void addAssistantLabel() {
        TextView label = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, true);
        label.setText(ASSISTANT_LABEL);
        label.setAllCaps(true);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        lp.setMargins(0, gap, 0, 0);
        label.setLayoutParams(lp);
        messages.addView(label);
    }

    /** Adds the reply label and an empty reply view for streaming. */
    public TextView addAssistant() {
        addAssistantLabel();
        return bubble(false);
    }

    /** Sets a bubble's text; find and copy read the live text. */
    public void setBubbleText(TextView v, String text) {
        if (v != null) v.setText(text);
    }

    /**
     * Removes a streaming reply bubble and the label above
     * it (NG18, 0.36.35): a post-answer nudge retracted the
     * draft, so its bubble comes off the screen before the
     * corrected answer streams. A bubble that is not in
     * the column is left alone.
     */
    public void removeBubble(TextView v) {
        if (v == null) return;
        if (liveParts != null && v == liveBubble) {
            // The retracted draft was rendering live: its
            // parts go, and the label above the anchor
            // goes with them.
            int[] anchor = teardownLive();
            if (anchor[0] > 0) {
                android.view.View above =
                    messages.getChildAt(anchor[0] - 1);
                if (above instanceof TextView
                    && ASSISTANT_LABEL.equals(
                        ((TextView) above).getText().toString())) {
                    messages.removeViewAt(anchor[0] - 1);
                }
            }
            return;
        }
        int index = messages.indexOfChild(v);
        if (index < 0) return;
        messages.removeViewAt(index);
        if (index > 0) {
            android.view.View above = messages.getChildAt(index - 1);
            if (above instanceof TextView
                && ASSISTANT_LABEL.equals(((TextView) above).getText().toString())) {
                messages.removeViewAt(index - 1);
            }
        }
    }

    /** KG3: drops every view after the last user bubble:
     *  the latest reply, its speaker label, its meta row,
     *  and any run views. A regenerate replaces the latest
     *  reply in the stored thread, so the live column drops
     *  the old block before the replacement streams in;
     *  without this the two replies stack. Bubble
     *  bookkeeping is trimmed to the views that remain. */
    public void dropAfterLastUser() {
        int lastUserView = -1;
        for (int i = bubbles.size() - 1; i >= 0; i--) {
            if (Boolean.TRUE.equals(bubbleIsUser.get(i))) {
                lastUserView = messages.indexOfChild(bubbles.get(i));
                break;
            }
        }
        if (lastUserView < 0) return;
        while (messages.getChildCount() > lastUserView + 1) {
            messages.removeViewAt(lastUserView + 1);
        }
        for (int i = bubbles.size() - 1; i >= 0; i--) {
            if (messages.indexOfChild(bubbles.get(i)) < 0) {
                bubbles.remove(i);
                bubbleIsUser.remove(i);
            }
        }
        if (liveParts != null && !liveParts.isEmpty()
                && messages.indexOfChild(
                    liveParts.get(0).root) < 0) {
            // The trim took the live block with it; its
            // bubble entries went through the loop above.
            liveBubble = null;
            liveParts = null;
            liveGroups = null;
        }
        highlighted = -1;
        matches.clear();
    }

    // ---- Rich reply rendering (the content box family) --------

    /**
     * One rendered piece of a rich reply: a text run, or
     * one content box. root is the view in the column;
     * findView is the text view registered in the bubble
     * lists for find and copy; box is the box object
     * (CodeBlockView, SiteBoxView, or DiagramBoxView)
     * when the piece is a fenced block, so a live update
     * can grow it in place.
     */
    private static final class Part {
        View root;
        TextView findView;
        Object box;
        List<ReplySegments.Segment> group;
    }

    /**
     * Groups segments into render parts: each fenced
     * block and each file reference is a part of its
     * own; the text between them gathers into runs.
     * Whitespace-only runs render nothing and are
     * dropped, the way the renderer has always skipped
     * them.
     */
    private static List<List<ReplySegments.Segment>> groupSegments(
            List<ReplySegments.Segment> segments) {
        List<List<ReplySegments.Segment>> groups = new ArrayList<>();
        List<ReplySegments.Segment> run = null;
        for (ReplySegments.Segment seg : segments) {
            if (seg.kind == ReplySegments.Kind.CODE_BLOCK
                    || seg.kind == ReplySegments.Kind.FILE_REF) {
                if (run != null) {
                    groups.add(run);
                    run = null;
                }
                List<ReplySegments.Segment> single = new ArrayList<>();
                single.add(seg);
                groups.add(single);
            } else {
                if (run == null) run = new ArrayList<>();
                run.add(seg);
            }
        }
        if (run != null) groups.add(run);
        groups.removeIf(g -> {
            if (g.get(0).kind == ReplySegments.Kind.CODE_BLOCK
                    || g.get(0).kind
                        == ReplySegments.Kind.FILE_REF) {
                return false;
            }
            StringBuilder sb = new StringBuilder();
            for (ReplySegments.Segment s : g) sb.append(s.text);
            return sb.toString().trim().isEmpty();
        });
        return groups;
    }

    /** Builds the part for one group. A file reference
     *  whose file does not resolve falls back to a text
     *  run carrying the original matched text: the
     *  reference was only ever a candidate. */
    private Part buildPart(List<ReplySegments.Segment> group,
            boolean streaming) {
        ReplySegments.Segment first = group.get(0);
        Part part = new Part();
        part.group = group;
        if (first.kind == ReplySegments.Kind.CODE_BLOCK) {
            ContentBoxes.BoxKind kind =
                ContentBoxes.boxKindForBlock(
                    first.language, first.text);
            if (kind == ContentBoxes.BoxKind.SITE) {
                SiteBoxView box = new SiteBoxView(ctx,
                    first.text, first.open);
                part.box = box;
                part.root = box.view();
                part.findView = box.codeView();
            } else if (kind == ContentBoxes.BoxKind.DIAGRAM) {
                DiagramBoxView box = new DiagramBoxView(ctx,
                    first.text, first.open);
                part.box = box;
                part.root = box.view();
                part.findView = box.codeView();
            } else {
                CodeBlockView box = new CodeBlockView(ctx,
                    first.language, first.text, first.open);
                part.box = box;
                part.root = box.view();
                part.findView = box.codeView();
            }
            return part;
        }
        if (first.kind == ReplySegments.Kind.FILE_REF) {
            File file = resolveRef(first.refTarget);
            if (file != null) {
                return filePart(file, first.refLabel);
            }
            List<ReplySegments.Segment> plain = new ArrayList<>();
            plain.add(new ReplySegments.Segment(
                ReplySegments.Kind.TEXT, first.text, null));
            TextView tv = richTextView(plain);
            part.root = tv;
            part.findView = tv;
            return part;
        }
        TextView tv = richTextView(group);
        part.root = tv;
        part.findView = tv;
        return part;
    }

    /** Builds the file box part for a resolved file,
     *  by the file's kind. */
    private Part filePart(File file, String label) {
        Part part = new Part();
        String name = label == null || label.isEmpty()
            ? file.getName() : label;
        switch (ContentBoxes.fileKindFor(file.getName())) {
            case PICTURE: {
                PictureBoxView box =
                    new PictureBoxView(ctx, file, name);
                part.root = box.view();
                part.findView = box.nameView();
                break;
            }
            case PDF: {
                PdfBoxView box = new PdfBoxView(ctx, file, name);
                part.root = box.view();
                part.findView = box.nameView();
                break;
            }
            case SHEET: {
                SheetBoxView box =
                    new SheetBoxView(ctx, file, name);
                part.root = box.view();
                part.findView = box.nameView();
                break;
            }
            case DIAGRAM: {
                String svg = readTextCapped(file,
                    SVG_READ_CAP_BYTES);
                if (svg != null
                        && ContentBoxes.isSvgContent(svg)) {
                    DiagramBoxView box =
                        new DiagramBoxView(ctx, svg, false);
                    part.box = box;
                    part.root = box.view();
                    part.findView = box.codeView();
                } else {
                    FileBoxView box = new FileBoxView(ctx,
                        file, name, "Diagram");
                    part.root = box.view();
                    part.findView = box.nameView();
                }
                break;
            }
            default: {
                FileBoxView box = new FileBoxView(ctx, file,
                    name, fileKindLabel(file));
                part.root = box.view();
                part.findView = box.nameView();
                break;
            }
        }
        return part;
    }

    /** Plain-words kind label for the generic file box. */
    private static String fileKindLabel(File file) {
        String ext = ContentBoxes.extensionOf(file.getName());
        if ("mp3".equals(ext) || "wav".equals(ext)
                || "m4a".equals(ext) || "ogg".equals(ext)) {
            return "Audio";
        }
        if ("mp4".equals(ext) || "mov".equals(ext)
                || "webm".equals(ext)) {
            return "Video";
        }
        if ("zip".equals(ext)) return "Archive";
        if ("txt".equals(ext) || "md".equals(ext)) return "Text";
        if ("json".equals(ext) || "xml".equals(ext)) return "Data";
        if ("html".equals(ext) || "htm".equals(ext)) {
            return "Web page";
        }
        if ("apk".equals(ext)) return "App package";
        return "File";
    }

    /** The read cap for an SVG file's text: a diagram
     *  larger than this is a picture in a trench coat,
     *  and lands in the generic file box instead. */
    private static final int SVG_READ_CAP_BYTES = 256 * 1024;

    /** Reads a small text file whole (up to the cap);
     *  null when it will not read. */
    private static String readTextCapped(File file, int cap) {
        try {
            FileInputStream in = new FileInputStream(file);
            try {
                byte[] buf = new byte[cap];
                int total = 0;
                int got;
                while (total < buf.length
                        && (got = in.read(buf, total,
                            buf.length - total)) > 0) {
                    total += got;
                }
                return new String(buf, 0, total,
                    StandardCharsets.UTF_8);
            } finally {
                in.close();
            }
        } catch (Exception e) {
            Core.nativeDiag("chat log: text read failed for "
                + file.getPath() + ": " + e);
            return null;
        }
    }

    /**
     * Resolves a reply's file reference to a real file:
     * absolute as written, else against the app's files
     * folder (which covers the "workspace/..." and
     * "chat-media/..." shapes a reply names), else
     * against the workspace itself. Existence is the
     * whole test: a reference to nothing resolves to
     * nothing and the text stands.
     */
    private File resolveRef(String target) {
        if (target == null || target.isEmpty()) return null;
        File filesDir = ctx.getFilesDir();
        List<File> candidates = new ArrayList<>();
        if (target.startsWith("/")) {
            candidates.add(new File(target));
        }
        candidates.add(new File(filesDir, target));
        candidates.add(new File(
            new File(filesDir, "workspace"), target));
        for (File f : candidates) {
            if (f.isFile()) return f;
        }
        return null;
    }

    /** Inserts one part at the given column and bubble
     *  positions, with the family's spacing. */
    private void addPartAt(Part part, int viewIdx,
            int bubbleIdx) {
        if (part.root.getLayoutParams() == null) {
            LinearLayout.LayoutParams lp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            int gap = UiTheme.dp(ctx, 4);
            lp.setMargins(0, gap, 0, gap);
            part.root.setLayoutParams(lp);
        }
        messages.addView(part.root, viewIdx);
        bubbles.add(bubbleIdx, part.findView);
        bubbleIsUser.add(bubbleIdx, false);
        bubbleMsgIndex.add(bubbleIdx, -1);
    }

    /**
     * Renders a finished assistant reply in place of its
     * plain streaming view. ReplySegments splits the
     * text; inline code spans become monospace chips on
     * the surface color inside the flowing text, fenced
     * blocks become their content boxes (code, site,
     * diagram), and file references become file boxes
     * when the named file is really there. A reply with
     * nothing to box keeps its single plain view, so the
     * common case changes nothing.
     *
     * When the reply was rendered live while streaming,
     * its live parts are finalized through this same
     * call: torn down and rebuilt from the finished
     * text, so a stored thread and a just-finished one
     * render identically.
     */
    public void renderReply(TextView streaming, String finalText) {
        if (streaming == null) return;
        String text = finalText == null ? "" : finalText;
        List<ReplySegments.Segment> segments =
            ReplySegments.parse(text);
        boolean live = liveParts != null
            && liveBubble == streaming;
        if (!ReplySegments.hasCode(segments)) {
            if (live) {
                int[] anchor = teardownLive();
                reinsertPlainBubble(streaming, anchor);
            }
            setBubbleText(streaming, text);
            return;
        }
        int viewIdx;
        int bubbleIdx;
        if (live) {
            int[] anchor = teardownLive();
            viewIdx = anchor[0];
            bubbleIdx = anchor[1];
        } else {
            bubbleIdx = bubbles.indexOf(streaming);
            viewIdx = messages.indexOfChild(streaming);
            if (bubbleIdx < 0 || viewIdx < 0) {
                setBubbleText(streaming, text);
                return;
            }
            messages.removeViewAt(viewIdx);
            bubbles.remove(bubbleIdx);
            bubbleIsUser.remove(bubbleIdx);
            if (bubbleIdx < bubbleMsgIndex.size()) {
                bubbleMsgIndex.remove(bubbleIdx);
            }
            highlighted = -1;
        }
        List<List<ReplySegments.Segment>> groups =
            groupSegments(segments);
        int insertView = viewIdx;
        int insertBubble = bubbleIdx;
        for (List<ReplySegments.Segment> group : groups) {
            addPartAt(buildPart(group, false),
                insertView, insertBubble);
            insertView++;
            insertBubble++;
        }
        scrollToBottom();
    }

    // ---- Live rendering (streaming) ---------------------------

    /** The live block's state while a reply streams:
     *  the streaming bubble it replaced, where its
     *  parts sit in the column and the bubble lists,
     *  and the groups they were built from. Null parts
     *  means no live block: the reply is plain text on
     *  its bubble, the way streaming has always been
     *  for code-free replies. */
    private TextView liveBubble;
    private List<Part> liveParts;
    private List<List<ReplySegments.Segment>> liveGroups;
    private int liveViewIndex;
    private int liveBubbleIndex;

    /**
     * Renders a streaming reply piece. Code-free text
     * stays on the plain bubble. Once a fence or a file
     * reference appears, the bubble converts into live
     * parts and later pieces grow them in place: a code
     * box fills line by line under its Writing note, and
     * nothing raw ever floods the chat. A piece whose
     * structure no longer matches the built parts (a
     * fence language arriving late, a span closing)
     * rebuilds the block at the same anchor.
     */
    public void renderStreaming(TextView streaming,
            String textSoFar) {
        if (streaming == null) return;
        String text = textSoFar == null ? "" : textSoFar;
        List<ReplySegments.Segment> segments =
            ReplySegments.parseStreaming(text);
        if (!ReplySegments.hasCode(segments)) {
            if (liveParts != null && liveBubble == streaming) {
                int[] anchor = teardownLive();
                reinsertPlainBubble(streaming, anchor);
            }
            setBubbleText(streaming, text);
            return;
        }
        List<List<ReplySegments.Segment>> groups =
            groupSegments(segments);
        if (liveParts == null || liveBubble != streaming) {
            if (liveParts != null && liveBubble != streaming) {
                // A live block for some other bubble was
                // never finalized (the flows finalize
                // before the next reply starts, so this
                // is a seat belt): put its bubble back
                // before converting this one.
                TextView stale = liveBubble;
                int[] staleAnchor = teardownLive();
                reinsertPlainBubble(stale, staleAnchor);
            }
            int bubbleIdx = bubbles.indexOf(streaming);
            int viewIdx = messages.indexOfChild(streaming);
            if (bubbleIdx < 0 || viewIdx < 0) {
                setBubbleText(streaming, text);
                return;
            }
            messages.removeViewAt(viewIdx);
            bubbles.remove(bubbleIdx);
            bubbleIsUser.remove(bubbleIdx);
            if (bubbleIdx < bubbleMsgIndex.size()) {
                bubbleMsgIndex.remove(bubbleIdx);
            }
            highlighted = -1;
            liveBubble = streaming;
            liveViewIndex = viewIdx;
            liveBubbleIndex = bubbleIdx;
            liveParts = new ArrayList<>();
            for (List<ReplySegments.Segment> group : groups) {
                Part part = buildPart(group, true);
                addPartAt(part, liveViewIndex + liveParts.size(),
                    liveBubbleIndex + liveParts.size());
                liveParts.add(part);
            }
            liveGroups = groups;
        } else if (canUpdateLive(groups)) {
            for (int i = 0; i < groups.size(); i++) {
                updatePart(liveParts.get(i), groups.get(i));
            }
            liveGroups = groups;
        } else {
            teardownLivePartsOnly();
            liveParts = new ArrayList<>();
            for (List<ReplySegments.Segment> group : groups) {
                Part part = buildPart(group, true);
                addPartAt(part, liveViewIndex + liveParts.size(),
                    liveBubbleIndex + liveParts.size());
                liveParts.add(part);
            }
            liveGroups = groups;
        }
        scrollToBottom();
    }

    /** True when the new groups have the same shape as
     *  the built parts, so each part can be updated in
     *  place: same count, and per group the same kind,
     *  the same box class for a block, the same target
     *  for a reference, the same span kinds for a run. */
    private boolean canUpdateLive(
            List<List<ReplySegments.Segment>> groups) {
        if (liveGroups == null
                || groups.size() != liveGroups.size()) {
            return false;
        }
        for (int i = 0; i < groups.size(); i++) {
            List<ReplySegments.Segment> next = groups.get(i);
            List<ReplySegments.Segment> built = liveGroups.get(i);
            ReplySegments.Segment n0 = next.get(0);
            ReplySegments.Segment b0 = built.get(0);
            if (n0.kind != b0.kind) return false;
            if (n0.kind == ReplySegments.Kind.CODE_BLOCK) {
                Object box = liveParts.get(i).box;
                ContentBoxes.BoxKind want =
                    ContentBoxes.boxKindForBlock(
                        n0.language, n0.text);
                if (want == ContentBoxes.BoxKind.SITE
                        && !(box instanceof SiteBoxView)) {
                    return false;
                }
                if (want == ContentBoxes.BoxKind.DIAGRAM
                        && !(box instanceof DiagramBoxView)) {
                    return false;
                }
                if (want == ContentBoxes.BoxKind.CODE
                        && !(box instanceof CodeBlockView)) {
                    return false;
                }
            } else if (n0.kind
                    == ReplySegments.Kind.FILE_REF) {
                String a = n0.refTarget == null
                    ? "" : n0.refTarget;
                String b = b0.refTarget == null
                    ? "" : b0.refTarget;
                if (!a.equals(b)) return false;
            } else {
                if (next.size() != built.size()) return false;
                for (int j = 0; j < next.size(); j++) {
                    if (next.get(j).kind != built.get(j).kind) {
                        return false;
                    }
                }
            }
        }
        return true;
    }

    /** Grows one live part from its new group. */
    private void updatePart(Part part,
            List<ReplySegments.Segment> group) {
        ReplySegments.Segment first = group.get(0);
        if (part.box instanceof CodeBlockView) {
            ((CodeBlockView) part.box)
                .setCode(first.text, first.open);
        } else if (part.box instanceof SiteBoxView) {
            ((SiteBoxView) part.box)
                .setHtml(first.text, first.open);
        } else if (part.box instanceof DiagramBoxView) {
            ((DiagramBoxView) part.box)
                .setSvg(first.text, first.open);
        } else if (part.findView != null
                && first.kind != ReplySegments.Kind.FILE_REF) {
            fillRichText(part.findView, group);
        }
        part.group = group;
    }

    /** Removes the live parts' views and bubble
     *  entries; the live state itself is kept, so a
     *  rebuild can reuse the anchor. */
    private void teardownLivePartsOnly() {
        if (liveParts == null) return;
        for (Part part : liveParts) {
            messages.removeView(part.root);
        }
        for (int i = liveParts.size() - 1; i >= 0; i--) {
            int idx = liveBubbleIndex + i;
            if (idx >= 0 && idx < bubbles.size()) {
                bubbles.remove(idx);
                bubbleIsUser.remove(idx);
                if (idx < bubbleMsgIndex.size()) {
                    bubbleMsgIndex.remove(idx);
                }
            }
        }
        liveParts = null;
        liveGroups = null;
    }

    /** Tears the whole live block down and returns its
     *  anchor (view index, bubble index): where the
     *  reply's content sat, for whatever replaces it. */
    private int[] teardownLive() {
        int[] anchor = {liveViewIndex, liveBubbleIndex};
        teardownLivePartsOnly();
        liveBubble = null;
        liveViewIndex = 0;
        liveBubbleIndex = 0;
        highlighted = -1;
        return anchor;
    }

    /** Puts a detached streaming bubble back at an
     *  anchor, for a live block that ended plain. */
    private void reinsertPlainBubble(TextView streaming,
            int[] anchor) {
        messages.addView(streaming, anchor[0]);
        bubbles.add(anchor[1], streaming);
        bubbleIsUser.add(anchor[1], false);
        bubbleMsgIndex.add(anchor[1], -1);
    }

    /**
     * One plain text view for a run of text and inline code
     * segments: text flows normally, each inline code span is
     * monospace on a surface color chip background.
     */
    private TextView richTextView(List<ReplySegments.Segment> run) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.LEFT;
        int gap = UiTheme.dp(ctx, 4);
        lp.setMargins(0, gap, 0, gap);
        t.setLayoutParams(lp);
        fillRichText(t, run);
        return t;
    }

    /** (Re)fills a text view from a run of segments:
     *  the live update road for a growing text run. */
    private void fillRichText(TextView t,
            List<ReplySegments.Segment> run) {
        SpannableStringBuilder sb = new SpannableStringBuilder();
        for (ReplySegments.Segment seg : run) {
            int start = sb.length();
            sb.append(seg.text);
            if (seg.kind == ReplySegments.Kind.INLINE_CODE) {
                sb.setSpan(new TypefaceSpan("monospace"), start, sb.length(),
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                sb.setSpan(new BackgroundColorSpan(UiTheme.COLOR_SURFACE),
                    start, sb.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            if (seg.kind == ReplySegments.Kind.BOLD) {
                sb.setSpan(new android.text.style.StyleSpan(
                    android.graphics.Typeface.BOLD), start, sb.length(),
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
        }
        t.setText(sb);
    }

    // ---- Meta row -------------------------------------------------

    private View metaButton(int resId, View.OnClickListener click) {
        LinearLayout box = new LinearLayout(ctx);
        box.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.ICON_BTN);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        box.addView(UiTheme.iconView(ctx, resId, UiTheme.ICON_GLYPH,
            UiTheme.COLOR_MUTED));
        box.setOnClickListener(click);
        return box;
    }

    /**
     * The Save toggle in the meta row: the drawn bookmark
     * glyph (ic_book), in the same action row as copy, speak,
     * and details, the way the harness puts its save button
     * beside copy and speak in the reply action row. State is
     * read from SavedStore for this reply's (thread, tsMs)
     * identity at render; tapping saves this reply's text
     * under the thread's current title, or removes the record
     * when it is already saved, and the glyph updates in place
     * (accent tint while saved, muted while not). Only
     * assistant replies carry a meta row, so user messages
     * never get the action.
     */
    private View saveButton(final MetaInfo info) {
        LinearLayout box = new LinearLayout(ctx);
        box.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.ICON_BTN);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        final boolean[] saved = {
            SavedStore.isSaved(ctx, info.saveThreadId, info.saveAnsweredMs)};
        final ImageView icon = UiTheme.iconView(ctx, R.drawable.ic_book,
            UiTheme.ICON_GLYPH,
            saved[0] ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED);
        box.addView(icon);
        box.setContentDescription(saved[0]
            ? "Remove saved answer" : "Save answer");
        box.setOnClickListener(v -> {
            if (saved[0]) {
                SavedStore.remove(ctx, SavedStore.idFor(
                    info.saveThreadId, info.saveAnsweredMs));
                Core.nativeDiag("saved: answer removed "
                    + SavedStore.idFor(info.saveThreadId, info.saveAnsweredMs));
            } else {
                SavedStore.saveAnswer(ctx, info.saveThreadId,
                    info.saveThreadTitle == null ? "" : info.saveThreadTitle,
                    info.copyText == null ? "" : info.copyText,
                    info.saveAnsweredMs);
                Core.nativeDiag("saved: answer saved "
                    + SavedStore.idFor(info.saveThreadId, info.saveAnsweredMs));
            }
            saved[0] = SavedStore.isSaved(ctx, info.saveThreadId,
                info.saveAnsweredMs);
            icon.setColorFilter(saved[0]
                ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED);
            box.setContentDescription(saved[0]
                ? "Remove saved answer" : "Save answer");
            Toast.makeText(ctx, saved[0] ? "Saved" : "Removed",
                Toast.LENGTH_SHORT).show();
        });
        return box;
    }

    /** Adds the meta row under the most recent bubble. */
    public void addMeta(final MetaInfo info) {
        if (info == null) return;
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        rowLp.setMargins(0, gap, 0, gap);
        row.setLayoutParams(rowLp);

        row.addView(metaButton(R.drawable.ic_copy, v -> {
            ClipboardManager cm = (ClipboardManager)
                ctx.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText(
                    "chat reply", info.copyText == null ? "" : info.copyText));
            }
            Toast.makeText(ctx, "Copied", Toast.LENGTH_SHORT).show();
        }));
        row.addView(metaButton(R.drawable.ic_speak, v -> {
            if (metaListener != null) {
                metaListener.onSpeak(info.copyText == null
                    ? "" : info.copyText);
            }
        }));
        row.addView(metaButton(R.drawable.ic_dots_h, v -> {
            if (metaListener != null) {
                metaListener.onDetails(info.detail == null ? "" : info.detail);
            }
        }));
        if (info.forkThreadId != null && !info.forkThreadId.isEmpty()
                && info.forkIndex >= 0) {
            View forkBtn = metaButton(R.drawable.ic_branch, v -> {
                if (metaListener != null) {
                    metaListener.onFork(info.forkThreadId, info.forkIndex);
                }
            });
            forkBtn.setContentDescription("Fork conversation from here");
            row.addView(forkBtn);
        }
        if (info.saveThreadId != null && !info.saveThreadId.isEmpty()
                && info.saveAnsweredMs > 0) {
            row.addView(saveButton(info));
        } else {
            Core.nativeDiag("meta row: reply has no save identity"
                + " (thread or message time missing), Save action skipped");
        }

        LinearLayout right = new LinearLayout(ctx);
        right.setOrientation(LinearLayout.VERTICAL);
        right.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView time = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        time.setText(info.timeLine == null ? "" : info.timeLine);
        time.setGravity(Gravity.RIGHT);
        right.addView(time);
        TextView model = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        model.setText(info.modelLine == null ? "" : info.modelLine);
        model.setGravity(Gravity.RIGHT);
        right.addView(model);
        row.addView(right);

        messages.addView(row);
        addPillRow(info);
        if (info.versionActions) {
            addVersionRow(info);
        }
        scrollToBottom();
    }

    /**
     * The version row under the latest reply's meta row
     * (KG3): the Regenerate and Retry with another model
     * actions, and, when the turn holds two or more
     * versions, the switcher (previous and next buttons
     * around the count label). The switch math is
     * AnswerVersionSwitch's; this row only renders its
     * answers and reports taps to the version listener.
     * The buttons at either end dim and stop answering
     * when there is no version that way, the same end
     * honesty the original's switcher keeps.
     */
    private void addVersionRow(final MetaInfo info) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        rowLp.setMargins(0, gap, 0, gap);
        row.setLayoutParams(rowLp);

        row.addView(versionButton(info.regenerateLabel, v -> {
            if (versionListener != null) versionListener.onRegenerate();
        }));
        row.addView(versionButton(info.retryModelLabel, v -> {
            if (versionListener != null) versionListener.onRetryWithModel();
        }));

        messages.addView(row);

        final java.util.List<String> ids = info.versionIds;
        if (ids != null && ids.size() >= 2 && info.currentVersionId != null
                && AnswerVersionSwitch.position(ids, info.currentVersionId) >= 0) {
            // The switcher gets its own row under the
            // actions: on a phone-width column the two
            // action pills leave no room beside them, and a
            // switcher squeezed in there wraps its count
            // label a letter at a time (seen on the 0.36.65
            // emulator proof). Full width here: previous
            // button, the count label taking the middle,
            // next button.
            int pos = AnswerVersionSwitch.position(ids, info.currentVersionId);
            LinearLayout switcher = new LinearLayout(ctx);
            switcher.setOrientation(LinearLayout.HORIZONTAL);
            switcher.setGravity(Gravity.CENTER_VERTICAL);
            LinearLayout.LayoutParams swLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            swLp.setMargins(0, 0, 0, gap);
            switcher.setLayoutParams(swLp);
            TextView prev = versionButton("\u2039", v -> {
                String target = AnswerVersionSwitch.step(
                    ids, info.currentVersionId, -1);
                if (target != null && versionListener != null) {
                    versionListener.onSwitchVersion(target);
                }
            });
            prev.setContentDescription(info.versionPreviousLabel);
            prev.setEnabled(AnswerVersionSwitch.hasPrevious(
                ids, info.currentVersionId));
            prev.setAlpha(prev.isEnabled() ? 1f : 0.4f);
            switcher.addView(prev);
            TextView count = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
                UiTheme.COLOR_MUTED, false);
            count.setText(AnswerVersionSwitch.label(
                info.versionCountFormat, pos, ids.size()));
            count.setGravity(Gravity.CENTER);
            count.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            switcher.addView(count);
            TextView next = versionButton("\u203A", v -> {
                String target = AnswerVersionSwitch.step(
                    ids, info.currentVersionId, 1);
                if (target != null && versionListener != null) {
                    versionListener.onSwitchVersion(target);
                }
            });
            next.setContentDescription(info.versionNextLabel);
            next.setEnabled(AnswerVersionSwitch.hasNext(
                ids, info.currentVersionId));
            next.setAlpha(next.isEnabled() ? 1f : 0.4f);
            switcher.addView(next);
            messages.addView(switcher);
        }
    }

    /** One tappable text button of the version row: the
     *  label on the surface pill shape the meta pills use. */
    private TextView versionButton(String label, View.OnClickListener click) {
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_TEXT, false);
        b.setText(label == null ? "" : label);
        b.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SURFACE));
        b.setPadding(UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP),
            UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.rightMargin = UiTheme.dp(ctx, PILL_TEXT_GAP_DP);
        b.setLayoutParams(lp);
        b.setOnClickListener(click);
        return b;
    }

    /**
     * The second row under the meta row: one left aligned pill
     * carrying a value we truly have for this reply, and under
     * it the cache pill and its card when the reply's run
     * recorded per-request usage rows (0.36.145). There is no
     * speed pill: no measured speed exists for a reply, so no
     * such number is rendered. The cache pill renders only
     * from rows the door itself reported; no rows, no pill.
     */
    private void addPillRow(MetaInfo info) {
        if (info.pillLine == null || info.pillLine.isEmpty()) {
            addCacheBlock(info);
            return;
        }
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        rowLp.setMargins(0, gap, 0, gap);
        row.setLayoutParams(rowLp);

        LinearLayout pill = new LinearLayout(ctx);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER_VERTICAL);
        pill.setBackground(UiTheme.pill(ctx, UiTheme.COLOR_SURFACE));
        pill.setPadding(UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP),
            UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP));
        pill.addView(UiTheme.iconView(ctx, R.drawable.ic_clock,
            PILL_ICON_DP, UiTheme.COLOR_MUTED));
        TextView value = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        value.setText(info.pillLine);
        LinearLayout.LayoutParams vlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        vlp.leftMargin = UiTheme.dp(ctx, PILL_TEXT_GAP_DP);
        value.setLayoutParams(vlp);
        pill.addView(value);
        row.addView(pill);

        messages.addView(row);
        addCacheBlock(info);
    }

    /**
     * The cache pill and its expansion card under the pill
     * row (0.36.145), from the reply's recorded usage rows.
     * Renders nothing when the reply carries no rows or
     * none of them reported usable cache counts.
     */
    private void addCacheBlock(MetaInfo info) {
        if (info.cacheRows == null || info.cacheRows.length() == 0) return;
        View cache = net.itak.phoneagent.runui.CacheFooter.fromRows(
            ctx, info.cacheRows, info.cacheRunning);
        if (cache != null) messages.addView(cache);
    }

    // ---- Find in chat ----------------------------------------------

    /**
     * Collects the bubbles whose live text contains the query,
     * case-insensitive, in order. Returns the match count.
     */
    public int findAll(String query) {
        restoreHighlight();
        matches.clear();
        if (query == null || query.isEmpty()) return 0;
        String needle = query.toLowerCase(Locale.US);
        for (int i = 0; i < bubbles.size(); i++) {
            CharSequence t = bubbles.get(i).getText();
            if (t != null && t.toString().toLowerCase(Locale.US).contains(needle)) {
                matches.add(i);
            }
        }
        return matches.size();
    }

    public int matchCount() {
        return matches.size();
    }

    /** Highlights match i (an index into the match list) and scrolls to it. */
    public void showMatch(int i) {
        if (i < 0 || i >= matches.size()) return;
        restoreHighlight();
        int idx = matches.get(i);
        highlighted = idx;
        bubbles.get(idx).setBackground(UiTheme.rounded(ctx,
            UiTheme.COLOR_WARNING_BG, UiTheme.RADIUS_BUBBLE));
        final TextView target = bubbles.get(idx);
        scroller.post(() -> scroller.smoothScrollTo(0, target.getTop()));
    }

    /**
     * Highlights the bubble at `index` (a message index in the
     * thread) with the find highlight and scrolls to it, the
     * same settle showMatch performs for a find match. A no-op
     * when the index is out of range.
     */
    public void scrollToMessage(int index) {
        if (index < 0 || index >= bubbles.size()) return;
        restoreHighlight();
        highlighted = index;
        bubbles.get(index).setBackground(UiTheme.rounded(ctx,
            UiTheme.COLOR_WARNING_BG, UiTheme.RADIUS_BUBBLE));
        final TextView target = bubbles.get(index);
        scroller.post(() -> scroller.smoothScrollTo(0, target.getTop()));
    }

    public void clearFind() {
        matches.clear();
        for (int i = 0; i < bubbles.size(); i++) restoreBubble(i);
        highlighted = -1;
    }

    private void restoreHighlight() {
        if (highlighted >= 0 && highlighted < bubbles.size()) {
            restoreBubble(highlighted);
        }
        highlighted = -1;
    }

    private void restoreBubble(int i) {
        boolean user = bubbleIsUser.get(i);
        if (user) {
            bubbles.get(i).setBackground(UiTheme.rounded(ctx,
                UiTheme.COLOR_USER_BUBBLE, UiTheme.RADIUS_BUBBLE));
        } else {
            // Assistant replies are plain text with no fill.
            bubbles.get(i).setBackground(null);
        }
    }

    public void scrollToBottom() {
        scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
    }
}

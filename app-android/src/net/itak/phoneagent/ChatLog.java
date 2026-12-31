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

    /** The bottom slop, in dp, inside which the scroll
     *  counts as sitting at the live edge. */
    private static final int LIVE_EDGE_SLOP_DP = 48;

    /**
     * Adds a mode switch divider (0.36.131): one centered
     * muted line of plain words with a rule on each side,
     * appended at the current end of the thread. It is not
     * a bubble: it joins neither bubble list, so find,
     * meta rows, and version actions never see it.
     *
     * The scroll is preserved: a reader sitting up in the
     * history keeps the exact position, and only a reader
     * already at the live edge follows the divider into
     * view, the way every chat surface treats its newest
     * line.
     */
    public void addDivider(String text) {
        if (text == null || text.isEmpty()) return;
        boolean atBottom = isAtLiveEdge();
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 8);
        rlp.setMargins(0, gap, 0, gap);
        row.setLayoutParams(rlp);
        row.addView(dividerRule(), new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView label = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        label.setText(text);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        llp.rightMargin = UiTheme.dp(ctx, UiTheme.GAP);
        label.setLayoutParams(llp);
        row.addView(label);
        row.addView(dividerRule(), new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        messages.addView(row);
        if (atBottom) scrollToBottom();
    }

    private View dividerRule() {
        View rule = new View(ctx);
        rule.setBackgroundColor(UiTheme.COLOR_EDGE);
        rule.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(ctx, 1)));
        return rule;
    }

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
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.RIGHT);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        rlp.setMargins(UiTheme.dp(ctx, UiTheme.BUBBLE_INSET), 0, 0, gap);
        row.setLayoutParams(rlp);
        for (MediaItems.Item it : items) {
            row.addView(mediaChip(it));
        }
        messages.addView(row);
        scrollToBottom();
    }

    /**
     * A user bubble with its attachments shown as chips under
     * the text: one chip per item, drawn kind icon plus the
     * kind label and the file name. The chips are a plain row
     * view, not a bubble, so find and copy keep reading only
     * the message text. The bubble text itself is folded
     * (FileAttach.splitForDisplay): a file attachment's inline
     * content blocks stay in the stored message for the model
     * and never render as a wall of file text here.
     */
    public void addUser(String text, String mediaJson) {
        bubble(true).setText(FileAttach.splitForDisplay(text));
        java.util.List<MediaItems.Item> items = MediaItems.parse(mediaJson);
        if (items.isEmpty()) return;
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.RIGHT);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        int gap = UiTheme.dp(ctx, 4);
        rlp.setMargins(UiTheme.dp(ctx, UiTheme.BUBBLE_INSET), 0, 0, gap);
        row.setLayoutParams(rlp);
        for (MediaItems.Item it : items) {
            row.addView(mediaChip(it));
        }
        messages.addView(row);
        scrollToBottom();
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
        highlighted = -1;
        matches.clear();
    }

    // ---- Rich reply rendering (finished replies only) -----------

    /**
     * Renders a finished assistant reply in place of its plain
     * streaming view. ReplySegments splits the text; inline code
     * spans become monospace chips on the surface color inside
     * the flowing text, and fenced blocks become CodeBlockView
     * cards. A reply with no code keeps its single plain view, so
     * the common case changes nothing. A malformed reply (an
     * unclosed fence) parses back to one plain text segment and
     * also keeps the single plain view, full text intact.
     *
     * Streaming pieces never come through here: they stay plain
     * text on the streaming view and are re-rendered rich only
     * when the reply completes, or when a stored thread is
     * restored through this same call.
     */
    public void renderReply(TextView streaming, String finalText) {
        if (streaming == null) return;
        String text = finalText == null ? "" : finalText;
        List<ReplySegments.Segment> segments = ReplySegments.parse(text);
        if (!ReplySegments.hasCode(segments)) {
            setBubbleText(streaming, text);
            return;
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

        int insertView = viewIdx;
        int insertBubble = bubbleIdx;
        int gap = UiTheme.dp(ctx, 4);
        int i = 0;
        while (i < segments.size()) {
            ReplySegments.Segment seg = segments.get(i);
            if (seg.kind == ReplySegments.Kind.CODE_BLOCK) {
                CodeBlockView card = new CodeBlockView(ctx, seg.language, seg.text);
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
                lp.setMargins(0, gap, 0, gap);
                card.view().setLayoutParams(lp);
                messages.addView(card.view(), insertView);
                insertView++;
                bubbles.add(insertBubble, card.codeView());
                bubbleIsUser.add(insertBubble, false);
                bubbleMsgIndex.add(insertBubble, -1);
                insertBubble++;
                i++;
            } else {
                List<ReplySegments.Segment> run = new ArrayList<>();
                StringBuilder runText = new StringBuilder();
                while (i < segments.size()
                        && segments.get(i).kind != ReplySegments.Kind.CODE_BLOCK) {
                    run.add(segments.get(i));
                    runText.append(segments.get(i).text);
                    i++;
                }
                if (runText.toString().trim().isEmpty()) continue;
                TextView tv = richTextView(run);
                messages.addView(tv, insertView);
                insertView++;
                bubbles.add(insertBubble, tv);
                bubbleIsUser.add(insertBubble, false);
                bubbleMsgIndex.add(insertBubble, -1);
                insertBubble++;
            }
        }
        scrollToBottom();
    }

    /**
     * One plain text view for a run of text and inline code
     * segments: text flows normally, each inline code span is
     * monospace on a surface color chip background.
     */
    private TextView richTextView(List<ReplySegments.Segment> run) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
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
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.gravity = Gravity.LEFT;
        int gap = UiTheme.dp(ctx, 4);
        lp.setMargins(0, gap, 0, gap);
        t.setLayoutParams(lp);
        return t;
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
     * carrying a value we truly have for this reply. There is no
     * speed pill and no cache pill: the local bridge reports
     * neither a token count nor a cache figure, so no such
     * number is rendered. No pillLine, no row.
     */
    private void addPillRow(MetaInfo info) {
        if (info.pillLine == null || info.pillLine.isEmpty()) return;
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

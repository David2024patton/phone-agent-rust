package net.itak.phoneagent;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The chat message list: a scrolling column of bubbles. User
 * bubbles sit right on the accent color; assistant bubbles sit
 * left on the surface color. This class owns only the message
 * views; MainActivity owns what goes in them.
 *
 * It also owns the meta row under an assistant bubble (copy,
 * speak, details, plus time and model lines), and find-in-chat
 * search over the live bubble texts, with one highlighted match.
 */
public class ChatLog {

    /** Facts shown in and under one assistant reply's meta row. */
    public static final class MetaInfo {
        public String timeLine;
        public String modelLine;
        public String detail;
        public String copyText;
    }

    public interface MetaListener {
        void onSpeak();
        void onDetails(String detail);
    }

    private final ScrollView scroller;
    private final LinearLayout messages;
    private final Context ctx;
    private final List<TextView> bubbles = new ArrayList<>();
    private final List<Boolean> bubbleIsUser = new ArrayList<>();
    private final List<Integer> matches = new ArrayList<>();
    private int highlighted = -1;
    private MetaListener metaListener;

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

    public void setMetaListener(MetaListener l) {
        metaListener = l;
    }

    private TextView bubble(boolean user) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            user ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_TEXT, false);
        t.setPadding(UiTheme.dp(ctx, 12), UiTheme.dp(ctx, 9),
                     UiTheme.dp(ctx, 12), UiTheme.dp(ctx, 9));
        t.setBackground(UiTheme.rounded(ctx,
            user ? UiTheme.COLOR_USER_BUBBLE : UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_BUBBLE));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.gravity = user ? Gravity.RIGHT : Gravity.LEFT;
        int inset = UiTheme.dp(ctx, UiTheme.BUBBLE_INSET);
        int gap = UiTheme.dp(ctx, 4);
        if (user) lp.setMargins(inset, gap, 0, gap);
        else lp.setMargins(0, gap, inset, gap);
        t.setLayoutParams(lp);
        messages.addView(t);
        bubbles.add(t);
        bubbleIsUser.add(user);
        scrollToBottom();
        return t;
    }

    public void addUser(String text) {
        bubble(true).setText(text);
    }

    /** Adds an empty assistant bubble and returns it for streaming. */
    public TextView addAssistant() {
        return bubble(false);
    }

    /** Sets a bubble's text; find and copy read the live text. */
    public void setBubbleText(TextView v, String text) {
        if (v != null) v.setText(text);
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
        rowLp.setMargins(0, gap, UiTheme.dp(ctx, UiTheme.BUBBLE_INSET), gap);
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
            if (metaListener != null) metaListener.onSpeak();
        }));
        row.addView(metaButton(R.drawable.ic_dots_h, v -> {
            if (metaListener != null) {
                metaListener.onDetails(info.detail == null ? "" : info.detail);
            }
        }));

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
        scrollToBottom();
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
        bubbles.get(i).setBackground(UiTheme.rounded(ctx,
            user ? UiTheme.COLOR_USER_BUBBLE : UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_BUBBLE));
    }

    public void scrollToBottom() {
        scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
    }
}

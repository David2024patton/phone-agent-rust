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
 * The chat message list: a scrolling column of messages. User
 * messages sit right in a neutral grey bubble; assistant replies
 * are plain full width text under a small caps app name label,
 * with no bubble fill and no inset. This class owns only the
 * message views; MainActivity owns what goes in them.
 *
 * It also owns the meta row under an assistant reply (copy,
 * speak, details, plus time and model lines) and the second
 * pill row under it, and find-in-chat search over the live
 * message texts, with one highlighted match.
 */
public class ChatLog {

    private static final String ASSISTANT_LABEL = "AlphaAide";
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
         * Optional second row pill text, left aligned. Set only
         * when the value is a number we truly have for this reply
         * (a measured duration); leave null when it is not, for
         * example on a restored thread, and no pill row renders.
         */
        public String pillLine;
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
            UiTheme.COLOR_TEXT, false);
        int gap = UiTheme.dp(ctx, 4);
        LinearLayout.LayoutParams lp;
        if (user) {
            // Neutral grey bubble, dark theme surface with the
            // primary text color. The accent color is reserved
            // for controls, never for the user bubble fill.
            t.setPadding(UiTheme.dp(ctx, 12), UiTheme.dp(ctx, 9),
                         UiTheme.dp(ctx, 12), UiTheme.dp(ctx, 9));
            t.setBackground(UiTheme.rounded(ctx,
                UiTheme.COLOR_SURFACE, UiTheme.RADIUS_BUBBLE));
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
        scrollToBottom();
        return t;
    }

    public void addUser(String text) {
        bubble(true).setText(text);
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
        addPillRow(info);
        scrollToBottom();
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
                UiTheme.COLOR_SURFACE, UiTheme.RADIUS_BUBBLE));
        } else {
            // Assistant replies are plain text with no fill.
            bubbles.get(i).setBackground(null);
        }
    }

    public void scrollToBottom() {
        scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
    }
}

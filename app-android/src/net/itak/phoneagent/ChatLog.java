package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The chat message list: a scrolling column of bubbles. User
 * bubbles sit right on the accent color; assistant bubbles sit
 * left on the surface color. This class owns only the message
 * views; MainActivity owns what goes in them.
 */
public class ChatLog {
    private final ScrollView scroller;
    private final LinearLayout messages;
    private final Context ctx;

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

    public void scrollToBottom() {
        scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
    }
}

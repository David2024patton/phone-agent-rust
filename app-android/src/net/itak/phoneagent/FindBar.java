package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The find-in-chat bar: a search field over the ChatLog bubbles,
 * a match count, previous and next buttons that cycle with
 * wraparound, and a close button that clears the highlight and
 * hides the bar. Sits above the composer, hidden until shown.
 */
public class FindBar {
    private final Activity act;
    private final ChatLog log;
    private final LinearLayout root;
    private final EditText edit;
    private final TextView count;
    private int current = 0;
    private int total = 0;

    public FindBar(Activity act, ChatLog log) {
        this.act = act;
        this.log = log;

        root = new LinearLayout(act);
        root.setOrientation(LinearLayout.HORIZONTAL);
        root.setGravity(Gravity.CENTER_VERTICAL);
        root.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_INPUT));
        int pad = UiTheme.dp(act, 6);
        root.setPadding(pad, pad, pad, pad);
        root.setVisibility(View.GONE);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.bottomMargin = UiTheme.dp(act, UiTheme.GAP);
        root.setLayoutParams(rlp);

        edit = new EditText(act);
        edit.setHint("Find in chat");
        edit.setSingleLine(true);
        edit.setTextColor(UiTheme.COLOR_TEXT);
        edit.setHintTextColor(UiTheme.COLOR_MUTED);
        edit.setTextSize(UiTheme.TEXT_BODY);
        edit.setBackground(null);
        edit.setPadding(UiTheme.dp(act, 8), 0, 0, 0);
        edit.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        edit.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                String q = s == null ? "" : s.toString();
                total = FindBar.this.log.findAll(q);
                if (total > 0) {
                    current = 0;
                    FindBar.this.log.showMatch(0);
                    count.setText("1 of " + total);
                } else {
                    count.setText(q.isEmpty() ? "" : "No matches");
                }
            }
        });
        root.addView(edit);

        count = UiTheme.text(act, UiTheme.TEXT_CHIP, UiTheme.COLOR_MUTED, false);
        count.setPadding(UiTheme.dp(act, 6), 0, UiTheme.dp(act, 6), 0);
        root.addView(count);

        root.addView(navButton("^", v -> cycle(-1)));
        root.addView(navButton("v", v -> cycle(1)));

        android.widget.ImageView close = UiTheme.iconView(act,
            R.drawable.ic_close, UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        clp.leftMargin = UiTheme.dp(act, 4);
        close.setLayoutParams(clp);
        close.setOnClickListener(v -> {
            FindBar.this.log.clearFind();
            total = 0;
            count.setText("");
            hide();
        });
        root.addView(close);
    }

    private TextView navButton(String label, View.OnClickListener click) {
        TextView b = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        b.setText(label);
        b.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(act, UiTheme.MENU_BTN);
        b.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        b.setOnClickListener(click);
        return b;
    }

    private void cycle(int delta) {
        if (total <= 0) return;
        current = (current + delta + total) % total;
        log.showMatch(current);
        count.setText((current + 1) + " of " + total);
    }

    public View view() {
        return root;
    }

    public void show() {
        root.setVisibility(View.VISIBLE);
        edit.requestFocus();
        InputMethodManager imm = (InputMethodManager)
            act.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) imm.showSoftInput(edit, InputMethodManager.SHOW_IMPLICIT);
    }

    public void hide() {
        root.setVisibility(View.GONE);
        InputMethodManager imm = (InputMethodManager)
            act.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) {
            imm.hideSoftInputFromWindow(edit.getWindowToken(), 0);
        }
    }
}

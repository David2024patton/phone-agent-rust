package net.itak.phoneagent;

import android.app.Activity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The snippets slash list (KG33): the list that docks
 * over the composer while a slash word is being typed,
 * the SNIPPETS section of the original's SlashMenu.
 * Rows show "/name", the snippet body's first line as
 * its hint, and an "argument" marker when the body
 * carries the $ARG marker, best match first (exact,
 * then prefix, then contains).
 *
 * All matching and ranking decisions live in the core
 * (Core.nativeSnippetsSlashJson, core/36-snippets);
 * this view only renders the answer. Tapping a row
 * hands the host the snippet name plus the slash
 * word's span, and the host places "/name " in the
 * composer: the original's pick for a snippet with
 * nothing else typed. A pick never sends; the user
 * finishes and sends by hand, and the send expands
 * the snippet through the one expansion path.
 *
 * Join note: the skills section of this same menu is
 * KG32's SlashSkillList on release 0.36.90's branch.
 * The two lists are separate views over the same
 * composer until the landing finisher joins them
 * into one menu (see DRIFT-0.36.91).
 */
public final class SnippetSlashList {
    /** The host takes a pick: place "/name " over the
     *  slash word between start and end. */
    public interface Host {
        void onSnippetPick(String name, int start, int end);
    }

    private final Activity act;
    private final Host host;
    private final LinearLayout panel;
    private boolean shownOnce;

    public SnippetSlashList(Activity act, Host host) {
        this.act = act;
        this.host = host;
        panel = new LinearLayout(act);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SHEET_BG,
            UiTheme.RADIUS_CARD));
        int pad = UiTheme.dp(act, 8);
        panel.setPadding(pad, pad, pad, pad);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = UiTheme.dp(act, 6);
        panel.setLayoutParams(lp);
        panel.setVisibility(View.GONE);
    }

    public View view() {
        return panel;
    }

    /** Hide the list, for a pick, a clear, or a send. */
    public void hide() {
        panel.setVisibility(View.GONE);
    }

    /**
     * Refresh the list for the composer text at the
     * cursor. Called on every composer change.
     */
    public void update(String text, int cursor) {
        String json;
        try {
            json = Core.nativeSnippetsSlashJson(text, cursor);
        } catch (Throwable t) {
            Core.nativeDiag("snippets slash failed: " + t);
            hide();
            return;
        }
        if (json == null) {
            hide();
            return;
        }
        try {
            JSONObject doc = new JSONObject(json);
            if (!doc.optBoolean("show", false)) {
                hide();
                return;
            }
            render(doc);
        } catch (Exception e) {
            Core.nativeDiag("snippets slash parse failed: " + e);
            hide();
        }
    }

    private void render(JSONObject doc) {
        panel.removeAllViews();
        final int start = doc.optInt("start", 0);
        final int end = doc.optInt("end", 0);
        JSONArray rows = doc.optJSONArray("rows");
        if (rows == null || rows.length() == 0) {
            hide();
            return;
        }
        TextView head = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        head.setText("Snippets");
        panel.addView(head);
        for (int i = 0; i < rows.length(); i++) {
            JSONObject row = rows.optJSONObject(i);
            if (row == null) continue;
            final String name = row.optString("name", "");
            if (name.isEmpty()) continue;
            LinearLayout line = new LinearLayout(act);
            line.setOrientation(LinearLayout.VERTICAL);
            int pad = UiTheme.dp(act, 8);
            line.setPadding(pad, pad, pad, pad);
            TextView title = UiTheme.text(act, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, true);
            title.setText("/" + name
                + (row.optBoolean("takesArgument", false)
                    ? "  (takes an argument)" : ""));
            line.addView(title);
            String hint = row.optString("hint", "");
            if (!hint.isEmpty()) {
                TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                sub.setText(hint);
                sub.setMaxLines(1);
                line.addView(sub);
            }
            line.setOnClickListener(v -> {
                try { Core.nativePulse("snippets_slash_picked"); }
                catch (Throwable ignored) {}
                host.onSnippetPick(name, start, end);
            });
            panel.addView(line);
        }
        panel.setVisibility(View.VISIBLE);
        if (!shownOnce) {
            shownOnce = true;
            try { Core.nativePulse("snippets_slash_shown"); }
            catch (Throwable ignored) {}
        }
    }
}

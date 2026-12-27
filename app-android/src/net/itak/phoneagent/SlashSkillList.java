package net.itak.phoneagent;

import android.app.Activity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The slash list (KG32): the skill list that docks
 * over the composer while a slash word is being typed,
 * the skill section of the original's SlashMenu. As
 * the owner types "/wo", the list shows the attachable
 * skills best match first (exact name, then prefix,
 * then contains, then description), filtered by what
 * was typed; the first row is highlighted while the
 * query is non-empty. Nothing matching shows the
 * original's note, "Nothing matches "/wo"". Once a
 * whole skill word is followed by text, the list turns
 * into one hint row naming the skill and its usage,
 * "instructions, optional"; an unknown word shows the
 * unknown note instead.
 *
 * All ranking and filtering decisions live in the core
 * (Core.nativeSkillAttachSlashJson, core/35-skill-
 * attach); this view only renders the answer. Tapping
 * a row asks the core for the pick decision
 * (nativeSkillAttachPickJson) and hands the host the
 * skill name plus the composer text that stays, the
 * words typed around the slash word. Picking attaches
 * the skill; it never sends. The host's send composes
 * "/name note" through the one existing load path.
 */
public final class SlashSkillList {
    /** The host takes a pick: attach the named skill
     *  and leave the leftover text in the composer. */
    public interface Host {
        void onSlashPickSkill(String name, String leftover);
    }

    private final Activity act;
    private final Host host;
    private final LinearLayout panel;
    private boolean shownOnce;

    public SlashSkillList(Activity act, Host host) {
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

    public boolean isShown() {
        return panel.getVisibility() == View.VISIBLE;
    }

    /** Hide the list, for a pick, a clear, or a send. */
    public void hide() {
        panel.setVisibility(View.GONE);
    }

    /**
     * Refresh the list for the composer text at the
     * cursor. Called on every composer change while no
     * skill is attached (the original suppresses the
     * menu while one is attached; the host enforces
     * that by not calling this then).
     */
    public void update(String text, int cursor) {
        String json;
        try {
            json = Core.nativeSkillAttachSlashJson(text, cursor);
        } catch (Throwable t) {
            Core.nativeDiag("skill attach slash failed: " + t);
            hide();
            return;
        }
        if (json == null) {
            hide();
            return;
        }
        try {
            JSONObject doc = new JSONObject(json);
            String state = doc.optString("state", "none");
            if ("typing".equals(state)) {
                renderTyping(doc, text);
            } else if ("arguments".equals(state)) {
                renderArguments(doc);
            } else {
                hide();
            }
        } catch (Exception e) {
            Core.nativeDiag("skill attach slash parse failed: " + e);
            hide();
        }
    }

    private void renderTyping(JSONObject doc, final String text) {
        panel.removeAllViews();
        JSONArray rows = doc.optJSONArray("rows");
        if (rows == null || rows.length() == 0) {
            panel.addView(noteRow(doc.optString("noMatchText", "")));
            show();
            return;
        }
        final int start = doc.optInt("start", 0);
        final int end = doc.optInt("end", 0);
        String query = doc.optString("query", "");
        try {
            for (int i = 0; i < rows.length(); i++) {
                JSONObject skill = rows.getJSONObject(i);
                boolean highlighted = !query.isEmpty() && i == 0;
                panel.addView(skillRow(skill, highlighted, name -> {
                    pick(name, text, start, end);
                }));
            }
        } catch (Exception e) {
            Core.nativeDiag("skill attach slash rows failed: " + e);
            hide();
            return;
        }
        show();
    }

    private void renderArguments(JSONObject doc) {
        panel.removeAllViews();
        JSONObject skill = doc.optJSONObject("skill");
        if (skill == null) {
            String command = doc.optString("command", "");
            panel.addView(noteRow(command
                + " is not a command, skill or snippet"));
        } else {
            // The hint row: the skill and what it takes.
            // Not a pick; the word is already whole.
            LinearLayout row = skillRow(skill, false, null);
            TextView usage = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            usage.setText("instructions, optional");
            row.addView(usage);
            panel.addView(row);
        }
        show();
    }

    private interface RowPick {
        void onPick(String name);
    }

    /** One skill row: "/name" and its source word, over
     *  the description cut to one line. */
    private LinearLayout skillRow(JSONObject skill, boolean highlighted,
                                  final RowPick pick) {
        final String name = skill.optString("name", "");
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setPadding(UiTheme.dp(act, 10), UiTheme.dp(act, 8),
            UiTheme.dp(act, 10), UiTheme.dp(act, 8));
        if (highlighted) {
            row.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
                UiTheme.RADIUS_INPUT));
        }
        LinearLayout head = new LinearLayout(act);
        head.setOrientation(LinearLayout.HORIZONTAL);
        TextView nameView = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        nameView.setText("/" + name);
        head.addView(nameView);
        String source = skill.optString("source", "");
        if (!source.isEmpty()) {
            TextView sourceView = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            sourceView.setText(source);
            LinearLayout.LayoutParams sLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            sLp.leftMargin = UiTheme.dp(act, 8);
            sourceView.setLayoutParams(sLp);
            head.addView(sourceView);
        }
        row.addView(head);
        String description = skill.optString("description", "");
        if (!description.isEmpty()) {
            TextView desc = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            desc.setText(description);
            desc.setMaxLines(1);
            row.addView(desc);
        }
        if (pick != null) {
            row.setOnClickListener(v -> pick.onPick(name));
        }
        return row;
    }

    private View noteRow(String text) {
        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText(text);
        note.setPadding(UiTheme.dp(act, 10), UiTheme.dp(act, 12),
            UiTheme.dp(act, 10), UiTheme.dp(act, 12));
        return note;
    }

    /** Ask the core for the pick decision and hand it
     *  to the host. */
    private void pick(String name, String text, int start, int end) {
        String leftover = "";
        try {
            String json = Core.nativeSkillAttachPickJson(name, text,
                start, end);
            if (json != null) {
                JSONObject doc = new JSONObject(json);
                name = doc.optString("name", name);
                leftover = doc.optString("leftover", "");
            }
        } catch (Throwable t) {
            Core.nativeDiag("skill attach pick failed: " + t);
        }
        try { Core.nativePulse("skill_attach_slash_picked"); }
        catch (Throwable ignored) {}
        hide();
        if (host != null) host.onSlashPickSkill(name, leftover);
    }

    private void show() {
        if (!shownOnce) {
            shownOnce = true;
            try { Core.nativePulse("skill_attach_slash_shown"); }
            catch (Throwable ignored) {}
        }
        panel.setVisibility(View.VISIBLE);
    }
}

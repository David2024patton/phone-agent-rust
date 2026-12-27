package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The skill picker sheet (KG32): attach a skill from
 * chat. A bottom sheet in the SheetUi shape carrying
 * the original's layout: the Skills title, the line
 * "Pick one to load it into this chat.", a Search
 * skills field, and the attachable skills grouped by
 * category, each row "/name" over its description with
 * its source word (bundled, yours, workspace) beside
 * the name, the name plus source pair a skill is
 * identified by everywhere else in the app.
 *
 * The rows come from Core.nativeSkillAttachPickerJson,
 * which serves only the skills the existing slash
 * loader may load (enabled, user-invocable, built in
 * or pinned), grouped and capped in the core. Picking
 * a row hands the name to the host, which attaches it
 * to the conversation: the composer then sends
 * "/name note" through the same send path a typed
 * slash name takes. The sheet itself loads nothing and
 * grants nothing; a skill's allowed-tools list stays
 * data, never an approval.
 */
public final class SkillAttachSheet {
    private SkillAttachSheet() {}

    /** The host takes the picked skill's name. */
    public interface Host {
        void onAttachSkill(String name);
    }

    public static void show(final Activity act, final Host host) {
        try { Core.nativePulse("skill_attach_picker_opened"); }
        catch (Throwable ignored) {}

        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Skills");
        content.addView(title);

        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText("Pick one to load it into this turn. The agent"
            + " also loads these on its own via skill_view.");
        LinearLayout.LayoutParams subLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        subLp.topMargin = UiTheme.dp(act, 4);
        subLp.bottomMargin = UiTheme.dp(act, 10);
        sub.setLayoutParams(subLp);
        content.addView(sub);

        final EditText search = new EditText(act);
        search.setHint("Search skills");
        search.setSingleLine(true);
        search.setTextColor(UiTheme.COLOR_TEXT);
        search.setHintTextColor(UiTheme.COLOR_MUTED);
        search.setTextSize(UiTheme.TEXT_BODY);
        search.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_INPUT));
        int searchPad = UiTheme.dp(act, 10);
        search.setPadding(searchPad, searchPad, searchPad, searchPad);
        content.addView(search);

        final LinearLayout rows = new LinearLayout(act);
        rows.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams rowsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rowsLp.topMargin = UiTheme.dp(act, 8);
        rows.setLayoutParams(rowsLp);
        content.addView(rows);

        final Dialog[] box = new Dialog[1];
        render(act, rows, "", name -> {
            if (box[0] != null) box[0].dismiss();
            if (host != null) host.onAttachSkill(name);
        });
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                render(act, rows, s.toString(), name -> {
                    if (box[0] != null) box[0].dismiss();
                    if (host != null) host.onAttachSkill(name);
                });
            }
        });
        box[0] = SheetUi.bottomSheet(act, content);
    }

    /** One pick inside the sheet, before the dialog
     *  exists: the render passes its own callback that
     *  dismisses through the shared box. */
    private interface Pick {
        void onPick(String name);
    }

    /** Rebuild the grouped rows for one query. */
    private static void render(Activity act, LinearLayout rows,
                               String query, final Pick pick) {
        rows.removeAllViews();
        String json;
        try {
            json = Core.nativeSkillAttachPickerJson(query);
        } catch (Throwable t) {
            Core.nativeDiag("skill attach picker failed: " + t);
            json = null;
        }
        if (json == null) {
            rows.addView(noteRow(act, "No skills enabled."));
            return;
        }
        try {
            JSONObject doc = new JSONObject(json);
            JSONArray groups = doc.optJSONArray("groups");
            int total = doc.optInt("total", 0);
            if (total == 0 || groups == null || groups.length() == 0) {
                rows.addView(noteRow(act,
                    doc.optString("emptyText", "No skills enabled.")));
                return;
            }
            for (int g = 0; g < groups.length(); g++) {
                JSONObject group = groups.getJSONObject(g);
                TextView header = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, true);
                header.setText(group.optString("category", ""));
                LinearLayout.LayoutParams hLp =
                    new LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT);
                hLp.topMargin = UiTheme.dp(act, 10);
                hLp.bottomMargin = UiTheme.dp(act, 4);
                header.setLayoutParams(hLp);
                rows.addView(header);
                JSONArray skills = group.optJSONArray("skills");
                if (skills == null) continue;
                for (int i = 0; i < skills.length(); i++) {
                    JSONObject skill = skills.getJSONObject(i);
                    rows.addView(skillRow(act, skill, pick));
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("skill attach picker parse failed: " + e);
            rows.addView(noteRow(act, "No skills enabled."));
        }
    }

    /** One skill row: "/name" and its source word, over
     *  the description. A tap picks the skill. */
    private static View skillRow(Activity act, JSONObject skill,
                                 final Pick pick) {
        final String name = skill.optString("name", "");
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setPadding(0, UiTheme.dp(act, 8), 0, UiTheme.dp(act, 8));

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
            desc.setMaxLines(2);
            row.addView(desc);
        }
        row.setOnClickListener(v -> {
            try { Core.nativePulse("skill_attach_picked"); }
            catch (Throwable ignored) {}
            pick.onPick(name);
        });
        return row;
    }

    private static View noteRow(Activity act, String text) {
        TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText(text);
        note.setPadding(0, UiTheme.dp(act, 20), 0, UiTheme.dp(act, 20));
        return note;
    }
}

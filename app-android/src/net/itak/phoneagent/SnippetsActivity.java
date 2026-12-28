package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The Snippets surface (KG33): the management screen
 * for the user's saved prompt snippets, each one
 * invoked from a chat composer by its slash name.
 * The list is sorted by name, the store's own order.
 * New opens the editor empty; tapping a row opens it
 * filled for editing; the editor's Delete removes the
 * snippet behind a plain confirmation. All records
 * and all validation live in the core store
 * (Core.nativeSnippetsListJson, nativeSnippetsSaveJson,
 * nativeSnippetsDelete, core/36-snippets); this file
 * only builds and wires views, and a validation
 * refusal comes back from the core as plain words
 * shown in a popup box, never an inline line.
 *
 * Snippet text is the user's own words: it is never
 * written to the diag channel or a telemetry pulse.
 * The pulses here carry event names only.
 */
public class SnippetsActivity extends Activity {

    private LinearLayout listCol;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        try { Core.nativePulse("snippets_list_opened"); }
        catch (Throwable ignored) {}

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(BackBar.build(this, "Snippets", UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        intro.setText("Saved prompts you can drop into any chat by "
            + "typing a slash and the name, like /standup. Words typed "
            + "after the name fill every $ARG in the prompt.");
        intro.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        root.addView(intro);

        TextView add = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        add.setText("+ New snippet");
        add.setPadding(0, UiTheme.dp(this, UiTheme.GAP),
            0, UiTheme.dp(this, UiTheme.GAP));
        add.setOnClickListener(v -> openEditor(null, "", ""));
        root.addView(add);

        ScrollView scroll = new ScrollView(this);
        scroll.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        listCol = new LinearLayout(this);
        listCol.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(listCol);
        root.addView(scroll);

        setContentView(root);
        rebuildList();
    }

    @Override
    protected void onResume() {
        super.onResume();
        // An edit can land from the editor dialog only,
        // but rebuild anyway so the list never shows a
        // record that is already gone.
        if (listCol != null) rebuildList();
    }

    private void rebuildList() {
        listCol.removeAllViews();
        JSONArray rows;
        try {
            JSONObject doc = new JSONObject(Core.nativeSnippetsListJson());
            rows = doc.optJSONArray("snippets");
        } catch (Exception e) {
            Core.nativeDiag("snippets list parse failed: " + e);
            rows = null;
        }
        if (rows == null || rows.length() == 0) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            empty.setText("No snippets yet. Make one with New snippet, "
                + "then type its slash name in any chat.");
            empty.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
            listCol.addView(empty);
            return;
        }
        for (int i = 0; i < rows.length(); i++) {
            JSONObject row = rows.optJSONObject(i);
            if (row == null) continue;
            final String id = row.optString("id", "");
            final String name = row.optString("name", "");
            final String body = row.optString("body", "");
            LinearLayout line = new LinearLayout(this);
            line.setOrientation(LinearLayout.VERTICAL);
            int pad = UiTheme.dp(this, 10);
            line.setPadding(pad, pad, pad, pad);
            TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, true);
            title.setText("/" + name);
            line.addView(title);
            String hint = row.optString("hint", "");
            if (!hint.isEmpty()) {
                TextView sub = UiTheme.text(this, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                sub.setText(hint);
                sub.setMaxLines(2);
                line.addView(sub);
            }
            line.setOnClickListener(v -> openEditor(id, name, body));
            listCol.addView(line);
        }
    }

    /** The editor: name and body fields, Save, and (for
     *  an existing snippet) Delete behind a confirm. */
    private void openEditor(final String id, String name, String body) {
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(this, 16);
        form.setPadding(pad, pad / 2, pad, 0);

        final EditText nameField = new EditText(this);
        nameField.setHint("Name (its slash command)");
        nameField.setSingleLine(true);
        nameField.setText(name);
        form.addView(nameField);

        final EditText bodyField = new EditText(this);
        bodyField.setHint("Prompt text. Use $ARG where typed words go.");
        bodyField.setMinLines(4);
        bodyField.setGravity(Gravity.TOP);
        bodyField.setText(body);
        form.addView(bodyField);

        AlertDialog.Builder builder = new AlertDialog.Builder(this)
            .setTitle(id == null ? "New snippet" : "Edit snippet")
            .setView(form)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save", (dialog, which) -> {
                save(id, nameField.getText().toString(),
                    bodyField.getText().toString());
            });
        if (id != null) {
            builder.setNeutralButton("Delete", (dialog, which) ->
                confirmDelete(id, name));
        }
        builder.show();
    }

    private void save(String id, String name, String body) {
        try {
            JSONObject answer = new JSONObject(Core.nativeSnippetsSaveJson(
                id == null ? "" : id, name, body));
            if (answer.optBoolean("ok", false)) {
                try {
                    Core.nativePulse(id == null
                        ? "snippets_created" : "snippets_edited");
                } catch (Throwable ignored) {}
                rebuildList();
            } else {
                try { Core.nativePulse("snippets_refused"); }
                catch (Throwable ignored) {}
                showPopup("Snippet not saved",
                    answer.optString("error",
                        "The snippet could not be saved."));
            }
        } catch (Exception e) {
            Core.nativeDiag("snippets save failed: " + e);
            showPopup("Snippet not saved",
                "The snippet could not be saved.");
        }
    }

    private void confirmDelete(final String id, String name) {
        new AlertDialog.Builder(this)
            .setTitle("Delete snippet")
            .setMessage("Delete /" + name + "? Its slash name stops "
                + "working right away. This cannot be undone.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Delete", (dialog, which) -> {
                boolean removed = false;
                try {
                    removed = Core.nativeSnippetsDelete(id);
                } catch (Throwable t) {
                    Core.nativeDiag("snippets delete failed: " + t);
                }
                if (removed) {
                    try { Core.nativePulse("snippets_deleted"); }
                    catch (Throwable ignored) {}
                }
                rebuildList();
            })
            .show();
    }

    /** Refusals and errors land in a plain popup box,
     *  never a small inline line. */
    private void showPopup(String title, String message) {
        new AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton("Close", null)
            .show();
    }
}

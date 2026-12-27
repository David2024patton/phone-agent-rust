package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * One user created custom settings section (NG31): its
 * keyed values as rows, each row editable, plus add entry
 * and delete section. All storage goes through the Core
 * keyed access (section id plus key) over the Rust
 * settings store, so what this screen edits is exactly
 * what the agent settings tools will read in NG32.
 */
public class CustomSectionActivity extends Activity {

    public static final String EXTRA_ID = "custom_section_id";

    private String sectionId = "";
    private String sectionName = "";
    private LinearLayout listHost;

    public static void open(android.content.Context ctx, String id) {
        Intent i = new Intent(ctx, CustomSectionActivity.class);
        i.putExtra(EXTRA_ID, id);
        ctx.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        sectionId = getIntent() == null ? ""
            : orEmpty(getIntent().getStringExtra(EXTRA_ID));
        Core.nativeDiag("custom section opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(SettingsPalette.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(SettingsPalette.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);
        root.addView(BackBar.build(this, "Custom section",
            SettingsPalette.COLOR_TEXT));

        TextView add = UiTheme.text(this, UiTheme.TEXT_BODY,
            SettingsPalette.COLOR_TEXT, true);
        add.setText("+ Add entry");
        add.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0,
            UiTheme.dp(this, UiTheme.GAP));
        add.setOnClickListener(v -> entryDialog("", ""));
        root.addView(add);

        TextView del = UiTheme.text(this, UiTheme.TEXT_BODY,
            SettingsPalette.COLOR_TEXT, false);
        del.setText("Delete this section");
        del.setPadding(0, UiTheme.dp(this, UiTheme.GAP), 0,
            UiTheme.dp(this, UiTheme.GAP));
        del.setOnClickListener(v -> confirmDelete());
        root.addView(del);

        listHost = new LinearLayout(this);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(listHost);
        setContentView(scroll);
        rebuild();
    }

    private void rebuild() {
        if (listHost == null) return;
        listHost.removeAllViews();
        try {
            JSONObject all = new JSONObject(Core.nativeCustomSectionsJson());
            JSONArray arr = all.optJSONArray("sections");
            if (arr == null) return;
            for (int i = 0; i < arr.length(); i++) {
                JSONObject s = arr.getJSONObject(i);
                if (!sectionId.equals(s.optString("id"))) continue;
                sectionName = s.optString("name");
                TextView head = UiTheme.text(this, UiTheme.TEXT_TITLE,
                    SettingsPalette.COLOR_TEXT, true);
                head.setText(sectionName);
                listHost.addView(head);
                JSONArray entries = s.optJSONArray("entries");
                if (entries == null || entries.length() == 0) {
                    TextView empty = UiTheme.text(this, UiTheme.TEXT_BODY,
                        SettingsPalette.COLOR_MUTED, false);
                    empty.setText("No entries yet. Add one above.");
                    listHost.addView(empty);
                } else {
                    for (int j = 0; j < entries.length(); j++) {
                        JSONObject e = entries.getJSONObject(j);
                        final String key = e.optString("key");
                        final String value = e.optString("value");
                        TextView row = UiTheme.text(this,
                            UiTheme.TEXT_BODY,
                            SettingsPalette.COLOR_TEXT, false);
                        row.setText(key + " = " + value);
                        row.setPadding(0, UiTheme.dp(this, UiTheme.GAP),
                            0, UiTheme.dp(this, UiTheme.GAP));
                        row.setOnClickListener(v -> entryDialog(key, value));
                        listHost.addView(row);
                    }
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("custom section read failed: "
                + e.getClass().getSimpleName());
        }
    }

    private void entryDialog(final String key, final String value) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        final EditText keyIn = new EditText(this);
        keyIn.setHint("Key");
        keyIn.setText(key);
        keyIn.setEnabled(key.isEmpty());
        box.addView(keyIn);
        final EditText valIn = new EditText(this);
        valIn.setHint("Value");
        valIn.setText(value);
        box.addView(valIn);
        AlertDialog.Builder b = new AlertDialog.Builder(this)
            .setTitle(key.isEmpty() ? "Add entry" : "Edit entry")
            .setView(box)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save", (d, w) -> {
                String k = keyIn.getText().toString().trim();
                String v = valIn.getText().toString();
                if (k.isEmpty()) {
                    Toast.makeText(this, "Key is blank",
                        Toast.LENGTH_SHORT).show();
                    return;
                }
                boolean ok = Core.nativeCustomSettingSet(sectionId, k, v);
                if (ok) {
                    Core.nativePulse("custom_section_value_set");
                    Core.nativeDiag("custom section value set");
                }
                Toast.makeText(this, ok ? "Saved" : "Not saved",
                    Toast.LENGTH_SHORT).show();
                rebuild();
            });
        if (!key.isEmpty()) {
            b.setNeutralButton("Delete", (d, w) -> {
                boolean ok = Core.nativeCustomSettingRemove(sectionId, key);
                if (ok) Core.nativePulse("custom_section_value_set");
                Toast.makeText(this, ok ? "Deleted" : "Not deleted",
                    Toast.LENGTH_SHORT).show();
                rebuild();
            });
        }
        b.show();
    }

    private void confirmDelete() {
        new AlertDialog.Builder(this)
            .setTitle("Delete section")
            .setMessage("Delete " + sectionName
                + " and all its entries?")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Delete", (d, w) -> {
                boolean ok = Core.nativeCustomSectionDelete(sectionId);
                if (ok) {
                    Core.nativePulse("custom_section_deleted");
                    Core.nativeDiag("custom section deleted");
                }
                Toast.makeText(this, ok ? "Deleted" : "Not deleted",
                    Toast.LENGTH_SHORT).show();
                if (ok) finish();
            })
            .show();
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }
}

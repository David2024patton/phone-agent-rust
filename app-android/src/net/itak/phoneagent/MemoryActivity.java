package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

/**
 * The Memory screen (Phase 9), reached from the Settings
 * row "Memory". Everything on it reads and writes the Rust
 * core's memory seam, never a local copy: the two switches
 * (personalization and the memory module itself), the full
 * list of saved memories with edit and forget on each, an
 * add box, and the export, import, and clear actions at
 * the bottom.
 *
 * Forget asks first and says what it reaches: the preview
 * names any export that still holds the memory, because
 * the app cannot reach into a file the owner already took
 * away, and the confirm line names the checkpoint and note
 * copies that are removed too. Export and import move
 * through the system document pickers by way of a temp
 * file in the app files dir, the same content resolver
 * stream pattern MediaFiles uses: the core works on plain
 * paths, the picker works on Uris, and this screen copies
 * between them.
 */
public class MemoryActivity extends Activity {

    public static final String TITLE = "Memory";

    public static final String PERSONALIZATION_TITLE = "Use my memories";
    public static final String PERSONALIZATION_LINE =
        "Off means chats load a short notice instead of your "
        + "saved memories. Nothing is deleted.";

    public static final String MODULE_TITLE = "Memory";
    public static final String MODULE_LINE =
        "Off means nothing is saved or loaded.";

    public static final String OFF_LINE = "Memory is switched off.";

    public static final String EMPTY_LINE =
        "No memories are saved yet. When the assistant saves "
        + "one, it shows here.";

    public static final String LOAD_FAILED_LINE =
        "Memories could not be loaded. Nothing on this screen "
        + "was changed.";

    public static final String SAVE_FAILED_LINE =
        "That change could not be saved. Nothing was changed.";

    private static final int REQ_EXPORT_DOC = 81;
    private static final int REQ_IMPORT_DOC = 82;

    private static final String EXPORT_TMP = "export-tmp.json";
    private static final String IMPORT_TMP = "import-tmp.json";
    private static final String EXPORT_NAME = "alphaaide-memories.json";

    private LinearLayout host;
    private boolean syncing;
    private String pendingExportPassword;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("memory screen opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, TITLE, UiTheme.COLOR_TEXT));
        host = new LinearLayout(this);
        host.setOrientation(LinearLayout.VERTICAL);
        root.addView(host);
        setContentView(scroll);
        rebuild();
    }

    // ---- Screen building ---------------------------------------

    private void rebuild() {
        if (host == null) return;
        host.removeAllViews();
        JSONObject data = listJson();
        boolean enabled = data != null
            && data.optBoolean("memory_enabled", false);
        boolean personalization = data != null
            && data.optBoolean("personalization_enabled", false);
        host.addView(withGap(switchCard(enabled, personalization)));
        if (!enabled) {
            TextView off = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            off.setText(OFF_LINE);
            off.setLayoutParams(gapLp());
            host.addView(off);
            return;
        }
        host.addView(withGap(listCard(data)));
        host.addView(withGap(addCard()));
        host.addView(withGap(actionsCard()));
    }

    private View switchCard(boolean enabled, boolean personalization) {
        LinearLayout card = card();
        card.addView(switchRow(PERSONALIZATION_TITLE,
            PERSONALIZATION_LINE, personalization, true));
        card.addView(switchRow(MODULE_TITLE, MODULE_LINE,
            enabled, false));
        return card;
    }

    private View switchRow(String title, String line, boolean on,
                           final boolean personalizationRow) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(title);
        name.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(name);
        final Switch sw = new Switch(this);
        sw.setChecked(on);
        sw.setOnCheckedChangeListener((button, checked) -> {
            if (syncing) return;
            boolean saved = personalizationRow
                ? Core.nativeMemorySetPersonalization(checked)
                : Core.nativeMemorySetEnabled(checked);
            if (saved) {
                Core.nativeDiag("memory: "
                    + (personalizationRow ? "personalization"
                        : "module")
                    + " switch set to " + checked
                    + " from the memory screen");
                rebuild();
            } else {
                revert(sw, !checked);
                showNote(SAVE_FAILED_LINE);
            }
        });
        row.addView(sw);
        box.addView(row);
        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText(line);
        body.setLineSpacing(0, 1.3f);
        body.setLayoutParams(gapLp());
        box.addView(body);
        return box;
    }

    private void revert(Switch sw, boolean value) {
        syncing = true;
        sw.setChecked(value);
        syncing = false;
    }

    private View listCard(JSONObject data) {
        LinearLayout card = card();
        card.addView(sectionHeader("Saved memories"));
        JSONArray memories = data == null ? null
            : data.optJSONArray("memories");
        if (data == null || !data.optBoolean("ok", false)) {
            TextView failed = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            failed.setText(LOAD_FAILED_LINE);
            failed.setLayoutParams(gapLp());
            card.addView(failed);
            return card;
        }
        if (memories == null || memories.length() == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText(EMPTY_LINE);
            none.setLineSpacing(0, 1.3f);
            none.setLayoutParams(gapLp());
            card.addView(none);
            return card;
        }
        for (int i = 0; i < memories.length(); i++) {
            JSONObject m = memories.optJSONObject(i);
            if (m == null) continue;
            card.addView(memoryRow(m), gapLp());
        }
        return card;
    }

    private View memoryRow(final JSONObject m) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView text = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        text.setText(m.optString("text", ""));
        text.setLineSpacing(0, 1.3f);
        box.addView(text);
        String source = m.optString("source_chat", "");
        TextView meta = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        meta.setText(m.optString("kind", "fact") + " \u00B7 from "
            + (source.isEmpty() ? "a chat" : source) + " \u00B7 "
            + dateWord(m.optLong("created_unix", 0)));
        meta.setLayoutParams(gapLp());
        box.addView(meta);
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        final long id = m.optLong("id", -1);
        TextView edit = pillButton("Edit");
        edit.setOnClickListener(v -> showEditDialog(id,
            m.optString("text", "")));
        buttons.addView(edit);
        TextView forget = pillButton("Forget");
        forget.setOnClickListener(v -> confirmForget(
            MemoryActivity.this, id, MemoryActivity.this::rebuild));
        buttons.addView(forget);
        box.addView(buttons);
        return box;
    }

    private View addCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("Add a memory"));
        final EditText field = new EditText(this);
        field.setHint("Type what the assistant should remember");
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        field.setLayoutParams(gapLp());
        card.addView(field);
        TextView save = pillButton("Save memory");
        save.setOnClickListener(v -> {
            String text = field.getText().toString().trim();
            if (text.isEmpty()) {
                showNote("Type the memory first, then save it.");
                return;
            }
            long id = -1;
            try {
                id = Core.nativeMemoryAdd(text, "Memory screen");
            } catch (Throwable t) {
                Core.nativeDiag("memory: add from the memory "
                    + "screen failed: "
                    + t.getClass().getSimpleName());
            }
            if (id < 0) {
                showNote(SAVE_FAILED_LINE);
                return;
            }
            rebuild();
        });
        card.addView(save, gapLp());
        return card;
    }

    private View actionsCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("Move or clear"));
        TextView export = pillButton("Export memories");
        export.setOnClickListener(v -> askExportPassword());
        card.addView(export, gapLp());
        TextView importBtn = pillButton("Import memories");
        importBtn.setOnClickListener(v -> {
            Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            pick.addCategory(Intent.CATEGORY_OPENABLE);
            pick.setType("application/json");
            startActivityForResult(pick, REQ_IMPORT_DOC);
        });
        card.addView(importBtn, gapLp());
        TextView clear = pillButton("Clear all memories");
        clear.setOnClickListener(v -> new AlertDialog.Builder(
                MemoryActivity.this)
            .setMessage("This deletes every saved memory. "
                + "Exports you already made are not touched.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Clear all", (dialog, which) -> {
                long removed = -1;
                try {
                    removed = Core.nativeMemoryClear();
                } catch (Throwable t) {
                    Core.nativeDiag("memory: clear from the "
                        + "memory screen failed: "
                        + t.getClass().getSimpleName());
                }
                if (removed < 0) {
                    showNote(SAVE_FAILED_LINE);
                    return;
                }
                rebuild();
            })
            .show());
        card.addView(clear, gapLp());
        return card;
    }

    // ---- Edit and forget ----------------------------------------

    private void showEditDialog(final long id, String current) {
        final EditText field = new EditText(this);
        field.setText(current);
        field.setTextColor(UiTheme.COLOR_TEXT);
        new AlertDialog.Builder(this)
            .setTitle("Edit memory")
            .setView(field)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save", (dialog, which) -> {
                String text = field.getText().toString().trim();
                if (text.isEmpty()) {
                    showNote("A memory cannot be empty. Use "
                        + "Forget to remove it instead.");
                    return;
                }
                boolean saved = false;
                try {
                    saved = Core.nativeMemoryUpdate(id, text);
                } catch (Throwable t) {
                    Core.nativeDiag("memory: edit from the "
                        + "memory screen failed: "
                        + t.getClass().getSimpleName());
                }
                if (!saved) {
                    showNote(SAVE_FAILED_LINE);
                    return;
                }
                rebuild();
            })
            .show();
    }

    /**
     * The forget confirmation, shared in shape with the one
     * on the tool record sheet (duplicated there on
     * purpose, per the lane split): preview first, so the
     * dialog can name any export that still holds the
     * memory, then the core forget on confirm.
     */
    static void confirmForget(final Activity act, final long id,
                              final Runnable onDone) {
        JSONArray exports = new JSONArray();
        try {
            String preview = Core.nativeMemoryForgetPreview(id);
            if (preview != null && !preview.isEmpty()) {
                exports = new JSONObject(preview)
                    .optJSONArray("exports");
                if (exports == null) exports = new JSONArray();
            }
        } catch (Throwable t) {
            Core.nativeDiag("memory: forget preview failed: "
                + t.getClass().getSimpleName());
        }
        StringBuilder msg = new StringBuilder(
            "Forget this memory for good?");
        if (exports.length() > 0) {
            JSONObject first = exports.optJSONObject(0);
            long when = first == null ? 0
                : first.optLong("created_unix", 0);
            msg.append("\n\nIt is also inside the export you "
                + "made on ").append(dateWord(when))
                .append(". That file stays as it is; this app "
                + "cannot reach into it.");
        }
        msg.append("\n\nCopies inside saved checkpoints and "
            + "notes are removed too.");
        new AlertDialog.Builder(act)
            .setMessage(msg.toString())
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Forget", (dialog, which) -> {
                try {
                    Core.nativeMemoryForget(id);
                } catch (Throwable t) {
                    Core.nativeDiag("memory: forget failed: "
                        + t.getClass().getSimpleName());
                }
                Toast.makeText(act, "Memory forgotten.",
                    Toast.LENGTH_SHORT).show();
                if (onDone != null) onDone.run();
            })
            .show();
    }

    // ---- Export and import ---------------------------------------

    private void askExportPassword() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        final EditText first = passwordField("Password for the export");
        final EditText second = passwordField("Type it again");
        box.addView(first);
        box.addView(second);
        new AlertDialog.Builder(this)
            .setTitle("Export memories")
            .setMessage("The export is encrypted under a "
                + "password you set here. It must not be empty, "
                + "and both fields must match. You will need "
                + "this password to import the file later, on "
                + "this phone or a new one.")
            .setView(box)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Choose where to save",
                (dialog, which) -> {
                    String pw = first.getText().toString();
                    String pw2 = second.getText().toString();
                    if (pw.isEmpty() || !pw.equals(pw2)) {
                        showNote("The password was empty or the "
                            + "two fields did not match. Nothing "
                            + "was exported.");
                        return;
                    }
                    pendingExportPassword = pw;
                    Intent create = new Intent(
                        Intent.ACTION_CREATE_DOCUMENT);
                    create.addCategory(Intent.CATEGORY_OPENABLE);
                    create.setType("application/json");
                    create.putExtra(Intent.EXTRA_TITLE, EXPORT_NAME);
                    startActivityForResult(create, REQ_EXPORT_DOC);
                })
            .show();
    }

    private void askImportPassword(final Uri uri) {
        final EditText field = passwordField("Password for the export");
        new AlertDialog.Builder(this)
            .setTitle("Import memories")
            .setMessage("Type the password the export was "
                + "made with.")
            .setView(field)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Import", (dialog, which) -> {
                String pw = field.getText().toString();
                if (pw.isEmpty()) {
                    showNote("A password is needed to import. "
                        + "Nothing was imported.");
                    return;
                }
                runImport(uri, pw);
            })
            .show();
    }

    private EditText passwordField(String hint) {
        EditText field = new EditText(this);
        field.setHint(hint);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        field.setInputType(android.text.InputType.TYPE_CLASS_TEXT
            | android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD);
        return field;
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode,
                                      Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null
                || data.getData() == null) {
            pendingExportPassword = null;
            return;
        }
        Uri uri = data.getData();
        if (requestCode == REQ_EXPORT_DOC) {
            runExport(uri);
        } else if (requestCode == REQ_IMPORT_DOC) {
            askImportPassword(uri);
        }
    }

    private void runExport(Uri uri) {
        String pw = pendingExportPassword;
        pendingExportPassword = null;
        if (pw == null || pw.isEmpty()) return;
        File tmp = new File(new File(getFilesDir(), "memory"),
            EXPORT_TMP);
        String out;
        try {
            out = Core.nativeMemoryExport(
                tmp.getAbsolutePath(), pw);
        } catch (Throwable t) {
            Core.nativeDiag("memory: export failed: "
                + t.getClass().getSimpleName());
            showNote("The export could not be written.");
            return;
        }
        JSONObject result = parse(out);
        if (result == null || !result.optBoolean("ok", false)) {
            String error = result == null ? ""
                : result.optString("error", "");
            showNote(error.isEmpty()
                ? "The export could not be written." : error);
            return;
        }
        if (!copyFileToUri(tmp, uri)) {
            showNote("The export was made but could not be "
                + "copied to the place you picked.");
            return;
        }
        Toast.makeText(this, "Memories exported.",
            Toast.LENGTH_SHORT).show();
    }

    private void runImport(Uri uri, String pw) {
        File tmp = new File(new File(getFilesDir(), "memory"),
            IMPORT_TMP);
        if (!copyUriToFile(uri, tmp)) {
            showNote("The picked file could not be read. "
                + "Nothing was imported.");
            return;
        }
        String out;
        try {
            out = Core.nativeMemoryImport(tmp.getAbsolutePath(), pw);
        } catch (Throwable t) {
            Core.nativeDiag("memory: import failed: "
                + t.getClass().getSimpleName());
            showNote("The import could not be read.");
            return;
        }
        JSONObject result = parse(out);
        if (result == null || !result.optBoolean("ok", false)) {
            String error = result == null ? ""
                : result.optString("error", "");
            showNote(error.isEmpty()
                ? "The import could not be read." : error);
            return;
        }
        long added = result.optLong("added", 0);
        long skipped = result.optLong("skipped_duplicates", 0);
        Toast.makeText(this, "Imported " + added
            + (added == 1 ? " memory" : " memories")
            + ", skipped " + skipped
            + " already saved.", Toast.LENGTH_LONG).show();
        rebuild();
    }

    /** Copy one app file out to a picked document Uri,
     *  through the content resolver, the MediaFiles pattern. */
    private boolean copyFileToUri(File from, Uri uri) {
        try (InputStream in = new FileInputStream(from);
             OutputStream out = getContentResolver()
                 .openOutputStream(uri)) {
            if (out == null) return false;
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            out.flush();
            return true;
        } catch (Throwable t) {
            Core.nativeDiag("memory: export copy out failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    /** Copy one picked document Uri into an app file,
     *  through the content resolver, the MediaFiles pattern. */
    private boolean copyUriToFile(Uri uri, File to) {
        try (InputStream in = getContentResolver()
                 .openInputStream(uri);
             OutputStream out = new FileOutputStream(to)) {
            if (in == null) return false;
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            out.flush();
            return true;
        } catch (Throwable t) {
            Core.nativeDiag("memory: import copy in failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    // ---- Seam reads ----------------------------------------------

    private JSONObject listJson() {
        try {
            String json = Core.nativeMemoryListJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("memory: list read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    private static JSONObject parse(String json) {
        if (json == null || json.isEmpty()) return null;
        try {
            return new JSONObject(json);
        } catch (Throwable t) {
            return null;
        }
    }

    /** A unix seconds value as a YYYY-MM-DD date in UTC. */
    static String dateWord(long unix) {
        SimpleDateFormat fmt = new SimpleDateFormat(
            "yyyy-MM-dd", Locale.US);
        fmt.setTimeZone(TimeZone.getTimeZone("UTC"));
        return fmt.format(new Date(unix * 1000L));
    }

    // ---- Small building blocks ------------------------------------

    private void showNote(String line) {
        new AlertDialog.Builder(this)
            .setMessage(line)
            .setPositiveButton("OK", null)
            .show();
    }

    private LinearLayout card() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(this, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);
        return card;
    }

    private TextView sectionHeader(String title) {
        TextView header = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        header.setText(title);
        return header;
    }

    private TextView pillButton(String label) {
        TextView btn = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        btn.setText(label);
        btn.setContentDescription(label);
        int h = UiTheme.dp(this, UiTheme.GAP);
        btn.setPadding(h, h, h, h);
        return btn;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private LinearLayout.LayoutParams gapLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }
}

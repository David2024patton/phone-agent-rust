package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;

/**
 * The Playbooks screen (Phase 10), reached from the
 * Settings row "Playbooks". A playbook is a short guide
 * the assistant loads for an app or a job: the catalog in
 * the Rust core owns what exists, what state each one is
 * in, and which ones load, and this screen only reads and
 * writes that seam. It carries the master switch, the
 * folder the owner's own playbooks live in with an import
 * button, the playbook list with an approval sheet on the
 * ones waiting, the refusals the catalog recorded, and a
 * test card that shows what would load for a job.
 *
 * Nothing here keeps a local copy of the catalog: every
 * refresh re-reads Core.nativeSkillsCatalogJson, and every
 * action goes through a native call and then refreshes.
 * A playbook the owner added is installed only through
 * the shared ApprovalPrompt, with the answer handed back
 * to the core unchanged.
 */
public class SkillsActivity extends Activity {

    public static final String TITLE = "Playbooks";

    public static final String MASTER_TITLE = "Use playbooks";
    public static final String MASTER_LINE =
        "Off means no playbook loads and none is offered. "
        + "Your playbook files stay where they are.";

    public static final String LOAD_FAILED_LINE =
        "Playbooks could not be loaded. Nothing on this "
        + "screen was changed.";

    public static final String SAVE_FAILED_LINE =
        "That change could not be saved. Nothing was changed.";

    public static final String EMPTY_LINE =
        "No playbooks are installed yet.";

    private static final int REQ_IMPORT_DOC = 93;

    /** The largest file the import will read, in bytes: a
     *  playbook is a short guide, so anything past a
     *  megabyte is not one. */
    private static final int MAX_IMPORT_BYTES = 1024 * 1024;

    private LinearLayout host;
    private boolean syncing;
    private Dialog manifestSheet;
    private EditText jobField;
    private TextView testResult;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("skills screen opened");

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
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh();
    }

    // ---- Screen building ---------------------------------------

    /** Re-reads the catalog from the core and rebuilds the
     *  whole list. Called on create, on resume, and after
     *  every action, so the screen always shows the state
     *  the core holds. */
    private void refresh() {
        if (host == null) return;
        host.removeAllViews();
        JSONObject catalog = catalogJson();
        if (catalog == null) {
            host.addView(withGap(noteCard(LOAD_FAILED_LINE)));
            return;
        }
        if (catalog.has("error")) {
            String error = catalog.optString("error", "");
            host.addView(withGap(noteCard(error.isEmpty()
                ? LOAD_FAILED_LINE : error)));
            return;
        }
        host.addView(withGap(switchCard(
            catalog.optBoolean("enabled", false))));
        host.addView(withGap(whereCard(catalog)));
        host.addView(withGap(listCard(catalog)));
        JSONArray refusals = catalog.optJSONArray("refusals");
        if (refusals != null && refusals.length() > 0) {
            host.addView(withGap(refusalsCard(refusals)));
        }
        host.addView(withGap(testCard()));
    }

    private View noteCard(String line) {
        LinearLayout card = card();
        TextView text = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        text.setText(line);
        text.setLineSpacing(0, 1.3f);
        card.addView(text);
        return card;
    }

    private View switchCard(boolean enabled) {
        LinearLayout card = card();
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(MASTER_TITLE);
        name.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(name);
        final Switch sw = new Switch(this);
        sw.setChecked(enabled);
        sw.setOnCheckedChangeListener((button, checked) -> {
            if (syncing) return;
            boolean saved = false;
            try {
                saved = Core.nativeSkillsSetEnabled(checked);
            } catch (Throwable t) {
                Core.nativeDiag("skills: master switch save "
                    + "failed: " + t.getClass().getSimpleName());
            }
            if (saved) {
                Core.nativeDiag("skills: master switch set to "
                    + checked + " from the playbooks screen");
                refresh();
            } else {
                revert(sw, !checked);
                showNote(SAVE_FAILED_LINE);
            }
        });
        row.addView(sw);
        box.addView(row);
        TextView body = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        body.setText(MASTER_LINE);
        body.setLineSpacing(0, 1.3f);
        body.setLayoutParams(gapLp());
        box.addView(body);
        card.addView(box);
        return card;
    }

    private void revert(Switch sw, boolean value) {
        syncing = true;
        sw.setChecked(value);
        syncing = false;
    }

    private View whereCard(JSONObject catalog) {
        LinearLayout card = card();
        card.addView(sectionHeader("Your playbooks"));
        TextView intro = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        intro.setText("Your playbooks live in a folder on "
            + "this phone:");
        intro.setLineSpacing(0, 1.3f);
        intro.setLayoutParams(gapLp());
        card.addView(intro);
        String root = catalog.optString("user_root", "");
        if (root.isEmpty()) {
            root = SkillsKey.userRoot(this).getAbsolutePath();
        }
        TextView path = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        path.setText(root);
        path.setLineSpacing(0, 1.3f);
        path.setLayoutParams(gapLp());
        card.addView(path);
        TextView how = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        how.setText("Drop a folder holding a SKILL.md file "
            + "there, then open this screen. Or import a "
            + "SKILL.md file:");
        how.setLineSpacing(0, 1.3f);
        how.setLayoutParams(gapLp());
        card.addView(how);
        TextView importBtn = pillButton("Import a playbook file");
        importBtn.setOnClickListener(v -> {
            Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            pick.addCategory(Intent.CATEGORY_OPENABLE);
            pick.setType("*/*");
            startActivityForResult(pick, REQ_IMPORT_DOC);
        });
        card.addView(importBtn, gapLp());
        return card;
    }

    private View listCard(JSONObject catalog) {
        LinearLayout card = card();
        card.addView(sectionHeader("Playbooks"));
        JSONArray skills = catalog.optJSONArray("skills");
        if (skills == null || skills.length() == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText(EMPTY_LINE);
            none.setLineSpacing(0, 1.3f);
            none.setLayoutParams(gapLp());
            card.addView(none);
            return card;
        }
        for (int i = 0; i < skills.length(); i++) {
            JSONObject s = skills.optJSONObject(i);
            if (s == null) continue;
            card.addView(skillRow(s), gapLp());
        }
        return card;
    }

    private View skillRow(final JSONObject s) {
        final String name = s.optString("name", "");
        final String source = s.optString("source", "");
        final String state = s.optString("state", "");
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(name);
        box.addView(title);
        String description = s.optString("description", "");
        if (!description.isEmpty()) {
            TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            body.setText(description);
            body.setLineSpacing(0, 1.3f);
            body.setLayoutParams(gapLp());
            box.addView(body);
        }
        JSONArray apps = s.optJSONArray("apps");
        StringBuilder meta = new StringBuilder();
        meta.append(sourceWords(source));
        meta.append(" \u00B7 ").append(stateWords(state));
        if (apps != null && apps.length() > 0) {
            String first = apps.optString(0, "");
            if (!first.isEmpty()) {
                meta.append(" \u00B7 For ").append(first);
            }
        }
        TextView metaView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        metaView.setText(meta.toString());
        metaView.setLayoutParams(gapLp());
        box.addView(metaView);
        if (isUserRow(source)) {
            LinearLayout buttons = new LinearLayout(this);
            buttons.setOrientation(LinearLayout.HORIZONTAL);
            TextView remove = pillButton("Remove");
            remove.setOnClickListener(v -> confirmRemove(name));
            buttons.addView(remove);
            box.addView(buttons);
        }
        box.setOnClickListener(v -> showManifest(name, state, source));
        return box;
    }

    private View refusalsCard(JSONArray refusals) {
        LinearLayout card = card();
        card.addView(sectionHeader("Refused playbooks"));
        for (int i = 0; i < refusals.length(); i++) {
            JSONObject r = refusals.optJSONObject(i);
            if (r == null) continue;
            LinearLayout box = new LinearLayout(this);
            box.setOrientation(LinearLayout.VERTICAL);
            String folder = r.optString("folder", "");
            String leaf = folder.isEmpty() ? folder
                : new File(folder).getName();
            if (leaf == null || leaf.isEmpty()) leaf = folder;
            TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            name.setText(leaf);
            box.addView(name);
            TextView reason = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            reason.setText(r.optString("reason", ""));
            reason.setLineSpacing(0, 1.3f);
            reason.setLayoutParams(gapLp());
            box.addView(reason);
            card.addView(box, gapLp());
        }
        return card;
    }

    private View testCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("See what would load"));
        TextView label = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        label.setText("The job:");
        label.setLayoutParams(gapLp());
        card.addView(label);
        jobField = new EditText(this);
        jobField.setText("open wifi settings");
        jobField.setTextColor(UiTheme.COLOR_TEXT);
        jobField.setHintTextColor(UiTheme.COLOR_MUTED);
        jobField.setLayoutParams(gapLp());
        card.addView(jobField);
        TextView mine = pillButton("Pretend I am in this app");
        mine.setOnClickListener(v -> runTest(getPackageName()));
        card.addView(mine, gapLp());
        TextView settings = pillButton("Pretend Settings is in front");
        settings.setOnClickListener(v -> runTest("com.android.settings"));
        card.addView(settings, gapLp());
        testResult = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        testResult.setLineSpacing(0, 1.3f);
        testResult.setLayoutParams(gapLp());
        card.addView(testResult);
        return card;
    }

    private void runTest(String foreground) {
        if (testResult == null) return;
        String job = jobField == null ? ""
            : jobField.getText().toString();
        String out;
        try {
            out = Core.nativeSkillsPrepareJson(foreground, job, "local");
        } catch (Throwable t) {
            Core.nativeDiag("skills: test prepare failed: "
                + t.getClass().getSimpleName());
            testResult.setText("The test could not run.");
            return;
        }
        JSONObject prepared = parse(out);
        if (prepared == null) {
            testResult.setText("The test could not run.");
            return;
        }
        String index = prepared.optString("index", "");
        JSONArray names = prepared.optJSONArray("names");
        String loaded = joinNames(names);
        testResult.setText("Index: "
            + (index.isEmpty() ? "the index is empty" : index)
            + "\nLoaded: "
            + (loaded.isEmpty() ? "nothing loads for that job"
                : loaded));
    }

    // ---- Manifest sheet and install ------------------------------

    /** The read-only manifest view for one playbook, shown
     *  for every row: where it came from, the tools and
     *  apps it names, and the size of its text. Rows whose
     *  state is waiting for approval, or changed since
     *  approval, also carry the install button. */
    private void showManifest(final String name, final String state,
                              String rowSource) {
        String out;
        try {
            out = Core.nativeSkillsManifestJson(name);
        } catch (Throwable t) {
            Core.nativeDiag("skills: manifest read failed: "
                + t.getClass().getSimpleName());
            showNote("That playbook could not be read.");
            return;
        }
        JSONObject m = parse(out);
        if (m == null) {
            showNote("That playbook could not be read.");
            return;
        }
        if (m.has("error")) {
            String error = m.optString("error", "");
            showNote(error.isEmpty()
                ? "That playbook could not be read." : error);
            return;
        }
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(this, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);
        TextView title = UiTheme.text(this, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(name);
        content.addView(title);
        String source = m.optString("source", rowSource);
        content.addView(manifestLine("From: " + sourceWords(source)));
        content.addView(manifestLine("It names these tools: "
            + joinOrNone(m.optJSONArray("tools_named"),
                "none declared")));
        content.addView(manifestLine("It names these apps: "
            + joinOrNone(m.optJSONArray("apps_named"), "none")));
        content.addView(manifestLine("Its text is "
            + m.optLong("body_bytes", 0) + " bytes."));
        if ("needs_approval".equals(state)
                || "changed".equals(state)) {
            Button install = UiTheme.primaryButton(this,
                "Install this playbook");
            install.setLayoutParams(gapLp());
            install.setOnClickListener(v -> {
                if (manifestSheet != null) manifestSheet.dismiss();
                startInstall(name);
            });
            content.addView(install);
        }
        manifestSheet = SheetUi.cardSheet(this, content);
    }

    private TextView manifestLine(String line) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        v.setText(line);
        v.setLineSpacing(0, 1.3f);
        v.setLayoutParams(gapLp());
        return v;
    }

    /** The install ask and answer: the core builds an
     *  approval action for the shared ApprovalPrompt, and
     *  the decision word the owner gives there is handed
     *  back to the core unchanged. */
    private void startInstall(final String name) {
        String ask;
        try {
            ask = Core.nativeSkillsInstallAskJson(name,
                UiSettings.rung(this));
        } catch (Throwable t) {
            Core.nativeDiag("skills: install ask failed: "
                + t.getClass().getSimpleName());
            showNote("The install could not be started.");
            return;
        }
        JSONObject askObj = parse(ask);
        if (askObj == null) {
            showNote("The install could not be started.");
            return;
        }
        if (askObj.has("error")) {
            String error = askObj.optString("error", "");
            showNote(error.isEmpty()
                ? "The install could not be started." : error);
            return;
        }
        ApprovalPrompt.show(this, askObj, decision -> {
            String res;
            try {
                res = Core.nativeSkillsInstallAnswer(name, decision);
            } catch (Throwable t) {
                Core.nativeDiag("skills: install answer failed: "
                    + t.getClass().getSimpleName());
                showNote("The install answer could not be saved.");
                return;
            }
            JSONObject result = parse(res);
            boolean installed = result != null
                && result.optBoolean("installed", false);
            if (!installed) {
                String reason = result == null ? ""
                    : result.optString("reason", "");
                showNote(reason.isEmpty()
                    ? "That playbook was not installed." : reason);
            }
            refresh();
        });
    }

    // ---- Remove ----------------------------------------------------

    private void confirmRemove(final String name) {
        new AlertDialog.Builder(this)
            .setMessage("Remove the playbook " + name + "? Its "
                + "folder is deleted from this phone. Built-in "
                + "playbooks cannot be removed.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Remove", (dialog, which) -> {
                String res;
                try {
                    res = Core.nativeSkillsRemoveUser(name);
                } catch (Throwable t) {
                    Core.nativeDiag("skills: remove failed: "
                        + t.getClass().getSimpleName());
                    showNote("That playbook could not be removed.");
                    return;
                }
                JSONObject result = parse(res);
                boolean removed = result != null
                    && result.optBoolean("removed", false);
                if (!removed) {
                    String reason = result == null ? ""
                        : result.optString("reason", "");
                    showNote(reason.isEmpty()
                        ? "That playbook could not be removed."
                        : reason);
                }
                refresh();
            })
            .show();
    }

    // ---- Import ------------------------------------------------------

    @Override
    protected void onActivityResult(int requestCode, int resultCode,
                                      Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQ_IMPORT_DOC) return;
        if (resultCode != RESULT_OK || data == null
                || data.getData() == null) {
            return;
        }
        runImport(data.getData());
    }

    /** Reads the picked file as UTF-8 text, capped at
     *  MAX_IMPORT_BYTES, and hands it to the core to
     *  import as a user playbook. The core's reason, good
     *  or bad, is shown in a popup. */
    private void runImport(Uri uri) {
        byte[] bytes;
        try {
            InputStream in = getContentResolver().openInputStream(uri);
            if (in == null) {
                showNote("The picked file could not be read. "
                    + "Nothing was imported.");
                return;
            }
            try {
                ByteArrayOutputStream buf = new ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int total = 0;
                int n;
                while ((n = in.read(chunk)) > 0) {
                    total += n;
                    if (total > MAX_IMPORT_BYTES) {
                        showNote("That file is too large to be "
                            + "a playbook. Nothing was imported.");
                        return;
                    }
                    buf.write(chunk, 0, n);
                }
                bytes = buf.toByteArray();
            } finally {
                in.close();
            }
        } catch (Throwable t) {
            Core.nativeDiag("skills: import read failed: "
                + t.getClass().getSimpleName());
            showNote("The picked file could not be read. "
                + "Nothing was imported.");
            return;
        }
        String res;
        try {
            String text = new String(bytes, "UTF-8");
            res = Core.nativeSkillsImportUser(text);
        } catch (Throwable t) {
            Core.nativeDiag("skills: import failed: "
                + t.getClass().getSimpleName());
            showNote("That file could not be imported.");
            return;
        }
        JSONObject result = parse(res);
        boolean ok = result != null && result.optBoolean("ok", false);
        String reason = result == null ? ""
            : result.optString("reason", "");
        showNote(reason.isEmpty()
            ? (ok ? "Playbook imported."
                : "That file could not be imported as a playbook.")
            : reason);
        refresh();
    }

    // ---- Seam reads and words ---------------------------------------

    private JSONObject catalogJson() {
        try {
            String json = Core.nativeSkillsCatalogJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("skills: catalog read failed: "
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

    /** True when a row is one the owner added, so it can
     *  be removed; built-in rows cannot. */
    private static boolean isUserRow(String source) {
        return !"built_in".equals(source);
    }

    /** The catalog's source word in plain words. */
    private static String sourceWords(String source) {
        if ("built_in".equals(source)) return "Built in";
        if ("user".equals(source)) return "Added by you";
        if (source == null || source.isEmpty()) return "Added by you";
        return source;
    }

    /** The catalog's state word in plain words. */
    private static String stateWords(String state) {
        if ("needs_approval".equals(state)) {
            return "Waiting for your approval";
        }
        if ("changed".equals(state)) {
            return "Changed since you approved it";
        }
        if ("approved".equals(state) || "built_in".equals(state)) {
            return "Ready";
        }
        return state == null ? "" : state;
    }

    private static String joinOrNone(JSONArray arr, String none) {
        String joined = joinNames(arr);
        return joined.isEmpty() ? none : joined;
    }

    private static String joinNames(JSONArray arr) {
        if (arr == null) return "";
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < arr.length(); i++) {
            String v = arr.optString(i, "");
            if (v.isEmpty()) continue;
            if (sb.length() > 0) sb.append(", ");
            sb.append(v);
        }
        return sb.toString();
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

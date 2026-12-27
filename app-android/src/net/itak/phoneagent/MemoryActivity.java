package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.ArrayAdapter;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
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

    /** Section words in picker order (NG25). Labels come
     *  from settings through the list JSON, never from a
     *  literal here; the word itself is the fallback. */
    private static final String[] SECTION_WORDS =
        {"SHARED", "CHAT", "CODE"};

    private LinearLayout host;
    private boolean syncing;
    private String pendingExportPassword;
    /** Project filter for the list (KG31): null shows every
     *  scope, an empty string shows the shared pool only,
     *  any other value shows that project only. */
    private String filterProject;
    /** Folder filter for the list: null shows all folders,
     *  "c:FACT" style names a built-in category folder,
     *  "f:Name" names a custom folder (NG24). */
    private String folderFilter;
    private static final String[] CATEGORIES = {
        "PROFILE", "PREFERENCE", "PROJECT", "DECISION", "FACT"};
    private static final String[] CATEGORY_LABELS = {
        "Profile", "Preference", "Project", "Decision", "Fact"};

    static String categoryLabel(String category) {
        for (int i = 0; i < CATEGORIES.length; i++) {
            if (CATEGORIES[i].equals(category)) return CATEGORY_LABELS[i];
        }
        return "Fact";
    }

    private JSONObject sectionLabels;

    /** The memory's owner id, or "" for the shared pool.
     *  org.json hands back the word "null" for a JSON null
     *  through optString, so the null case is checked
     *  first. */
    private static String agentOf(JSONObject m) {
        if (m == null || m.isNull("agent_id")) return "";
        return m.optString("agent_id", "");
    }

    private String sectionLabel(String word) {
        if (sectionLabels != null) {
            String label = sectionLabels.optString(word, "");
            if (!label.isEmpty()) return label;
        }
        return word;
    }

    /** A spinner over the three sections, preselected to
     *  the given word. Read the choice back with
     *  {@link #sectionWordOf(Spinner)}. */
    private Spinner sectionSpinner(String selectedWord) {
        String[] labels = new String[SECTION_WORDS.length];
        int selected = 0;
        for (int i = 0; i < SECTION_WORDS.length; i++) {
            labels[i] = sectionLabel(SECTION_WORDS[i]);
            if (SECTION_WORDS[i].equals(selectedWord)) selected = i;
        }
        Spinner spinner = new Spinner(this);
        ArrayAdapter<String> adapter = new ArrayAdapter<>(this,
            android.R.layout.simple_spinner_dropdown_item, labels);
        spinner.setAdapter(adapter);
        spinner.setSelection(selected);
        spinner.setLayoutParams(gapLp());
        return spinner;
    }

    private String sectionWordOf(Spinner spinner) {
        int at = spinner.getSelectedItemPosition();
        if (at < 0 || at >= SECTION_WORDS.length) return "SHARED";
        return SECTION_WORDS[at];
    }

    private EditText agentField(String current) {
        EditText field = new EditText(this);
        field.setHint("Pro id for a private memory (optional)");
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        if (current != null && !current.isEmpty()) {
            field.setText(current);
        }
        field.setLayoutParams(gapLp());
        return field;
    }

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
        sectionLabels = data == null ? null
            : data.optJSONObject("section_labels");
        host.addView(withGap(filterCard(data)));
        host.addView(withGap(listCard(data)));
        host.addView(withGap(foldersCard(data)));
        host.addView(withGap(MemoryDigestViews.mapCard(this)));
        host.addView(withGap(MemoryDigestViews.consolidationCard(
            this, this::rebuild)));
        host.addView(withGap(recallCard()));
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

    private boolean inFolder(JSONObject m) {
        if (folderFilter == null) return true;
        String folder = m.optString("folder", "");
        if (folderFilter.startsWith("c:")) {
            return (folder.isEmpty() || m.isNull("folder"))
                && folderFilter.substring(2)
                    .equals(m.optString("category", "FACT"));
        }
        return folderFilter.substring(2).equals(folder);
    }

    private void addFilterChips(LinearLayout card, JSONObject data) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        TextView all = pillButton("All folders");
        all.setOnClickListener(v -> { folderFilter = null; rebuild(); });
        row.addView(all);
        for (int i = 0; i < CATEGORIES.length; i++) {
            final String key = "c:" + CATEGORIES[i];
            TextView chip = pillButton(CATEGORY_LABELS[i]);
            chip.setOnClickListener(v -> { folderFilter = key; rebuild(); });
            row.addView(chip);
        }
        card.addView(row);
        JSONArray folders = data == null ? null
            : data.optJSONArray("folders");
        if (folders == null || folders.length() == 0) return;
        LinearLayout custom = new LinearLayout(this);
        custom.setOrientation(LinearLayout.HORIZONTAL);
        for (int i = 0; i < folders.length(); i++) {
            final String key = "f:" + folders.optString(i, "");
            TextView chip = pillButton(folders.optString(i, ""));
            chip.setOnClickListener(v -> { folderFilter = key; rebuild(); });
            custom.addView(chip);
        }
        card.addView(custom);
    }

    private View foldersCard(JSONObject data) {
        LinearLayout card = card();
        card.addView(sectionHeader("Folder"));
        TextView create = pillButton("New folder");
        create.setOnClickListener(v -> showFolderNameDialog(null));
        card.addView(create, gapLp());
        JSONArray folders = data == null ? null
            : data.optJSONArray("folders");
        if (folders != null) {
            for (int i = 0; i < folders.length(); i++) {
                final String name = folders.optString(i, "");
                if (name.isEmpty()) continue;
                LinearLayout row = new LinearLayout(this);
                row.setOrientation(LinearLayout.HORIZONTAL);
                TextView label = UiTheme.text(this, UiTheme.TEXT_BODY,
                    UiTheme.COLOR_TEXT, false);
                label.setText(name);
                label.setLayoutParams(new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
                row.addView(label);
                TextView rename = pillButton("Rename");
                rename.setOnClickListener(v -> showFolderNameDialog(name));
                row.addView(rename);
                TextView delete = pillButton("Delete folder");
                delete.setOnClickListener(v -> confirmDeleteFolder(name));
                row.addView(delete);
                card.addView(row, gapLp());
            }
        }
        return card;
    }

    private void showFolderNameDialog(final String current) {
        final EditText field = new EditText(this);
        field.setHint("Folder name");
        if (current != null) field.setText(current);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle(current == null ? "New folder" : "Rename folder")
            .setView(field)
            .setNegativeButton("Cancel", null)
            .setPositiveButton(current == null ? "Create" : "Save",
                (dialog, which) -> {
                    JSONObject action = new JSONObject();
                    try {
                        if (current == null) {
                            action.put("action", "create");
                            action.put("name",
                                field.getText().toString());
                        } else {
                            action.put("action", "rename");
                            action.put("name", current);
                            action.put("to",
                                field.getText().toString());
                        }
                    } catch (Throwable t) { return; }
                    JSONObject result = foldersAction(action);
                    if (result == null
                            || !result.optBoolean("ok", false)) {
                        showNote(result == null ? SAVE_FAILED_LINE
                            : result.optString("error",
                                SAVE_FAILED_LINE));
                        return;
                    }
                    rebuild();
                })
            .show();
    }

    private void confirmDeleteFolder(final String name) {
        new AlertDialog.Builder(this)
            .setTitle("Delete \"" + name + "\"?")
            .setMessage("Its memories move to their own "
                + "category folders. Nothing is deleted.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Delete folder", (dialog, which) -> {
                JSONObject action = new JSONObject();
                try {
                    action.put("action", "delete");
                    action.put("name", name);
                } catch (Throwable t) { return; }
                JSONObject result = foldersAction(action);
                if (result == null || !result.optBoolean("ok", false)) {
                    showNote(result == null ? SAVE_FAILED_LINE
                        : result.optString("error", SAVE_FAILED_LINE));
                    return;
                }
                if (("f:" + name).equals(folderFilter)) {
                    folderFilter = null;
                }
                rebuild();
            })
            .show();
    }

    private JSONObject foldersAction(JSONObject action) {
        try {
            String out = Core.nativeMemoryFolders(action.toString());
            return parse(out);
        } catch (Throwable t) {
            Core.nativeDiag("memory: folder action failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    private View filterCard(JSONObject data) {
        LinearLayout card = card();
        card.addView(sectionHeader("Show"));
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.addView(filterPill("All", null));
        String sharedLabel = data == null ? "Shared"
            : data.optString("scope_shared_label", "Shared");
        row.addView(filterPill(sharedLabel, ""));
        JSONArray projects = data == null ? null
            : data.optJSONArray("projects");
        if (projects != null) {
            for (int i = 0; i < projects.length(); i++) {
                String name = projects.optString(i, "");
                if (!name.isEmpty()) {
                    row.addView(filterPill(name, name));
                }
            }
        }
        card.addView(row, gapLp());
        return card;
    }

    private View filterPill(String label, final String value) {
        boolean active = value == null ? filterProject == null
            : value.equals(filterProject);
        TextView pill = pillButton(label);
        if (active) {
            pill.setTextColor(UiTheme.COLOR_ACCENT);
        }
        pill.setOnClickListener(v -> {
            filterProject = value;
            rebuild();
        });
        return pill;
    }

    private boolean inProject(JSONObject m) {
        if (filterProject == null) return true;
        return filterProject.equals(m.optString("project", ""));
    }

    private View listCard(JSONObject data) {
        LinearLayout card = card();
        card.addView(sectionHeader("Saved memories"));
        addFilterChips(card, data);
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
        int shown = 0;
        if (memories != null) {
            for (int i = 0; i < memories.length(); i++) {
                JSONObject m = memories.optJSONObject(i);
                if (m != null && inFolder(m) && inProject(m)) shown++;
            }
        }
        if (memories == null || memories.length() == 0 || shown == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText(memories != null && memories.length() > 0
                ? "No memories in this folder yet." : EMPTY_LINE);
            none.setLineSpacing(0, 1.3f);
            none.setLayoutParams(gapLp());
            card.addView(none);
            return card;
        }
        for (int i = 0; i < memories.length(); i++) {
            JSONObject m = memories.optJSONObject(i);
            if (m == null || !inFolder(m) || !inProject(m)) continue;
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
        StringBuilder metaText = new StringBuilder();
        metaText.append(m.optString("kind", "fact"))
            .append(" \u00B7 ")
            .append(m.optString("folder_label",
                categoryLabel(m.optString("category", "FACT"))
                    .toLowerCase(Locale.US)))
            .append(" \u00B7 from ")
            .append(source.isEmpty() ? "a chat" : source)
            .append(" \u00B7 ")
            .append(dateWord(m.optLong("created_unix", 0)))
            .append(" \u00B7 ")
            .append(sectionLabel(m.optString("section", "SHARED")))
            .append(" \u00B7 ")
            .append(m.optString("scope_label", "Shared"));
        if (m.optBoolean("pinned", false)) {
            metaText.append(" \u00B7 Pinned");
        }
        if (!m.optBoolean("enabled", true)) {
            metaText.append(" \u00B7 decayed, not recalled");
        }
        String agent = agentOf(m);
        if (!agent.isEmpty()) {
            metaText.append(" \u00B7 Private to ").append(agent);
        }
        meta.setText(metaText.toString());
        meta.setLayoutParams(gapLp());
        box.addView(meta);
        String keywords = m.optString("keywords", "");
        if (!keywords.isEmpty()) {
            TextView triggers = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            triggers.setText(m.optBoolean("trigger_only", false)
                ? "Only when: " + keywords
                : "Triggers: " + keywords);
            triggers.setLayoutParams(gapLp());
            box.addView(triggers);
        }
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        final long id = m.optLong("id", -1);
        TextView edit = pillButton("Edit");
        edit.setOnClickListener(v -> showEditDialog(id,
            m.optString("text", "")));
        buttons.addView(edit);
        TextView organise = pillButton("Organise");
        organise.setOnClickListener(v -> showOrganiseDialog(m));
        buttons.addView(organise);
        final boolean pinnedNow = m.optBoolean("pinned", false);
        TextView pin = pillButton(pinnedNow ? "Unpin" : "Pin");
        pin.setOnClickListener(v -> organiseField(id, "pinned",
            !pinnedNow));
        buttons.addView(pin);
        final boolean enabledNow = m.optBoolean("enabled", true);
        TextView enable = pillButton(enabledNow ? "Disable" : "Enable");
        enable.setOnClickListener(v -> organiseField(id, "enabled",
            !enabledNow));
        buttons.addView(enable);
        TextView move = pillButton("Move");
        move.setOnClickListener(v -> showMoveDialog(id,
            m.optString("section", "SHARED"),
            agentOf(m)));
        buttons.addView(move);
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
        final Spinner section = sectionSpinner("SHARED");
        card.addView(section);
        final EditText agent = agentField("");
        card.addView(agent);
        final EditText projectField = new EditText(this);
        projectField.setHint("Project (optional, blank is shared)");
        projectField.setTextColor(UiTheme.COLOR_TEXT);
        projectField.setHintTextColor(UiTheme.COLOR_MUTED);
        projectField.setLayoutParams(gapLp());
        card.addView(projectField);
        TextView save = pillButton("Save memory");
        save.setOnClickListener(v -> {
            String text = field.getText().toString().trim();
            if (text.isEmpty()) {
                showNote("Type the memory first, then save it.");
                return;
            }
            String answer = null;
            try {
                answer = Core.nativeMemoryAddChecked(text,
                    "Memory screen", sectionWordOf(section),
                    agent.getText().toString().trim());
            } catch (Throwable t) {
                Core.nativeDiag("memory: add from the memory "
                    + "screen failed: "
                    + t.getClass().getSimpleName());
            }
            JSONObject result = null;
            try {
                if (answer != null) result = new JSONObject(answer);
            } catch (Throwable ignored) {
                result = null;
            }
            if (result == null || !result.optBoolean("ok", false)) {
                String why = result == null ? ""
                    : result.optString("error", "");
                showNote(why.isEmpty() ? SAVE_FAILED_LINE : why);
                return;
            }
            if ("unchanged".equals(result.optString("action", ""))) {
                showNote("Already saved; no duplicate was created.");
            }
            String project = projectField.getText().toString().trim();
            if (!project.isEmpty()) {
                long savedId = result.optLong("id", -1);
                if (savedId >= 0) {
                    try {
                        Core.nativeMemorySetProject(savedId, project);
                    } catch (Throwable ignored) {
                    }
                }
            }
            rebuild();
        });
        card.addView(save, gapLp());
        return card;
    }

    /** The recall preview card (NG25): pick a section and
     *  an optional Pro id, type a topic, and see the exact
     *  block that viewer would recall. */
    private View recallCard() {
        LinearLayout card = card();
        card.addView(sectionHeader("Recall preview"));
        TextView line = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        line.setText("See what one mode, or one Pro, would "
            + "recall. Private memories show only to their "
            + "own Pro.");
        line.setLineSpacing(0, 1.3f);
        line.setLayoutParams(gapLp());
        card.addView(line);
        final Spinner section = sectionSpinner("CHAT");
        card.addView(section);
        final EditText agent = agentField("");
        card.addView(agent);
        final EditText query = new EditText(this);
        query.setHint("Topic to recall about");
        query.setTextColor(UiTheme.COLOR_TEXT);
        query.setHintTextColor(UiTheme.COLOR_MUTED);
        query.setLayoutParams(gapLp());
        card.addView(query);
        final TextView result = UiTheme.text(this,
            UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, false);
        result.setLineSpacing(0, 1.3f);
        result.setLayoutParams(gapLp());
        TextView preview = pillButton("Preview recall");
        preview.setOnClickListener(v -> {
            String block = "";
            try {
                String json = Core.nativeMemoryRecallScopedJson(
                    sectionWordOf(section),
                    agent.getText().toString().trim(),
                    query.getText().toString(), "local");
                block = new JSONObject(json)
                    .optString("block", "");
            } catch (Throwable t) {
                Core.nativeDiag("memory: recall preview failed: "
                    + t.getClass().getSimpleName());
            }
            result.setText(block.isEmpty()
                ? "Nothing would be recalled for that view."
                : block);
        });
        card.addView(preview, gapLp());
        card.addView(result);
        return card;
    }

    /** The move dialog (NG25): change one memory's section
     *  and owner. An empty Pro id returns the memory to the
     *  shared pool. */
    private void showMoveDialog(final long id, String section,
                                String agent) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        final Spinner spinner = sectionSpinner(section);
        box.addView(spinner);
        final EditText agentInput = agentField(agent);
        box.addView(agentInput);
        new AlertDialog.Builder(this)
            .setTitle("Move memory")
            .setView(box)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Move", (dialog, which) -> {
                boolean saved = false;
                try {
                    saved = Core.nativeMemorySetSection(id,
                        sectionWordOf(spinner),
                        agentInput.getText().toString().trim());
                } catch (Throwable t) {
                    Core.nativeDiag("memory: move from the "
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

    // ---- Organise (NG24) --------------------------------------

    private void organiseField(long id, String field, boolean value) {
        JSONObject org = new JSONObject();
        try {
            org.put(field, value);
        } catch (Throwable t) { return; }
        runOrganise(id, org);
    }

    private void runOrganise(long id, JSONObject org) {
        JSONObject result;
        try {
            result = parse(Core.nativeMemoryOrganise(id,
                org.toString()));
        } catch (Throwable t) {
            Core.nativeDiag("memory: organise failed: "
                + t.getClass().getSimpleName());
            result = null;
        }
        if (result == null || !result.optBoolean("ok", false)) {
            showNote(result == null ? SAVE_FAILED_LINE
                : result.optString("error", SAVE_FAILED_LINE));
            return;
        }
        rebuild();
    }

    /** The organise dialog: category chips, a folder
     *  field (a custom name, a built-in name, or empty
     *  for the category folder), trigger words with the
     *  original's help line, and the Only when triggered
     *  switch with its line. Pin and enable ride the row
     *  buttons. Saving goes through the core, which
     *  refuses in plain words. */
    private void showOrganiseDialog(final JSONObject m) {
        final long id = m.optLong("id", -1);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        TextView folderLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        folderLabel.setText("Folder");
        box.addView(folderLabel);
        final EditText folder = new EditText(this);
        String currentFolder = m.optString("folder", "");
        folder.setText(m.isNull("folder") ? "" : currentFolder);
        folder.setHint("Folder name, or empty for the category folder");
        folder.setTextColor(UiTheme.COLOR_TEXT);
        folder.setHintTextColor(UiTheme.COLOR_MUTED);
        box.addView(folder);
        TextView categoryLabelView = UiTheme.text(this,
            UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        categoryLabelView.setText("Category");
        box.addView(categoryLabelView);
        final String[] picked = {
            m.optString("category", "FACT")};
        LinearLayout chips = new LinearLayout(this);
        chips.setOrientation(LinearLayout.HORIZONTAL);
        for (int i = 0; i < CATEGORIES.length; i++) {
            final String cat = CATEGORIES[i];
            TextView chip = pillButton(CATEGORY_LABELS[i]);
            chip.setOnClickListener(v -> picked[0] = cat);
            chips.addView(chip);
        }
        box.addView(chips);
        TextView triggersLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        triggersLabel.setText("Trigger words");
        box.addView(triggersLabel);
        final EditText keywords = new EditText(this);
        keywords.setText(m.optString("keywords", ""));
        keywords.setHint("Optional. Separate with commas. When one "
            + "comes up, this memory is used first.");
        keywords.setTextColor(UiTheme.COLOR_TEXT);
        keywords.setHintTextColor(UiTheme.COLOR_MUTED);
        box.addView(keywords);
        LinearLayout triggerRow = new LinearLayout(this);
        triggerRow.setOrientation(LinearLayout.HORIZONTAL);
        triggerRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView triggerName = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        triggerName.setText("Only when triggered");
        triggerName.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        triggerRow.addView(triggerName);
        final Switch triggerSwitch = new Switch(this);
        triggerSwitch.setChecked(
            m.optBoolean("trigger_only", false));
        triggerRow.addView(triggerSwitch);
        box.addView(triggerRow);
        TextView triggerLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        triggerLine.setText("Leave this memory out unless one of "
            + "its trigger words comes up.");
        box.addView(triggerLine);
        new AlertDialog.Builder(this)
            .setTitle("Organise memory")
            .setView(box)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Save", (dialog, which) -> {
                JSONObject org = new JSONObject();
                try {
                    org.put("category", picked[0]);
                    org.put("folder",
                        folder.getText().toString().trim());
                    org.put("keywords",
                        keywords.getText().toString());
                    org.put("trigger_only",
                        triggerSwitch.isChecked());
                } catch (Throwable t) { return; }
                runOrganise(id, org);
            })
            .show();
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
                String answer = null;
                try {
                    answer = Core.nativeMemoryUpdateChecked(id,
                        text, current);
                } catch (Throwable t) {
                    Core.nativeDiag("memory: edit from the "
                        + "memory screen failed: "
                        + t.getClass().getSimpleName());
                }
                JSONObject result = null;
                try {
                    if (answer != null) {
                        result = new JSONObject(answer);
                    }
                } catch (Throwable ignored) {
                    result = null;
                }
                if (result == null
                        || !result.optBoolean("ok", false)) {
                    String why = result == null ? ""
                        : result.optString("error", "");
                    showNote(why.isEmpty() ? SAVE_FAILED_LINE
                        : why);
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

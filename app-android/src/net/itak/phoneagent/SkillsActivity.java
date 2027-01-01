package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputFilter;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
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
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The Playbooks screen, reached from the Settings row
 * "Playbooks". A playbook (a skill) is a short guide the
 * assistant loads for an app or a job: the catalog in the
 * Rust core owns what exists, what state each one is in,
 * and which ones load, and this screen only reads and
 * writes that seam. It carries the master switch, the
 * folder the owner's own playbooks live in with import
 * and new-skill actions, the playbook list grouped by
 * source with a per-skill on/off switch, search and
 * filters, a selection mode with bulk actions and undo,
 * a detail sheet with the full text, an editor, the
 * refusals the catalog recorded, and a test card that
 * shows what would load for a job.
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

    /** Intent extra (0.36.150): open straight into the
     *  new-skill editor. The Discover Skills tab's
     *  "Create manually" door sets it. */
    public static final String EXTRA_CREATE_MANUAL = "create_manual";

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

    public static final String NO_MATCH_LINE = "No skills match";
    public static final String NO_MATCH_HINT =
        "Try another search, or clear the filters to see "
        + "every skill.";

    private static final int REQ_IMPORT_DOC = 93;

    /** The largest file the import will read, in bytes: a
     *  playbook is a short guide, so anything past a
     *  megabyte is not one. */
    private static final int MAX_IMPORT_BYTES = 1024 * 1024;

    /** The search field cap, in characters. */
    private static final int SEARCH_MAX_CHARS = 120;

    /** How many supporting files the detail sheet lists
     *  before it folds the rest into a count. */
    private static final int SUPPORT_LIST_CAP = 40;

    /** Group titles in source order: the owner's own, the
     *  workspace's, then the ones that ship with the app. */
    private static final String[] GROUP_SOURCES =
        {"user", "project", "built_in"};
    private static final String[] GROUP_TITLES =
        {"Your skills", "This workspace", "Built in"};

    private LinearLayout host;
    private boolean syncing;
    private Dialog manifestSheet;
    private EditText jobField;
    private TextView testResult;

    /** List view state: the search text, the status filter
     *  ("all", "enabled", "disabled"), and the source
     *  filter ("" for every source). These live on the
     *  screen, not in the core: they only shape what the
     *  list shows. */
    private String searchText = "";
    private String statusFilter = "all";
    private String sourceFilter = "";

    /** Selection mode state: the names picked by long
     *  press, held by name so a refresh keeps the picks. */
    private final Set<String> selected = new HashSet<>();
    private boolean selectionMode = false;

    /** The last bulk change, for Undo: the names that
     *  actually changed, the state they were moved to, and
     *  whether it was a delete. Cleared by the next bulk
     *  action; a delete cannot be undone, so it never
     *  lands here. */
    private List<String> undoNames;
    private boolean undoTarget;
    private String undoLabel = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("skills screen opened");
        // Beacon telemetry (0.36.94, KG36): event names
        // and counts only, never a skill's name or text.
        // The event names are the pa-skills diag module's.
        try { Core.nativePulse("skills_catalog_shown"); } catch (Throwable ignored) {}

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
        // The Discover Skills tab's create door
        // (0.36.150): opened with this extra, the screen
        // goes straight to the new-skill editor, the
        // same editor the New skill button opens.
        if (getIntent() != null && getIntent().getBooleanExtra(
                EXTRA_CREATE_MANUAL, false)) {
            showEditor(null, null);
        }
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
        if (selectionMode) {
            host.addView(withGap(selectionCard(catalog)));
        }
        if (undoNames != null && !undoNames.isEmpty()) {
            host.addView(withGap(undoCard()));
        }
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
            + "SKILL.md file, or write a new one here:");
        how.setLineSpacing(0, 1.3f);
        how.setLayoutParams(gapLp());
        card.addView(how);
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        TextView importBtn = pillButton("Import a playbook file");
        importBtn.setOnClickListener(v -> {
            Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            pick.addCategory(Intent.CATEGORY_OPENABLE);
            pick.setType("*/*");
            startActivityForResult(pick, REQ_IMPORT_DOC);
        });
        buttons.addView(importBtn);
        TextView newBtn = pillButton("New skill");
        newBtn.setOnClickListener(v -> showEditor(null, null));
        buttons.addView(newBtn);
        card.addView(buttons, gapLp());
        return card;
    }

    // ---- The list: header, search, chips, groups -----------------

    /** Every catalog row as a small record, so the list,
     *  the counts, and the selection all read the same
     *  shape. */
    private static class Row {
        String name;
        String description;
        String category;
        String source;
        String state;
        boolean enabled;
        JSONArray apps;
    }

    private List<Row> rowsOf(JSONObject catalog) {
        List<Row> rows = new ArrayList<>();
        JSONArray skills = catalog.optJSONArray("skills");
        if (skills == null) return rows;
        for (int i = 0; i < skills.length(); i++) {
            JSONObject s = skills.optJSONObject(i);
            if (s == null) continue;
            Row r = new Row();
            r.name = s.optString("name", "");
            r.description = s.optString("description", "");
            r.category = s.optString("category", "general");
            r.source = s.optString("source", "");
            r.state = s.optString("state", "");
            r.enabled = s.optBoolean("enabled", true);
            r.apps = s.optJSONArray("apps");
            rows.add(r);
        }
        return rows;
    }

    /** The rows the current search and filters leave
     *  visible. Search words all have to hit the name,
     *  the description, or the category. */
    private List<Row> visibleRows(List<Row> rows) {
        List<Row> out = new ArrayList<>();
        String[] words = searchText.trim().toLowerCase()
            .split("\\s+");
        for (Row r : rows) {
            if ("enabled".equals(statusFilter) && !r.enabled) {
                continue;
            }
            if ("disabled".equals(statusFilter) && r.enabled) {
                continue;
            }
            if (!sourceFilter.isEmpty()
                    && !sourceFilter.equals(r.source)) {
                continue;
            }
            boolean ok = true;
            for (String w : words) {
                if (w.isEmpty()) continue;
                if (!r.name.toLowerCase().contains(w)
                        && !r.description.toLowerCase().contains(w)
                        && !r.category.toLowerCase().contains(w)) {
                    ok = false;
                    break;
                }
            }
            if (ok) out.add(r);
        }
        return out;
    }

    private View listCard(JSONObject catalog) {
        LinearLayout card = card();
        List<Row> rows = rowsOf(catalog);
        int total = rows.size();
        int on = 0;
        for (Row r : rows) if (r.enabled) on++;
        TextView header = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        header.setText(on + " of " + total + " enabled");
        card.addView(header);
        if (total == 0) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            none.setText(EMPTY_LINE);
            none.setLineSpacing(0, 1.3f);
            none.setLayoutParams(gapLp());
            card.addView(none);
            return card;
        }
        EditText search = searchField();
        card.addView(search, gapLp());
        if (searchWantsFocus) {
            searchWantsFocus = false;
            search.requestFocus();
            search.setSelection(search.getText().length());
        }
        card.addView(chipRow(statusChips(rows)), gapLp());
        card.addView(chipRow(sourceChips(rows)), gapLp());
        List<Row> visible = visibleRows(rows);
        if (visible.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            none.setText(NO_MATCH_LINE);
            none.setLineSpacing(0, 1.3f);
            none.setLayoutParams(gapLp());
            card.addView(none);
            TextView hint = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            hint.setText(NO_MATCH_HINT);
            hint.setLineSpacing(0, 1.3f);
            hint.setLayoutParams(gapLp());
            card.addView(hint);
            return card;
        }
        for (int g = 0; g < GROUP_SOURCES.length; g++) {
            List<Row> group = new ArrayList<>();
            for (Row r : visible) {
                if (GROUP_SOURCES[g].equals(r.source)) group.add(r);
            }
            if (group.isEmpty()) continue;
            int groupOn = 0;
            for (Row r : group) if (r.enabled) groupOn++;
            TextView groupHeader = UiTheme.text(this,
                UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
            groupHeader.setText(GROUP_TITLES[g] + " \u00B7 "
                + groupOn + " of " + group.size() + " on");
            groupHeader.setLayoutParams(gapLp());
            card.addView(groupHeader);
            for (Row r : group) {
                card.addView(skillRow(r), gapLp());
            }
        }
        return card;
    }

    /** Set by the search field's watcher so the rebuilt
     *  screen hands focus back to the fresh field: a
     *  refresh per keystroke must not eat the typing. */
    private boolean searchWantsFocus = false;

    private EditText searchField() {
        final EditText field = new EditText(this);
        field.setText(searchText);
        field.setHint("Search skills");
        field.setSingleLine(true);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        field.setFilters(new InputFilter[]{
            new InputFilter.LengthFilter(SEARCH_MAX_CHARS)});
        field.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                String next = s.toString();
                if (!next.equals(searchText)) {
                    searchText = next;
                    // The whole screen refresh is simplest;
                    // the field is re-seeded from searchText
                    // and focus is handed back by listCard.
                    searchWantsFocus = true;
                    refresh();
                }
            }
        });
        return field;
    }

    /** One chip in a filter row: a label with its count,
     *  bold when it is the picked filter. */
    private TextView chip(String label, boolean picked,
                          Runnable onTap) {
        TextView chip = UiTheme.text(this, UiTheme.TEXT_SMALL,
            picked ? UiTheme.COLOR_TEXT : UiTheme.COLOR_MUTED,
            picked);
        chip.setText(label);
        chip.setContentDescription(label);
        int h = UiTheme.dp(this, UiTheme.GAP);
        chip.setPadding(h, h / 2, h, h / 2);
        chip.setBackground(UiTheme.rounded(this,
            picked ? UiTheme.COLOR_SEG_SELECTED
                : UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        chip.setOnClickListener(v -> onTap.run());
        return chip;
    }

    private View chipRow(List<TextView> chips) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        for (TextView c : chips) {
            LinearLayout.LayoutParams lp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            lp.rightMargin = UiTheme.dp(this, UiTheme.GAP);
            c.setLayoutParams(lp);
            row.addView(c);
        }
        return row;
    }

    private List<TextView> statusChips(List<Row> rows) {
        int on = 0;
        for (Row r : rows) if (r.enabled) on++;
        List<TextView> chips = new ArrayList<>();
        chips.add(chip("All " + rows.size(),
            "all".equals(statusFilter), () -> {
                statusFilter = "all";
                refresh();
            }));
        chips.add(chip("Enabled " + on,
            "enabled".equals(statusFilter), () -> {
                statusFilter = "enabled";
                refresh();
            }));
        chips.add(chip("Disabled " + (rows.size() - on),
            "disabled".equals(statusFilter), () -> {
                statusFilter = "disabled";
                refresh();
            }));
        return chips;
    }

    private List<TextView> sourceChips(List<Row> rows) {
        Map<String, Integer> counts = new LinkedHashMap<>();
        for (Row r : rows) {
            Integer c = counts.get(r.source);
            counts.put(r.source, c == null ? 1 : c + 1);
        }
        List<TextView> chips = new ArrayList<>();
        chips.add(chip("Every source",
            sourceFilter.isEmpty(), () -> {
                sourceFilter = "";
                refresh();
            }));
        for (int g = 0; g < GROUP_SOURCES.length; g++) {
            final String source = GROUP_SOURCES[g];
            Integer count = counts.get(source);
            if (count == null) continue;
            chips.add(chip(GROUP_TITLES[g] + " " + count,
                source.equals(sourceFilter), () -> {
                    sourceFilter = source;
                    refresh();
                }));
        }
        return chips;
    }

    private View skillRow(final Row r) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        if (selectionMode && selected.contains(r.name)) {
            box.setBackground(UiTheme.rounded(this,
                UiTheme.COLOR_SEG_SELECTED, UiTheme.RADIUS_CARD));
            int p = UiTheme.dp(this, 6);
            box.setPadding(p, p, p, p);
        }
        LinearLayout titleRow = new LinearLayout(this);
        titleRow.setOrientation(LinearLayout.HORIZONTAL);
        titleRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(selectionMode
            ? (selected.contains(r.name) ? "[x] " : "[ ] ")
                + r.name
            : r.name);
        title.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        titleRow.addView(title);
        final Switch sw = new Switch(this);
        sw.setChecked(r.enabled);
        sw.setContentDescription("Enable " + r.name);
        sw.setOnCheckedChangeListener((button, checked) -> {
            if (syncing) return;
            boolean saved = false;
            try {
                saved = Core.nativeSkillsSetSkillEnabled(r.name,
                    checked);
            } catch (Throwable t) {
                Core.nativeDiag("skills: per-skill switch save "
                    + "failed: " + t.getClass().getSimpleName());
            }
            if (saved) {
                refresh();
            } else {
                revert(sw, !checked);
                showNote(SAVE_FAILED_LINE);
            }
        });
        titleRow.addView(sw);
        box.addView(titleRow);
        if (!r.description.isEmpty()) {
            TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            body.setText(r.description);
            body.setLineSpacing(0, 1.3f);
            body.setLayoutParams(gapLp());
            box.addView(body);
        }
        StringBuilder meta = new StringBuilder();
        meta.append(sourceWords(r.source));
        meta.append(" \u00B7 ").append(stateWords(r.state));
        if (r.category != null && !r.category.isEmpty()
                && !"general".equals(r.category)) {
            meta.append(" \u00B7 ").append(r.category);
        }
        if (r.apps != null && r.apps.length() > 0) {
            String first = r.apps.optString(0, "");
            if (!first.isEmpty()) {
                meta.append(" \u00B7 For ").append(first);
            }
        }
        TextView metaView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        metaView.setText(meta.toString());
        metaView.setLayoutParams(gapLp());
        box.addView(metaView);
        box.setOnClickListener(v -> {
            if (selectionMode) {
                toggleSelected(r.name);
            } else {
                showDetail(r.name, r.state, r.source);
            }
        });
        box.setOnLongClickListener(v -> {
            if (!selectionMode) {
                selectionMode = true;
                selected.add(r.name);
                refresh();
            } else {
                toggleSelected(r.name);
            }
            return true;
        });
        return box;
    }

    private void toggleSelected(String name) {
        if (selected.contains(name)) {
            selected.remove(name);
        } else {
            selected.add(name);
        }
        if (selected.isEmpty()) selectionMode = false;
        refresh();
    }

    // ---- Selection mode and undo --------------------------------

    private View selectionCard(JSONObject catalog) {
        LinearLayout card = card();
        TextView header = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        header.setText(selected.size() + " selected");
        card.addView(header);
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        TextView enable = pillButton("Enable");
        enable.setOnClickListener(v -> {
            captureUndoSet(catalog, true);
            bulkSetEnabled(true);
        });
        buttons.addView(enable);
        TextView disable = pillButton("Disable");
        disable.setOnClickListener(v -> {
            captureUndoSet(catalog, false);
            bulkSetEnabled(false);
        });
        buttons.addView(disable);
        // Delete only ever touches the owner's own skills;
        // it is offered only when the pick holds one.
        boolean anyUser = false;
        for (Row r : rowsOf(catalog)) {
            if (selected.contains(r.name)
                    && "user".equals(r.source)) {
                anyUser = true;
                break;
            }
        }
        if (anyUser) {
            TextView delete = pillButton("Delete");
            delete.setOnClickListener(v -> bulkDelete(catalog));
            buttons.addView(delete);
        }
        TextView done = pillButton("Done");
        done.setOnClickListener(v -> {
            selectionMode = false;
            selected.clear();
            refresh();
        });
        buttons.addView(done);
        card.addView(buttons, gapLp());
        return card;
    }

    /** Bulk enable or disable through the one native call
     *  that reports how many actually changed, so Undo
     *  restores exactly that set. */
    private void bulkSetEnabled(boolean on) {
        JSONArray names = new JSONArray();
        for (String n : selected) names.put(n);
        int changed;
        try {
            changed = Core.nativeSkillsSetSkillsEnabled(
                names.toString(), on);
        } catch (Throwable t) {
            Core.nativeDiag("skills: bulk switch failed: "
                + t.getClass().getSimpleName());
            showNote(SAVE_FAILED_LINE);
            return;
        }
        if (changed > 0) {
            // Undo restores exactly the set the call
            // changed: the picked names that were in the
            // opposite state before the call, captured by
            // captureUndoSet from the pre-change catalog.
            undoNames = pendingOpposite;
            undoTarget = !on;
            undoLabel = (on ? "Enabled " : "Disabled ")
                + changed + " skill" + (changed == 1 ? "" : "s")
                + ".";
        }
        selectionMode = false;
        selected.clear();
        refresh();
    }

    /** The picked names sitting in the opposite state
     *  from a bulk move, captured from the catalog just
     *  before the move lands: exactly the set the move
     *  will change, and the set Undo flips back. */
    private List<String> pendingOpposite = new ArrayList<>();

    private void captureUndoSet(JSONObject catalog, boolean on) {
        pendingOpposite = new ArrayList<>();
        for (Row r : rowsOf(catalog)) {
            if (selected.contains(r.name) && r.enabled != on) {
                pendingOpposite.add(r.name);
            }
        }
    }

    private void bulkDelete(JSONObject catalog) {
        final List<String> targets = new ArrayList<>();
        for (Row r : rowsOf(catalog)) {
            if (selected.contains(r.name)
                    && "user".equals(r.source)) {
                targets.add(r.name);
            }
        }
        if (targets.isEmpty()) return;
        new AlertDialog.Builder(this)
            .setMessage("Delete " + targets.size()
                + " of your skills? Their folders are deleted "
                + "from this phone. This cannot be undone.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Delete", (dialog, which) -> {
                int gone = 0;
                for (String name : targets) {
                    try {
                        String res = Core.nativeSkillsRemoveUser(name);
                        JSONObject result = parse(res);
                        if (result != null
                                && result.optBoolean("removed",
                                    false)) {
                            gone++;
                        }
                    } catch (Throwable t) {
                        Core.nativeDiag("skills: bulk delete "
                            + "failed: "
                            + t.getClass().getSimpleName());
                    }
                }
                undoNames = null;
                selectionMode = false;
                selected.clear();
                showNote("Deleted " + gone + " skill"
                    + (gone == 1 ? "" : "s") + ".");
                refresh();
            })
            .show();
    }

    private View undoCard() {
        LinearLayout card = card();
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView label = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        label.setText(undoLabel);
        label.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(label);
        TextView undo = pillButton("Undo");
        undo.setOnClickListener(v -> {
            JSONArray names = new JSONArray();
            for (String n : undoNames) names.put(n);
            try {
                Core.nativeSkillsSetSkillsEnabled(
                    names.toString(), undoTarget);
            } catch (Throwable t) {
                Core.nativeDiag("skills: undo failed: "
                    + t.getClass().getSimpleName());
            }
            undoNames = null;
            refresh();
        });
        row.addView(undo);
        card.addView(row);
        return card;
    }

    // ---- Detail sheet and editor --------------------------------

    /** The detail sheet for one skill, read fresh from the
     *  core's document seam: where it came from, its
     *  on/off switch with the line that says what the
     *  switch does, the full text with a preview/markdown
     *  toggle, a copy action, the supporting files, the
     *  folder it lives in, and the install button when it
     *  is waiting for approval. */
    private void showDetail(final String name, final String state,
                            String rowSource) {
        String out;
        try {
            out = Core.nativeSkillsDocumentJson(name);
        } catch (Throwable t) {
            Core.nativeDiag("skills: document read failed: "
                + t.getClass().getSimpleName());
            showNote("That playbook could not be read.");
            return;
        }
        JSONObject doc = parse(out);
        if (doc == null || !doc.optBoolean("found", false)) {
            String error = doc == null ? ""
                : doc.optString("error", "");
            showNote(error.isEmpty()
                ? "That playbook could not be read." : error);
            return;
        }
        final String source = doc.optString("source", rowSource);
        final String content = doc.optString("content", "");
        LinearLayout contentBox = new LinearLayout(this);
        contentBox.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(this, UiTheme.PAD_CARD);
        contentBox.setPadding(pad, pad, pad, pad);
        TextView title = UiTheme.text(this, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(name);
        contentBox.addView(title);
        contentBox.addView(manifestLine("From: "
            + sourceWords(source) + " \u00B7 "
            + stateWords(doc.optString("state", state))));
        String category = doc.optString("category", "");
        if (!category.isEmpty() && !"general".equals(category)) {
            contentBox.addView(manifestLine("Category: "
                + category));
        }

        // The enable switch and its hint.
        LinearLayout switchRow = new LinearLayout(this);
        switchRow.setOrientation(LinearLayout.HORIZONTAL);
        switchRow.setGravity(Gravity.CENTER_VERTICAL);
        final TextView hint = UiTheme.text(this,
            UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        hint.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        switchRow.addView(hint);
        final Switch sw = new Switch(this);
        sw.setChecked(doc.optBoolean("enabled", true));
        sw.setContentDescription("Enable " + name);
        switchRow.addView(sw);
        contentBox.addView(switchRow);
        final Runnable setHint = () -> hint.setText(sw.isChecked()
            ? "The model sees this skill in its catalog and "
                + "loads it when it fits."
            : "Hidden from the model until you turn it back "
                + "on.");
        setHint.run();
        sw.setOnCheckedChangeListener((button, checked) -> {
            if (syncing) return;
            boolean saved = false;
            try {
                saved = Core.nativeSkillsSetSkillEnabled(name,
                    checked);
            } catch (Throwable t) {
                Core.nativeDiag("skills: detail switch save "
                    + "failed: " + t.getClass().getSimpleName());
            }
            if (saved) {
                setHint.run();
            } else {
                revert(sw, !checked);
                showNote(SAVE_FAILED_LINE);
            }
        });

        // The text, with a preview (rendered as plain text,
        // the shell has no markdown renderer, so preview is
        // the readable body) and markdown (the raw file)
        // toggle.
        final TextView bodyView = UiTheme.text(this,
            UiTheme.TEXT_NOTE, UiTheme.COLOR_TEXT, false);
        bodyView.setLineSpacing(0, 1.3f);
        bodyView.setLayoutParams(gapLp());
        final boolean[] markdown = {false};
        bodyView.setText(previewText(content));
        contentBox.addView(bodyView);
        LinearLayout textButtons = new LinearLayout(this);
        textButtons.setOrientation(LinearLayout.HORIZONTAL);
        TextView toggle = pillButton("Markdown");
        toggle.setOnClickListener(v -> {
            markdown[0] = !markdown[0];
            if (markdown[0]) {
                bodyView.setText(content);
                bodyView.setTypeface(Typeface.MONOSPACE);
                toggle.setText("Preview");
            } else {
                bodyView.setText(previewText(content));
                bodyView.setTypeface(Typeface.DEFAULT);
                toggle.setText("Markdown");
            }
        });
        textButtons.addView(toggle);
        TextView copy = pillButton("Copy");
        copy.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager)
                getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText(
                    "SKILL.md", content));
                showNote("The skill text was copied.");
            }
        });
        textButtons.addView(copy);
        contentBox.addView(textButtons);

        JSONArray linked = doc.optJSONArray("linked_files");
        if (linked != null && linked.length() > 0) {
            contentBox.addView(manifestLine("Supporting files:"));
            int shown = Math.min(linked.length(),
                SUPPORT_LIST_CAP);
            for (int i = 0; i < shown; i++) {
                contentBox.addView(manifestLine("- "
                    + linked.optString(i, "")));
            }
            if (linked.length() > shown) {
                contentBox.addView(manifestLine("+"
                    + (linked.length() - shown) + " more"));
            }
        }
        String folderPath = doc.optString("folder_path", "");
        if (!folderPath.isEmpty()) {
            contentBox.addView(manifestLine("Folder: "
                + folderPath));
        }

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        if ("project".equals(source)) {
            contentBox.addView(manifestLine("This skill lives "
                + "in the workspace's .harness/skills folder. "
                + "Edit it there."));
        } else {
            TextView edit = pillButton("built_in".equals(source)
                ? "Edit a copy" : "Edit");
            edit.setOnClickListener(v -> {
                if (manifestSheet != null) manifestSheet.dismiss();
                showEditor(name, content);
            });
            actions.addView(edit);
        }
        if ("user".equals(source)) {
            TextView remove = pillButton("Remove");
            remove.setOnClickListener(v -> {
                if (manifestSheet != null) manifestSheet.dismiss();
                confirmRemove(name);
            });
            actions.addView(remove);
        }
        contentBox.addView(actions);
        if ("built_in".equals(source)) {
            contentBox.addView(manifestLine("Saving keeps your "
                + "own copy, which replaces the bundled skill. "
                + "Delete your copy later to go back to the "
                + "original."));
        }
        if ("needs_approval".equals(state)
                || "changed".equals(state)) {
            Button install = UiTheme.primaryButton(this,
                "Install this playbook");
            install.setLayoutParams(gapLp());
            install.setOnClickListener(v -> {
                if (manifestSheet != null) manifestSheet.dismiss();
                startInstall(name);
            });
            contentBox.addView(install);
        }
        ScrollView sheetScroll = new ScrollView(this);
        sheetScroll.addView(contentBox);
        manifestSheet = SheetUi.cardSheet(this, sheetScroll);
    }

    /** The preview shape of a skill's text: the body with
     *  the frontmatter folded away, since the facts it
     *  carries are already lines on the sheet. */
    private static String previewText(String content) {
        if (content == null) return "";
        String text = content.replace("\r\n", "\n");
        if (text.startsWith("---")) {
            int close = text.indexOf("\n---", 3);
            if (close >= 0) {
                int after = text.indexOf('\n', close + 4);
                if (after >= 0) {
                    return text.substring(after + 1).trim();
                }
            }
        }
        return text.trim();
    }

    /** The editor: one full-screen dialog with a single
     *  monospace field holding the whole SKILL.md, live
     *  validation under it (the error, or the character
     *  counter), the catalog line the skill will show as,
     *  and a save that stays disabled until the text is
     *  valid. Closing with unsaved changes asks first.
     *  A null name is a new skill, started from the
     *  template; a built-in name edits a copy, and the
     *  sheet already said what saving does then. */
    private void showEditor(final String name,
                            final String initialText) {
        final Dialog dialog = new Dialog(this);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        box.setPadding(pad, pad, pad, pad);
        TextView title = UiTheme.text(this,
            UiTheme.TEXT_SHEET_TITLE, UiTheme.COLOR_TEXT, true);
        title.setText(name == null ? "New skill"
            : "Edit " + name);
        box.addView(title);
        TextView fieldLabel = UiTheme.text(this,
            UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        fieldLabel.setText("SKILL.md");
        fieldLabel.setLayoutParams(gapLp());
        box.addView(fieldLabel);
        final EditText field = new EditText(this);
        field.setTypeface(Typeface.MONOSPACE);
        field.setTextSize(13);
        field.setTextColor(UiTheme.COLOR_TEXT);
        field.setHintTextColor(UiTheme.COLOR_MUTED);
        field.setGravity(Gravity.TOP | Gravity.LEFT);
        final String start = initialText != null ? initialText
            : templateText();
        field.setText(start);
        LinearLayout.LayoutParams fieldLp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        fieldLp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        box.addView(field, fieldLp);
        final TextView status = UiTheme.text(this,
            UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        status.setLineSpacing(0, 1.3f);
        status.setLayoutParams(gapLp());
        box.addView(status);
        final TextView catalogLine = UiTheme.text(this,
            UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        catalogLine.setLineSpacing(0, 1.3f);
        box.addView(catalogLine);
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        buttons.setLayoutParams(gapLp());
        final Button save = UiTheme.primaryButton(this, "Save");
        save.setEnabled(false);
        buttons.addView(save);
        TextView cancel = pillButton("Cancel");
        buttons.addView(cancel);
        box.addView(buttons);

        final boolean[] dirty = {false};
        final Runnable validate = () -> {
            String text = field.getText().toString();
            dirty[0] = !text.equals(start);
            JSONObject v = parse(validateUser(text));
            if (v == null) {
                status.setText("The text could not be checked.");
                save.setEnabled(false);
                return;
            }
            long chars = v.optLong("chars", 0);
            long max = v.optLong("max_chars", 0);
            if (v.optBoolean("ok", false)) {
                status.setText(chars + " / " + max
                    + " characters");
                catalogLine.setText("Catalog line: "
                    + v.optString("name", "") + " \u00B7 "
                    + v.optString("description", ""));
                save.setEnabled(true);
            } else {
                status.setText(v.optString("error",
                    "That text is not a skill yet."));
                catalogLine.setText("");
                save.setEnabled(false);
            }
        };
        field.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                validate.run();
            }
        });
        validate.run();
        save.setOnClickListener(v -> {
            String text = field.getText().toString();
            String res;
            try {
                res = Core.nativeSkillsSaveUser(text);
            } catch (Throwable t) {
                Core.nativeDiag("skills: editor save failed: "
                    + t.getClass().getSimpleName());
                showNote(SAVE_FAILED_LINE);
                return;
            }
            JSONObject result = parse(res);
            if (result != null && result.optBoolean("ok", false)) {
                String savedName = result.optString("name", "");
                dialog.dismiss();
                refresh();
                showNote("Saved " + savedName);
                showDetail(savedName, "", "");
            } else {
                String error = result == null ? ""
                    : result.optString("error", "");
                showNote(error.isEmpty() ? SAVE_FAILED_LINE
                    : error);
            }
        });
        cancel.setOnClickListener(v -> {
            if (!dirty[0]) {
                dialog.dismiss();
                return;
            }
            new AlertDialog.Builder(this)
                .setMessage("Discard your changes?")
                .setNegativeButton("Keep editing", null)
                .setPositiveButton("Discard",
                    (d, which) -> dialog.dismiss())
                .show();
        });
        dialog.setContentView(box);
        Window window = dialog.getWindow();
        if (window != null) {
            window.setLayout(
                WindowManager.LayoutParams.MATCH_PARENT,
                WindowManager.LayoutParams.MATCH_PARENT);
        }
        dialog.show();
    }

    private String templateText() {
        try {
            String text = Core.nativeSkillsTemplate();
            return text == null ? "" : text;
        } catch (Throwable t) {
            Core.nativeDiag("skills: template read failed: "
                + t.getClass().getSimpleName());
            return "";
        }
    }

    private String validateUser(String text) {
        try {
            return Core.nativeSkillsValidateUser(text);
        } catch (Throwable t) {
            Core.nativeDiag("skills: validate failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    // ---- Refusals and the test card ------------------------------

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

    // ---- Install --------------------------------------------------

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

    /** The catalog's source word in plain words. */
    private static String sourceWords(String source) {
        if ("built_in".equals(source)) return "Built in";
        if ("user".equals(source)) return "Added by you";
        if ("project".equals(source)) return "This workspace";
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

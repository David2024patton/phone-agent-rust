package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.os.Handler;
import android.os.Looper;
import android.text.Editable;
import android.text.InputFilter;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The custom reasoning editor (NG10 R5, 0.36.25): the
 * surface behind the model picker's "Customize thinking"
 * and "Add thinking level" menu entries, on the picker's
 * bottom sheet shape.
 *
 * One config per routed door and model: a vocabulary of
 * level names ordered lowest to highest, plus an
 * optional CEL request mapping. The config lives only in
 * the core's global store under the routed-identity key
 * the core computes; this sheet only edits it. All logic
 * (keying, seeding, normalization, validation, preview
 * evaluation) lives in the Rust core behind the
 * nativeReasoning* seam; the sheet holds the working
 * level list and the mapping text, renders the per-level
 * request-fields preview the core evaluates, and saves
 * only what the core's validation returns.
 *
 * Save runs the full validation first; a refusal (a bad
 * level list, a mapping that does not evaluate, a mapping
 * on a local model) shows in the plain popup shape with
 * the core's exact text, never as an inline line. Use
 * defaults deletes the stored config, and the model's
 * native ladder returns.
 */
public final class CustomReasoningSheet {
    private CustomReasoningSheet() {}

    /** Called after a save or a Use defaults delete lands,
     *  so the host re-resolves its thinking row. */
    public interface Changed {
        void onChanged();
    }

    private static final int PREVIEW_DEBOUNCE_MS = 300;

    private static final class State {
        Activity act;
        String providerId = "";
        String baseUrl = "";
        String modelId = "";
        String wireToken = "chat";
        String liveJson = "";
        boolean local;
        String key = "";
        String inheritedMapping;
        boolean hasSaved;
        final List<String> levels = new ArrayList<>();
        final List<EditText> levelFields = new ArrayList<>();
        int levelsMax = 16;
        int nameMaxChars = 32;
        int mappingMaxChars = 8192;
        LinearLayout levelsBox;
        EditText mappingField;
        LinearLayout previewBox;
        Button addButton;
        Dialog dialog;
        Changed changed;
        final Handler handler = new Handler(Looper.getMainLooper());
        final Runnable previewRun = new Runnable() {
            @Override public void run() { refreshPreview(thisState); }
        };
        State thisState;
    }

    /**
     * Opens the editor for one door and model. The open
     * data (config key, any saved config, the seed
     * vocabulary, the inherited mapping) comes from the
     * core in one call. addMode appends one blank level
     * row to the starting list, the menu's Add entry.
     */
    public static void show(Activity act, String providerId,
                            String baseUrl, String modelId,
                            String wireToken, String liveJson,
                            boolean local, String providerName,
                            String modelName, boolean addMode,
                            Changed changed) {
        final State st = new State();
        st.thisState = st;
        st.act = act;
        st.providerId = providerId == null ? "" : providerId;
        st.baseUrl = baseUrl == null ? "" : baseUrl;
        st.modelId = modelId == null ? "" : modelId;
        st.wireToken = wireToken == null ? "chat" : wireToken;
        st.liveJson = liveJson == null ? "" : liveJson;
        st.local = local;
        st.changed = changed;
        st.levelsMax = ProviderPresets.configInt(
            ProviderPresets.CONFIG_THINKING_CUSTOM_LEVELS_MAX, 16);
        st.nameMaxChars = ProviderPresets.configInt(
            ProviderPresets.CONFIG_THINKING_CUSTOM_LEVEL_NAME_MAX, 32);
        st.mappingMaxChars = ProviderPresets.configInt(
            ProviderPresets.CONFIG_THINKING_MAPPING_MAX_CHARS, 8192);

        String help = "";
        String mapping = "";
        try {
            String json = Core.nativeReasoningEditorJson(
                st.providerId, st.baseUrl, st.modelId, st.wireToken,
                st.liveJson, st.local);
            JSONObject open = new JSONObject(
                json == null ? "{}" : json);
            st.key = open.optString("key", "");
            help = open.optString("help", "");
            JSONObject saved = open.optJSONObject("saved");
            JSONArray seed = open.optJSONArray("seedLevels");
            if (saved != null) {
                st.hasSaved = true;
                JSONArray savedLevels = saved.optJSONArray("levels");
                if (savedLevels != null) {
                    for (int i = 0; i < savedLevels.length(); i++) {
                        st.levels.add(savedLevels.optString(i, ""));
                    }
                }
                mapping = saved.optString("mapping", "");
            } else if (seed != null) {
                for (int i = 0; i < seed.length(); i++) {
                    st.levels.add(seed.optString(i, ""));
                }
            }
            st.inheritedMapping = open.isNull("inheritedMapping")
                ? null : open.optString("inheritedMapping", null);
        } catch (Throwable t) {
            Core.nativeDiag("reasoning editor: open failed: "
                + t.getClass().getSimpleName());
        }
        if (addMode && st.levels.size() < st.levelsMax) {
            st.levels.add("");
        }

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, UiTheme.dp(act, UiTheme.GAP), pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Custom reasoning");
        root.addView(title);

        TextView who = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        String provider = providerName == null ? "" : providerName;
        String model = modelName == null || modelName.isEmpty()
            ? st.modelId : modelName;
        who.setText(provider.isEmpty() ? model
            : provider + " \u00B7 " + model);
        who.setPadding(0, UiTheme.dp(act, 2), 0, 0);
        root.addView(who);

        if (!help.isEmpty()) {
            TextView helpView = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            helpView.setText(help);
            helpView.setPadding(0, UiTheme.dp(act, UiTheme.GAP), 0, 0);
            root.addView(helpView);
        }

        TextView levelsLabel = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        levelsLabel.setText("Reasoning levels");
        levelsLabel.setPadding(0, UiTheme.dp(act, UiTheme.GAP), 0, 0);
        root.addView(levelsLabel);

        st.levelsBox = new LinearLayout(act);
        st.levelsBox.setOrientation(LinearLayout.VERTICAL);
        root.addView(st.levelsBox);
        rebuildLevels(st);

        st.addButton = UiTheme.secondaryButton(act, "Add level");
        st.addButton.setOnClickListener(v -> {
            collectLevels(st);
            if (st.levels.size() >= st.levelsMax) return;
            st.levels.add("");
            rebuildLevels(st);
            if (!st.levelFields.isEmpty()) {
                EditText last =
                    st.levelFields.get(st.levelFields.size() - 1);
                last.requestFocus();
            }
        });
        LinearLayout.LayoutParams addLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        addLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        st.addButton.setLayoutParams(addLp);
        root.addView(st.addButton);
        refreshAddButton(st);

        if (!st.local) {
            Button detect = UiTheme.secondaryButton(act,
                "Auto-detect levels");
            detect.setOnClickListener(v -> autoDetect(st));
            LinearLayout.LayoutParams detLp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            detLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
            detect.setLayoutParams(detLp);
            root.addView(detect);
        }

        if (st.local) {
            TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            note.setText("This model uses its native on/off"
                + " control. Request mapping is unavailable for"
                + " local models.");
            note.setPadding(0, UiTheme.dp(act, UiTheme.GAP), 0, 0);
            root.addView(note);
        } else {
            buildMappingSection(st, root, mapping);
        }

        LinearLayout buttons = new LinearLayout(act);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        buttons.setGravity(Gravity.END);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        buttons.setLayoutParams(blp);
        if (st.hasSaved) {
            Button defaults = UiTheme.secondaryButton(act,
                "Use defaults");
            defaults.setOnClickListener(v -> useDefaults(st));
            buttons.addView(defaults);
        }
        Button cancel = UiTheme.secondaryButton(act, "Cancel");
        cancel.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
        });
        LinearLayout.LayoutParams gapLp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        gapLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        cancel.setLayoutParams(gapLp);
        buttons.addView(cancel);
        Button save = UiTheme.primaryButton(act, "Save");
        save.setOnClickListener(v -> save(st));
        save.setLayoutParams(gapLp);
        buttons.addView(save);
        root.addView(buttons);

        st.dialog = SheetUi.bottomSheet(act, root);
        refreshPreview(st);
    }

    /** The advanced mapping section: a header row that
     *  collapses the mapping field and the per-level
     *  preview, the field itself (capped at the mapping
     *  setting's length, the inherited expression as its
     *  hint), and the preview box. */
    private static void buildMappingSection(final State st,
                                            LinearLayout root,
                                            String mapping) {
        Activity act = st.act;
        final LinearLayout section = new LinearLayout(act);
        section.setOrientation(LinearLayout.VERTICAL);
        section.setVisibility(View.GONE);

        TextView header = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_ACCENT, true);
        header.setText("Advanced request mapping");
        header.setPadding(0, UiTheme.dp(act, UiTheme.GAP), 0, 0);
        header.setOnClickListener(v -> {
            section.setVisibility(section.getVisibility()
                == View.VISIBLE ? View.GONE : View.VISIBLE);
            if (section.getVisibility() == View.VISIBLE) {
                refreshPreview(st);
            }
        });
        root.addView(header);
        root.addView(section);

        st.mappingField = new EditText(act);
        st.mappingField.setText(mapping);
        st.mappingField.setHint(st.inheritedMapping != null
            ? st.inheritedMapping
            : "No inherited mapping for this model");
        st.mappingField.setTextColor(UiTheme.COLOR_TEXT);
        st.mappingField.setHintTextColor(UiTheme.COLOR_MUTED);
        st.mappingField.setTextSize(UiTheme.TEXT_SMALL);
        st.mappingField.setSingleLine(false);
        st.mappingField.setFilters(new InputFilter[]{
            new InputFilter.LengthFilter(st.mappingMaxChars)});
        st.mappingField.setBackground(UiTheme.roundedEdge(act,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_CARD, false));
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.GAP);
        st.mappingField.setPadding(hp, vp, hp, vp);
        LinearLayout.LayoutParams mlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        mlp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        st.mappingField.setLayoutParams(mlp);
        st.mappingField.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                schedulePreview(st);
            }
        });
        section.addView(st.mappingField);

        TextView previewLabel = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        previewLabel.setText("Request fields per level");
        previewLabel.setPadding(0, UiTheme.dp(act, UiTheme.GAP), 0, 0);
        section.addView(previewLabel);
        st.previewBox = new LinearLayout(act);
        st.previewBox.setOrientation(LinearLayout.VERTICAL);
        section.addView(st.previewBox);
    }

    /** Rebuilds the level rows from the working list: one
     *  name field per level (capped at the name setting's
     *  length) with move up, move down, and remove
     *  controls. The list is ordered lowest to highest, as
     *  the help text says. */
    private static void rebuildLevels(final State st) {
        collectFields(st);
        st.levelsBox.removeAllViews();
        st.levelFields.clear();
        Activity act = st.act;
        for (int i = 0; i < st.levels.size(); i++) {
            final int index = i;
            LinearLayout row = new LinearLayout(act);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            LinearLayout.LayoutParams rlp =
                new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
            rlp.topMargin = UiTheme.dp(act, 4);
            row.setLayoutParams(rlp);

            EditText field = new EditText(act);
            field.setText(st.levels.get(i));
            field.setSingleLine(true);
            field.setTextColor(UiTheme.COLOR_TEXT);
            field.setHintTextColor(UiTheme.COLOR_MUTED);
            field.setHint("Level name");
            field.setTextSize(UiTheme.TEXT_BODY);
            field.setFilters(new InputFilter[]{
                new InputFilter.LengthFilter(st.nameMaxChars)});
            field.setBackground(UiTheme.roundedEdge(act,
                UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
                UiTheme.RADIUS_CARD, false));
            int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
            int vp = UiTheme.dp(act, UiTheme.GAP);
            field.setPadding(hp, vp, hp, vp);
            LinearLayout.LayoutParams flp =
                new LinearLayout.LayoutParams(0,
                    LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            field.setLayoutParams(flp);
            field.addTextChangedListener(new TextWatcher() {
                @Override public void beforeTextChanged(
                        CharSequence s, int a, int b, int c) {}
                @Override public void onTextChanged(
                        CharSequence s, int a, int b, int c) {}
                @Override public void afterTextChanged(Editable s) {
                    schedulePreview(st);
                }
            });
            row.addView(field);
            st.levelFields.add(field);

            Button up = UiTheme.secondaryButton(act, "Up");
            up.setEnabled(index > 0);
            up.setOnClickListener(v -> {
                collectLevels(st);
                String moved = st.levels.remove(index);
                st.levels.add(index - 1, moved);
                rebuildLevels(st);
            });
            row.addView(up);
            Button down = UiTheme.secondaryButton(act, "Down");
            down.setEnabled(index < st.levels.size() - 1);
            down.setOnClickListener(v -> {
                collectLevels(st);
                String moved = st.levels.remove(index);
                st.levels.add(index + 1, moved);
                rebuildLevels(st);
            });
            row.addView(down);
            Button remove = UiTheme.secondaryButton(act, "Remove");
            remove.setOnClickListener(v -> {
                collectLevels(st);
                st.levels.remove(index);
                rebuildLevels(st);
                refreshAddButton(st);
            });
            row.addView(remove);
            st.levelsBox.addView(row);
        }
        refreshAddButton(st);
    }

    /** Reads the level name fields into the working list,
     *  when the fields exist (they do not during the first
     *  build, before any row is on screen). */
    private static void collectFields(State st) {
        if (st.levelFields.size() != st.levels.size()) return;
        for (int i = 0; i < st.levelFields.size(); i++) {
            st.levels.set(i, st.levelFields.get(i)
                .getText().toString());
        }
    }

    private static void collectLevels(State st) {
        collectFields(st);
    }

    private static void refreshAddButton(State st) {
        if (st.addButton == null) return;
        boolean full = st.levels.size() >= st.levelsMax;
        st.addButton.setEnabled(!full);
        st.addButton.setAlpha(full ? 0.5f : 1f);
    }

    private static void schedulePreview(State st) {
        st.handler.removeCallbacks(st.previewRun);
        st.handler.postDelayed(st.previewRun, PREVIEW_DEBOUNCE_MS);
    }

    /** Re-evaluates the preview: for each working level,
     *  the request fields the effective mapping produces,
     *  or the evaluator's refusal line. No preview rows at
     *  all when no mapping is in play (a blank mapping and
     *  no inherited expression), matching the original's
     *  sheet. */
    private static void refreshPreview(State st) {
        if (st.previewBox == null) return;
        st.previewBox.removeAllViews();
        collectLevels(st);
        String mapping = st.mappingField == null ? ""
            : st.mappingField.getText().toString();
        if (mapping.trim().isEmpty()
                && st.inheritedMapping == null) {
            return;
        }
        Activity act = st.act;
        String levelsJson = levelsJson(st.levels);
        for (String level : st.levels) {
            TextView row = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            String line;
            try {
                String json = Core.nativeReasoningPreviewJson(
                    st.baseUrl, st.modelId, st.wireToken, st.liveJson,
                    st.local, levelsJson, mapping, level);
                JSONObject out = new JSONObject(
                    json == null ? "{}" : json);
                String error = out.optString("error", "");
                if (!error.isEmpty()) {
                    line = level + ": " + error;
                } else if (out.isNull("patch")) {
                    line = level + ": (no mapping)";
                } else {
                    line = level + ": "
                        + out.getJSONObject("patch").toString(2);
                }
            } catch (Throwable t) {
                line = level + ": (preview unavailable)";
            }
            row.setText(line);
            st.previewBox.addView(row);
        }
    }

    private static String levelsJson(List<String> levels) {
        JSONArray arr = new JSONArray();
        for (String level : levels) arr.put(level);
        return arr.toString();
    }

    private static String mappingText(State st) {
        return st.mappingField == null ? ""
            : st.mappingField.getText().toString();
    }

    /** Save: the core validates and normalizes first; a
     *  refusal lands in the plain popup with its exact
     *  text. Only the normalized config is stored. */
    private static void save(State st) {
        collectLevels(st);
        String error = "";
        JSONArray normalizedLevels = null;
        String normalizedMapping = "";
        try {
            String json = Core.nativeReasoningValidateJson(
                st.baseUrl, st.modelId, st.wireToken, st.liveJson,
                st.local, levelsJson(st.levels), mappingText(st));
            JSONObject out = new JSONObject(json == null ? "{}" : json);
            error = out.optString("error", "");
            if (error.isEmpty() && out.optBoolean("ok", false)) {
                normalizedLevels = out.optJSONArray("levels");
                normalizedMapping = out.optString("mapping", "");
            } else if (error.isEmpty()) {
                error = "The custom reasoning could not be validated.";
            }
        } catch (Throwable t) {
            error = "The custom reasoning could not be validated.";
        }
        if (!error.isEmpty()) {
            showRefusal(st.act, error);
            return;
        }
        boolean stored = false;
        try {
            stored = Core.nativeReasoningConfigPut(st.key,
                normalizedLevels == null ? "[]"
                    : normalizedLevels.toString(),
                normalizedMapping);
        } catch (Throwable ignored) {}
        if (!stored) {
            showRefusal(st.act,
                "The custom reasoning could not be saved.");
            return;
        }
        Core.nativeDiag("reasoning editor: saved a custom config for "
            + st.modelId);
        if (st.changed != null) st.changed.onChanged();
        if (st.dialog != null) st.dialog.dismiss();
    }

    /** Use defaults: delete the stored config; the native
     *  ladder returns on the next resolve. */
    private static void useDefaults(State st) {
        boolean deleted = false;
        try {
            deleted = Core.nativeReasoningConfigDelete(st.key);
        } catch (Throwable ignored) {}
        if (!deleted) {
            showRefusal(st.act,
                "The custom reasoning could not be removed.");
            return;
        }
        Core.nativeDiag("reasoning editor: deleted the custom config"
            + " for " + st.modelId);
        if (st.changed != null) st.changed.onChanged();
        if (st.dialog != null) st.dialog.dismiss();
    }

    /** Auto-detect: re-read the door's model list, take
     *  this model's fresh reported facts, and adopt the
     *  vocabulary the core seeds from them as the working
     *  levels. */
    private static void autoDetect(final State st) {
        ProviderStore.Record rec =
            ProviderStore.get(st.act, st.providerId);
        if (rec == null) {
            showRefusal(st.act,
                "The provider for this model is not available.");
            return;
        }
        ModelCatalog.fetchRemoteModels(st.act, rec,
            new ModelCatalog.RemoteModelsCallback() {
                @Override public void onModels(
                        final List<ModelEntry> entries) {
                    st.act.runOnUiThread(() -> {
                        ModelEntry match = null;
                        for (ModelEntry e : entries) {
                            if (st.modelId.equals(e.remoteModelId)) {
                                match = e;
                                break;
                            }
                        }
                        if (match == null) {
                            showRefusal(st.act,
                                "This model was not in the"
                                    + " provider's fresh list.");
                            return;
                        }
                        st.liveJson = ThinkingSupport.liveJson(match);
                        try {
                            String json =
                                Core.nativeReasoningEditorJson(
                                    st.providerId, st.baseUrl,
                                    st.modelId, st.wireToken,
                                    st.liveJson, st.local);
                            JSONObject open = new JSONObject(
                                json == null ? "{}" : json);
                            JSONArray seed =
                                open.optJSONArray("seedLevels");
                            if (seed != null) {
                                st.levels.clear();
                                for (int i = 0; i < seed.length(); i++) {
                                    st.levels.add(
                                        seed.optString(i, ""));
                                }
                                rebuildLevels(st);
                            }
                            st.inheritedMapping = open.isNull(
                                "inheritedMapping") ? null
                                : open.optString(
                                    "inheritedMapping", null);
                            if (st.mappingField != null) {
                                st.mappingField.setHint(
                                    st.inheritedMapping != null
                                        ? st.inheritedMapping
                                        : "No inherited mapping for"
                                            + " this model");
                            }
                            schedulePreview(st);
                            Toast.makeText(st.act,
                                "Levels updated from the provider.",
                                Toast.LENGTH_SHORT).show();
                        } catch (Throwable t) {
                            showRefusal(st.act,
                                "The fresh levels could not be read.");
                        }
                    });
                }
                @Override public void onError(final String reason) {
                    st.act.runOnUiThread(() ->
                        showRefusal(st.act, reason == null
                            ? "The provider could not be read."
                            : reason));
                }
            });
    }

    /** A refusal in the plain popup shape: a box with the
     *  exact text and one Close button, never an inline
     *  line. */
    private static void showRefusal(Activity act, String message) {
        new AlertDialog.Builder(act)
            .setTitle("Custom reasoning")
            .setMessage(message)
            .setPositiveButton("Close", null)
            .show();
    }
}

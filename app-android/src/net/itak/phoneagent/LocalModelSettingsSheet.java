package net.itak.phoneagent;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.content.Context;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Locale;

/**
 * One local model's settings sheet (U5, 0.36.101): the
 * per-model limits surface the original shows as
 * LocalModelSettingsSheet.
 *
 * Everyday options are one tap each: the memory presets
 * (Short, Medium, Long, each splitting its size 3 to 1
 * between chat history and reply), the speed boost switch,
 * the thinking choice, and, behind the core's experimental
 * flag, the processor choice. The exact token and thread
 * numbers wait under Fine-tune. Reset defaults, Cancel,
 * and Save sit at the foot; a save the core refuses shows
 * the core's reason in a plain popup and opens Fine-tune,
 * exactly as the original does.
 *
 * All logic lives in the Rust core: the effective record,
 * the presets, the memory estimate and its fit verdict,
 * the warnings, and the validation all arrive in the one
 * nativeLocalLimitsJson object, and a save goes back
 * through nativeSaveLocalLimits, which validates and
 * persists it. This sheet only holds the working values
 * while it is open. Changes apply to the next reply: the
 * local provider reads the saved record when it next
 * loads its model.
 */
public final class LocalModelSettingsSheet {
    private LocalModelSettingsSheet() {}

    private static final String[] PRESET_LABELS = {"Short", "Medium", "Long"};
    private static final String[] THINKING_NAMES = {"AUTO", "THINKING", "DIRECT"};
    private static final String[] THINKING_LABELS = {"Auto", "Always", "Never"};
    private static final String[] THINKING_HELP = {
        "Follows the thinking switch in the chat.",
        "The model reasons before every answer. Slower, often better for hard questions.",
        "The model answers right away. Some models ignore this."};
    private static final String[] BACKEND_NAMES = {"AUTO", "CPU", "GPU"};
    private static final String[] BACKEND_LABELS = {"Auto", "CPU", "GPU"};
    private static final String[] BACKEND_HELP = {
        "Uses the GPU when it works on this phone, otherwise the CPU.",
        "Always uses the CPU. Slower, but works on every phone.",
        "Always uses the GPU. Usually faster, but some phones fail to start a reply."};
    private static final String[] SPECULATIVE_NAMES = {"NGRAM_SIMPLE", "NGRAM_MOD"};
    private static final String[] SPECULATIVE_LABELS = {"Simple", "Pattern memory"};
    private static final String[] SPECULATIVE_HELP = {
        "Looks for the latest words earlier in the chat and guesses what came next.",
        "Remembers repeated patterns across the chat. Uses about 16 MB more RAM."};

    private static final class State {
        Activity act;
        ModelEntry entry;
        JSONObject data;
        int[] presets = new int[0];
        EditText contextField;
        EditText inputField;
        EditText outputField;
        EditText threadsField;
        EditText promptThreadsField;
        CheckBox boostSwitch;
        RadioGroup thinkingGroup;
        RadioGroup backendGroup;
        RadioGroup speculativeGroup;
        LinearLayout speculativeBox;
        LinearLayout fineTuneBox;
        TextView customNote;
        TextView thinkingHelp;
        TextView backendHelp;
        TextView speculativeHelp;
        boolean fineTuneOpen = false;
    }

    /** Opens the sheet for one downloaded local model. */
    public static void show(Activity act, ModelEntry entry) {
        if (act == null || entry == null) return;
        JSONObject data = readData(act, entry);
        if (data == null || data.has("error")) {
            String reason = data == null
                ? "The model settings could not be read."
                : data.optString("error", "The model settings could not be read.");
            Core.nativeDiag("local limits sheet refused for "
                + entry.id + ": " + reason);
            new AlertDialog.Builder(act)
                .setTitle("Model settings")
                .setMessage(reason)
                .setPositiveButton("OK", null)
                .show();
            return;
        }
        final State st = new State();
        st.act = act;
        st.entry = entry;
        st.data = data;
        build(act, st, data);
    }

    private static JSONObject readData(Activity act, ModelEntry entry) {
        try {
            int cores = Runtime.getRuntime().availableProcessors();
            long totalRam = 0;
            ActivityManager am = (ActivityManager)
                act.getSystemService(Context.ACTIVITY_SERVICE);
            if (am != null) {
                ActivityManager.MemoryInfo info = new ActivityManager.MemoryInfo();
                am.getMemoryInfo(info);
                totalRam = info.totalMem;
            }
            String json = Core.nativeLocalLimitsJson(entry.id, cores, totalRam);
            if (json == null || json.trim().isEmpty()) return null;
            return new JSONObject(json.trim());
        } catch (Throwable t) {
            Core.nativeDiag("local limits sheet read failed: " + t);
            return null;
        }
    }

    private static void build(Activity act, final State st, JSONObject data) {
        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, 16);
        root.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TierCard.modelName(st.entry));
        root.addView(title);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText("Changes apply to the next reply.");
        root.addView(sub);

        // Memory: how much of the chat the model can keep in mind.
        root.addView(sectionLabel(act, "Chat memory"));
        TextView memHelp = body(act,
            "How much of the conversation the model can keep in mind. "
                + "More memory handles longer chats but uses more RAM.");
        root.addView(memHelp);
        JSONArray presetJson = data.optJSONArray("presets");
        if (presetJson != null) {
            st.presets = new int[presetJson.length()];
            for (int i = 0; i < presetJson.length(); i++) {
                st.presets[i] = presetJson.optInt(i, 0);
            }
        }
        LinearLayout presetRow = new LinearLayout(act);
        presetRow.setOrientation(LinearLayout.HORIZONTAL);
        for (int i = 0; i < st.presets.length; i++) {
            final int size = st.presets[i];
            Button b = new Button(act);
            String label = PRESET_LABELS[Math.min(i, PRESET_LABELS.length - 1)];
            b.setText(label + " (" + size + ")");
            b.setOnClickListener(v -> applyPreset(st, size));
            presetRow.addView(b);
        }
        root.addView(presetRow);
        st.customNote = body(act, "Using your own numbers from Fine-tune.");
        st.customNote.setVisibility(data.isNull("activePreset")
            ? View.VISIBLE : View.GONE);
        root.addView(st.customNote);
        long estimated = data.optLong("estimatedMemoryBytes", 0);
        TextView ram = body(act, "About " + formatBytes(estimated) + " RAM"
            + (data.optBoolean("fits", true)
                ? "" : "\nMay be too much for this phone"));
        root.addView(ram);
        JSONArray warnings = data.optJSONArray("warnings");
        if (warnings != null) {
            for (int i = 0; i < warnings.length(); i++) {
                root.addView(body(act, warnings.optString(i, "")));
            }
        }

        // Speed boost: draftless n-gram speculative decoding.
        root.addView(sectionLabel(act, "Speed"));
        st.boostSwitch = new CheckBox(act);
        st.boostSwitch.setText("Speed boost");
        st.boostSwitch.setChecked(
            !"OFF".equals(data.optString("speculative", "OFF")));
        st.boostSwitch.setOnCheckedChangeListener((v, on) -> {
            st.speculativeBox.setVisibility(on ? View.VISIBLE : View.GONE);
        });
        root.addView(st.boostSwitch);
        root.addView(body(act,
            "Experimental. Replies come faster when they repeat earlier "
                + "text, like code edits. The answer stays the same. "
                + "Not used for chats with images."));

        // Processor choice, behind the experimental flag.
        if (data.optBoolean("experimental", false)) {
            root.addView(sectionLabel(act, "Runs on"));
            st.backendGroup = radioGroup(act, BACKEND_LABELS,
                indexOf(BACKEND_NAMES, data.optString("backend", "AUTO")));
            st.backendHelp = body(act, "");
            st.backendGroup.setOnCheckedChangeListener((g, id) ->
                st.backendHelp.setText(
                    BACKEND_HELP[checkedIndex(g, BACKEND_LABELS.length)]));
            st.backendHelp.setText(BACKEND_HELP[
                indexOf(BACKEND_NAMES, data.optString("backend", "AUTO"))]);
            root.addView(st.backendGroup);
            root.addView(st.backendHelp);
        }

        // Thinking: whether the model reasons before answering.
        root.addView(sectionLabel(act, "Thinking"));
        st.thinkingGroup = radioGroup(act, THINKING_LABELS,
            indexOf(THINKING_NAMES, data.optString("thinkingMode", "AUTO")));
        st.thinkingHelp = body(act, "");
        st.thinkingGroup.setOnCheckedChangeListener((g, id) ->
            st.thinkingHelp.setText(
                THINKING_HELP[checkedIndex(g, THINKING_LABELS.length)]));
        st.thinkingHelp.setText(THINKING_HELP[
            indexOf(THINKING_NAMES, data.optString("thinkingMode", "AUTO"))]);
        root.addView(st.thinkingGroup);
        root.addView(st.thinkingHelp);

        // Fine-tune: the exact numbers behind the choices above.
        Button fineTuneButton = new Button(act);
        fineTuneButton.setText("Fine-tune: exact memory and CPU numbers");
        root.addView(fineTuneButton);
        st.fineTuneBox = new LinearLayout(act);
        st.fineTuneBox.setOrientation(LinearLayout.VERTICAL);
        st.fineTuneBox.setVisibility(View.GONE);
        st.contextField = numberField(act, st.fineTuneBox,
            "Total memory (tokens)",
            "Room for instructions, chat history and the reply together.",
            data.optInt("context", 0));
        st.inputField = numberField(act, st.fineTuneBox,
            "Chat history (tokens)",
            "Part of memory for instructions and earlier messages.",
            data.optInt("input", 0));
        st.outputField = numberField(act, st.fineTuneBox,
            "Reply length (tokens)",
            "Longest reply the model can write.",
            data.optInt("output", 0));
        st.threadsField = numberField(act, st.fineTuneBox,
            "Writing speed (cores)",
            "CPU cores used while writing. More is not always faster and makes the phone warmer.",
            data.optInt("threads", 0));
        st.promptThreadsField = numberField(act, st.fineTuneBox,
            "Reading speed (cores)",
            "CPU cores used while reading your message.",
            data.optInt("promptThreadsEffective", 0));
        st.speculativeBox = new LinearLayout(act);
        st.speculativeBox.setOrientation(LinearLayout.VERTICAL);
        st.speculativeBox.addView(body(act, "Speed boost method"));
        st.speculativeGroup = radioGroup(act, SPECULATIVE_LABELS,
            Math.max(0, indexOf(SPECULATIVE_NAMES,
                data.optString("speculative", "NGRAM_SIMPLE"))));
        st.speculativeHelp = body(act, "");
        st.speculativeGroup.setOnCheckedChangeListener((g, id) ->
            st.speculativeHelp.setText(
                SPECULATIVE_HELP[checkedIndex(g, SPECULATIVE_LABELS.length)]));
        st.speculativeHelp.setText(SPECULATIVE_HELP[Math.max(0,
            indexOf(SPECULATIVE_NAMES,
                data.optString("speculative", "NGRAM_SIMPLE")))]);
        st.speculativeBox.addView(st.speculativeGroup);
        st.speculativeBox.addView(st.speculativeHelp);
        st.speculativeBox.setVisibility(
            st.boostSwitch.isChecked() ? View.VISIBLE : View.GONE);
        st.fineTuneBox.addView(st.speculativeBox);
        root.addView(st.fineTuneBox);
        fineTuneButton.setOnClickListener(v -> {
            st.fineTuneOpen = !st.fineTuneOpen;
            st.fineTuneBox.setVisibility(
                st.fineTuneOpen ? View.VISIBLE : View.GONE);
        });

        ScrollView scroll = new ScrollView(act);
        scroll.addView(root);

        final AlertDialog dialog = new AlertDialog.Builder(act)
            .setView(scroll)
            .setNegativeButton("Cancel", null)
            .setNeutralButton("Reset defaults", null)
            .setPositiveButton("Save", null)
            .create();
        dialog.setOnShowListener(d -> {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE)
                .setOnClickListener(v -> save(st, dialog));
            dialog.getButton(AlertDialog.BUTTON_NEUTRAL)
                .setOnClickListener(v -> resetDefaults(st));
        });
        dialog.show();
        try { Core.nativePulse("local_limits_sheet_open"); } catch (Throwable ignored) {}
    }

    private static void applyPreset(State st, int size) {
        st.contextField.setText(String.valueOf(size));
        st.inputField.setText(String.valueOf(Math.max(1, size * 3 / 4)));
        st.outputField.setText(String.valueOf(Math.max(1, size / 4)));
        st.customNote.setVisibility(View.GONE);
    }

    private static void resetDefaults(State st) {
        JSONObject defaults = st.data.optJSONObject("defaults");
        if (defaults == null) return;
        st.contextField.setText(String.valueOf(defaults.optInt("context", 0)));
        st.inputField.setText(String.valueOf(defaults.optInt("input", 0)));
        st.outputField.setText(String.valueOf(defaults.optInt("output", 0)));
        st.threadsField.setText(String.valueOf(defaults.optInt("threads", 0)));
        st.promptThreadsField.setText(
            String.valueOf(defaults.optInt("threads", 0)));
        st.boostSwitch.setChecked(false);
        checkByIndex(st.thinkingGroup, 0);
        if (st.backendGroup != null) checkByIndex(st.backendGroup, 0);
        st.customNote.setVisibility(View.GONE);
    }

    private static void save(final State st, final AlertDialog dialog) {
        try {
            JSONObject out = new JSONObject();
            out.put("context", fieldInt(st.contextField));
            out.put("input", fieldInt(st.inputField));
            out.put("output", fieldInt(st.outputField));
            out.put("threads", fieldInt(st.threadsField));
            out.put("promptThreads", fieldInt(st.promptThreadsField));
            out.put("backend", st.backendGroup == null
                ? st.data.optString("backend", "AUTO")
                : BACKEND_NAMES[checkedIndex(st.backendGroup,
                    BACKEND_LABELS.length)]);
            out.put("thinkingMode", THINKING_NAMES[checkedIndex(
                st.thinkingGroup, THINKING_LABELS.length)]);
            out.put("speculative", !st.boostSwitch.isChecked()
                ? "OFF"
                : SPECULATIVE_NAMES[checkedIndex(st.speculativeGroup,
                    SPECULATIVE_LABELS.length)]);
            boolean ok = Core.nativeSaveLocalLimits(st.entry.id, out.toString());
            if (ok) {
                try { Core.nativePulse("local_limits_saved"); } catch (Throwable ignored) {}
                dialog.dismiss();
                return;
            }
            String reason = Core.nativeLocalLimitsError();
            if (reason == null || reason.isEmpty()) {
                reason = "The settings could not be saved.";
            }
            st.fineTuneOpen = true;
            st.fineTuneBox.setVisibility(View.VISIBLE);
            new AlertDialog.Builder(st.act)
                .setTitle("Could not save")
                .setMessage(reason)
                .setPositiveButton("OK", null)
                .show();
        } catch (Throwable t) {
            Core.nativeDiag("local limits sheet save failed: " + t);
            new AlertDialog.Builder(st.act)
                .setTitle("Could not save")
                .setMessage("The settings could not be saved.")
                .setPositiveButton("OK", null)
                .show();
        }
    }

    private static TextView sectionLabel(Activity act, String text) {
        TextView v = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        v.setText(text);
        v.setPadding(0, UiTheme.dp(act, 14), 0, UiTheme.dp(act, 4));
        return v;
    }

    private static TextView body(Activity act, String text) {
        TextView v = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        v.setText(text);
        return v;
    }

    private static EditText numberField(Activity act, LinearLayout box,
                                        String label, String help, int value) {
        TextView labelView = body(act, label);
        box.addView(labelView);
        EditText field = new EditText(act);
        field.setInputType(InputType.TYPE_CLASS_NUMBER);
        field.setSingleLine(true);
        field.setText(String.valueOf(value));
        box.addView(field);
        box.addView(body(act, help));
        return field;
    }

    private static RadioGroup radioGroup(Activity act, String[] labels,
                                         int checked) {
        RadioGroup group = new RadioGroup(act);
        group.setOrientation(RadioGroup.HORIZONTAL);
        for (int i = 0; i < labels.length; i++) {
            RadioButton b = new RadioButton(act);
            b.setId(View.generateViewId());
            b.setText(labels[i]);
            b.setTag(i);
            group.addView(b);
            if (i == checked) group.check(b.getId());
        }
        return group;
    }

    private static int checkedIndex(RadioGroup group, int fallbackCount) {
        if (group == null) return 0;
        View checked = group.findViewById(group.getCheckedRadioButtonId());
        if (checked != null && checked.getTag() instanceof Integer) {
            return (Integer) checked.getTag();
        }
        return 0;
    }

    private static void checkByIndex(RadioGroup group, int index) {
        if (group == null) return;
        for (int i = 0; i < group.getChildCount(); i++) {
            View child = group.getChildAt(i);
            if (child instanceof RadioButton
                    && child.getTag() instanceof Integer
                    && (Integer) child.getTag() == index) {
                group.check(child.getId());
                return;
            }
        }
    }

    private static int indexOf(String[] names, String name) {
        for (int i = 0; i < names.length; i++) {
            if (names[i].equals(name)) return i;
        }
        return 0;
    }

    private static int fieldInt(EditText field) {
        try {
            return Integer.parseInt(field.getText().toString().trim());
        } catch (Throwable t) {
            return 0;
        }
    }

    private static String formatBytes(long bytes) {
        if (bytes < 1_000_000_000L) {
            return Math.round(bytes / 1_000_000.0) + " MB";
        }
        return String.format(Locale.US, "%.2f", bytes / 1_000_000_000.0) + " GB";
    }
}

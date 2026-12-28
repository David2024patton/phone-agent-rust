package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.List;

/**
 * Steps 2 and 3 of the Add provider sheet, plus the edit form for
 * a saved provider. Step 2 is the connection form: name, base URL,
 * API key when the preset asks for one, and an optional model,
 * with a live base URL check through the core, a Test connection
 * button running ProviderProbe on a background thread, and a Save
 * provider button. Step 3 is the short confirmation shown after a
 * save. The API key lives only in its password field: it is never
 * written to a label, a log line, or a diagnostic. Saving writes
 * the record through ProviderStore and the key through KeyVault;
 * the first provider saved also becomes the active one.
 */
public final class ProviderForm {
    private ProviderForm() {}

    private static final int TRANSPARENT = 0x00000000;
    private static final int FORM_H = 520;
    private static final int STEP_GAP = 8;

    /** What step 2 is prefilled with: a preset or a catalog extra. */
    public static final class Spec {
        public final String presetId;
        public final String name;
        public final String baseUrl;
        public final String altBaseUrl;
        public final int keyPolicy;
        /** The wire pin name this door speaks (NG10 R3);
         *  "" reads as the chat wire. */
        public final String wire;
        public final String defaultModel;

        public Spec(String presetId, String name, String baseUrl,
                    String altBaseUrl, int keyPolicy,
                    String defaultModel) {
            this(presetId, name, baseUrl, altBaseUrl, keyPolicy,
                "", defaultModel);
        }

        public Spec(String presetId, String name, String baseUrl,
                    String altBaseUrl, int keyPolicy, String wire,
                    String defaultModel) {
            this.presetId = presetId;
            this.name = name;
            this.baseUrl = baseUrl;
            this.altBaseUrl = altBaseUrl;
            this.keyPolicy = keyPolicy;
            this.wire = wire == null ? "" : wire;
            this.defaultModel = defaultModel;
        }
    }

    /** A Spec from a core preset, fields copied one to one. */
    public static Spec fromPreset(ProviderPresets.Preset p) {
        return new Spec(p.id, p.name, p.baseUrl, p.altBaseUrl,
            p.keyPolicy, p.wire, p.defaultModel);
    }

    /** The four request formats the form offers, pin names
     *  and plain labels side by side (NG10 R3). The order is
     *  the chooser's order. */
    static final String[] WIRE_PINS = {
        "CHAT_COMPLETIONS", "ANTHROPIC", "OPENAI_RESPONSES",
        "GEMINI",
    };
    static final String[] WIRE_LABELS = {
        "Chat completions (OpenAI style)", "Anthropic messages",
        "OpenAI responses", "Gemini",
    };

    /** The chooser index of a wire pin name; the chat wire
     *  for "" and for any word the form does not know. */
    static int wireIndex(String pin) {
        for (int i = 0; i < WIRE_PINS.length; i++) {
            if (WIRE_PINS[i].equals(pin)) return i;
        }
        return 0;
    }

    /** The plain label of a wire pin name. */
    static String wireLabel(String pin) {
        return WIRE_LABELS[wireIndex(pin)];
    }

    private static final class State {
        Activity act;
        Dialog dialog;
        Runnable onDone;
        Spec spec;
        ProviderStore.Record editing;
        LinearLayout container;
        EditText nameInput;
        EditText urlInput;
        EditText keyInput;
        EditText modelInput;
        TextView wireRow;
        String wirePin = "CHAT_COMPLETIONS";
        TextView swapLine;
        TextView warningLine;
        TextView errorLine;
        TextView resultLine;
        LinearLayout modelListBox;
        Button testButton;
        Button saveButton;
        String savedMask = "";
        boolean keyEdited;
        LinearLayout poolBox;
        EditText poolLabelInput;
        EditText poolKeyInput;
        TextView poolErrorLine;
        boolean urlOk = true;
        boolean testing;
    }

    /** Step 2 for a new provider described by the spec. */
    public static void show(Activity act, Spec spec, Runnable onDone) {
        State st = new State();
        st.act = act;
        st.spec = spec;
        st.onDone = onDone;
        st.wirePin = WIRE_PINS[wireIndex(spec.wire)];
        buildSheet(st);
        checkUrl(st);
    }

    /** Step 2 prefilled from a saved record, with Delete. */
    public static void showEdit(Activity act, ProviderStore.Record rec,
                                Runnable onDone) {
        State st = new State();
        st.act = act;
        st.editing = rec;
        st.onDone = onDone;
        ProviderPresets.Preset p = ProviderPresets.byId(rec.presetId);
        if (p != null) {
            st.spec = fromPreset(p);
        } else {
            st.spec = new Spec(rec.presetId, rec.name, rec.baseUrl, "",
                rec.hasKey ? ProviderPresets.KEY_REQUIRED
                    : ProviderPresets.KEY_OPTIONAL,
                rec.defaultModel);
        }
        st.wirePin = rec.wirePin();
        buildSheet(st);
        st.nameInput.setText(rec.name);
        st.urlInput.setText(rec.baseUrl);
        st.modelInput.setText(rec.defaultModel == null
            ? "" : rec.defaultModel);
        if (st.keyInput != null && rec.hasKey) {
            String saved = KeyPoolStore.defaultValue(act, rec.id);
            st.savedMask = saved == null ? "" : KeyVault.mask(saved);
            st.keyInput.setText(st.savedMask);
            st.keyEdited = false;
        }
        checkUrl(st);
    }

    private static void buildSheet(final State st) {
        final Activity act = st.act;
        st.container = new LinearLayout(act);
        st.container.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        st.container.setPadding(pad, 0, pad, pad);

        LinearLayout form = new LinearLayout(act);
        form.setOrientation(LinearLayout.VERTICAL);
        form.addView(headerRow(st, st.editing == null
            ? "Add provider" : "Edit provider", "2 of 3"));

        if (st.spec != null && st.spec.presetId != null
                && !st.spec.presetId.isEmpty()) {
            ProviderPresets.Preset p =
                ProviderPresets.byId(st.spec.presetId);
            if (p != null && p.rateLine != null
                    && !p.rateLine.isEmpty()) {
                TextView rate = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                rate.setText(p.rateLine);
                form.addView(rate, gapTop(act));
            }
        }

        form.addView(fieldLabel(act, "Name"));
        st.nameInput = field(act, "Provider name");
        st.nameInput.setText(st.spec.name);
        form.addView(st.nameInput);

        form.addView(fieldLabel(act, "Base URL"));
        st.urlInput = field(act, "https://example.com/v1");
        st.urlInput.setText(st.spec.baseUrl);
        st.urlInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_VARIATION_URI);
        form.addView(st.urlInput);
        st.urlInput.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                checkUrl(st);
                refreshSwap(st);
            }
        });

        if (st.spec.altBaseUrl != null
                && !st.spec.altBaseUrl.isEmpty()) {
            st.swapLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_BADGE_TEXT, false);
            st.swapLine.setText("Use the tailnet address instead");
            st.swapLine.setOnClickListener(v -> {
                st.urlInput.setText(st.spec.altBaseUrl);
                st.urlInput.setSelection(
                    st.urlInput.getText().length());
            });
            form.addView(st.swapLine, gapTop(act));
            refreshSwap(st);
        }

        st.warningLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_WARNING, false);
        st.warningLine.setVisibility(View.GONE);
        form.addView(st.warningLine, gapTop(act));

        st.errorLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_PALE_RED, false);
        st.errorLine.setVisibility(View.GONE);
        form.addView(st.errorLine, gapTop(act));

        if (st.spec.keyPolicy != ProviderPresets.KEY_NONE) {
            form.addView(fieldLabel(act,
                st.spec.keyPolicy == ProviderPresets.KEY_OPTIONAL
                    ? "API key (optional)" : "API key"));
            st.keyInput = field(act, "API key");
            st.keyInput.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_VARIATION_PASSWORD);
            form.addView(st.keyInput);
            st.keyInput.addTextChangedListener(new TextWatcher() {
                @Override public void beforeTextChanged(CharSequence s,
                        int a, int b, int c) {}
                @Override public void onTextChanged(CharSequence s,
                        int a, int b, int c) {}
                @Override public void afterTextChanged(Editable s) {
                    String now = s == null ? "" : s.toString();
                    st.keyEdited = !now.equals(st.savedMask);
                }
            });
            if (st.editing != null && st.editing.hasKey) {
                TextView replace = UiTheme.text(act,
                    UiTheme.TEXT_SMALL, UiTheme.COLOR_BADGE_TEXT,
                    false);
                replace.setText("Replace key");
                replace.setOnClickListener(v -> {
                    st.keyInput.setText("");
                    st.keyEdited = true;
                    st.keyInput.requestFocus();
                });
                form.addView(replace, gapTop(act));
            }
        }

        if (st.editing != null
                && st.spec.keyPolicy != ProviderPresets.KEY_NONE) {
            form.addView(fieldLabel(act, "API keys"));
            TextView poolHelp = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            poolHelp.setText("Up to 20 keys. Requests rotate "
                + "through the enabled keys, and a refused or "
                + "spent key moves the request to the next key "
                + "before any reply text exists.");
            form.addView(poolHelp, gapTop(act));
            st.poolBox = new LinearLayout(act);
            st.poolBox.setOrientation(LinearLayout.VERTICAL);
            form.addView(st.poolBox);
            form.addView(fieldLabel(act, "Key name (optional)"));
            st.poolLabelInput = field(act, "Key name");
            form.addView(st.poolLabelInput);
            form.addView(fieldLabel(act, "Add another key"));
            st.poolKeyInput = field(act, "API key");
            st.poolKeyInput.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_VARIATION_PASSWORD);
            form.addView(st.poolKeyInput);
            Button addKey = UiTheme.secondaryButton(act, "Add key");
            addKey.setOnClickListener(v -> addPoolKey(st));
            form.addView(addKey, gapTop(act));
            st.poolErrorLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_PALE_RED, false);
            st.poolErrorLine.setVisibility(View.GONE);
            form.addView(st.poolErrorLine, gapTop(act));
            refreshPool(st);
        }

        form.addView(fieldLabel(act, "Model (optional)"));
        st.modelInput = field(act, "Model id");
        st.modelInput.setText(st.spec.defaultModel == null
            ? "" : st.spec.defaultModel);
        form.addView(st.modelInput);
        TextView modelHelp = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        modelHelp.setText("Leave blank to pick from the list "
            + "after testing.");
        form.addView(modelHelp, gapTop(act));

        form.addView(fieldLabel(act, "Request format"));
        st.wireRow = choiceRow(act, wireLabel(st.wirePin));
        st.wireRow.setOnClickListener(v -> pickWire(st));
        form.addView(st.wireRow);
        TextView wireHelp = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        wireHelp.setText("The API shape this door speaks. "
            + "Most doors use chat completions; pick the "
            + "provider's own format for Anthropic, OpenAI "
            + "responses, or Gemini doors.");
        form.addView(wireHelp, gapTop(act));

        st.testButton = UiTheme.secondaryButton(act, "Test connection");
        st.testButton.setOnClickListener(v -> runTest(st));
        form.addView(st.testButton, gapTop(act));

        st.resultLine = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        st.resultLine.setVisibility(View.GONE);
        form.addView(st.resultLine, gapTop(act));

        st.modelListBox = new LinearLayout(act);
        st.modelListBox.setOrientation(LinearLayout.VERTICAL);
        form.addView(st.modelListBox);

        st.saveButton = UiTheme.primaryButton(act, "Save provider");
        st.saveButton.setOnClickListener(v -> save(st));
        form.addView(st.saveButton, gapTop(act));

        if (st.editing != null) {
            Button delete = UiTheme.secondaryButton(act,
                "Delete provider");
            delete.setTextColor(UiTheme.COLOR_PALE_RED);
            delete.setOnClickListener(v -> confirmDelete(st));
            form.addView(delete, gapTop(act));
        }

        ScrollView scroll = new ScrollView(act);
        scroll.addView(form);
        st.container.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, FORM_H)));
        st.dialog = SheetUi.bottomSheet(act, st.container);
    }

    private static void refreshSwap(State st) {
        if (st.swapLine == null || st.urlInput == null) return;
        String now = st.urlInput.getText().toString().trim();
        st.swapLine.setVisibility(
            now.equals(st.spec.altBaseUrl) ? View.GONE : View.VISIBLE);
    }

    // Live base URL check through the core. A not ok verdict shows
    // its reason and blocks Test and Save until the field is
    // fixed; a plaintext warning shows above the form and the user
    // saves only after seeing it.
    private static void checkUrl(State st) {
        if (st.urlInput == null) return;
        String url = st.urlInput.getText().toString().trim();
        boolean ok = true;
        boolean warn = false;
        String reason = "";
        try {
            JSONObject o = new JSONObject(
                Core.nativeProviderUrlCheckJson(url));
            ok = o.optBoolean("ok", false);
            warn = o.optBoolean("plaintextWarning", false);
            reason = o.optString("reason", "");
        } catch (Exception e) {
            ok = false;
            reason = "The base URL could not be checked.";
            Core.nativeDiag("provider form: url check failed ("
                + e.getClass().getSimpleName() + ")");
        }
        st.urlOk = ok;
        st.warningLine.setText("This endpoint uses plain http, so "
            + "anything you send, including an API key, can be read "
            + "in transit. Save only if you trust this network.");
        st.warningLine.setVisibility(warn ? View.VISIBLE : View.GONE);
        if (ok) {
            st.errorLine.setVisibility(View.GONE);
        } else {
            st.errorLine.setText(reason.isEmpty()
                ? "That base URL cannot be used." : reason);
            st.errorLine.setVisibility(View.VISIBLE);
        }
        if (st.testButton != null) st.testButton.setEnabled(ok);
        if (st.saveButton != null) st.saveButton.setEnabled(ok);
    }

    // The key the probe should use: what was typed, else the saved
    // key when editing, else none.
    private static String probeKey(State st) {
        if (st.keyInput == null) return null;
        if (st.keyEdited) {
            String typed = st.keyInput.getText().toString();
            return typed.isEmpty() ? null : typed;
        }
        if (st.editing != null && st.editing.hasKey) {
            return KeyPoolStore.defaultValue(st.act, st.editing.id);
        }
        String typed = st.keyInput.getText().toString();
        return typed.isEmpty() ? null : typed;
    }

    private static void runTest(final State st) {
        if (st.testing || !st.urlOk) return;
        st.testing = true;
        st.testButton.setEnabled(false);
        st.testButton.setText("Testing...");
        final String url = st.urlInput.getText().toString().trim();
        final String key = probeKey(st);
        final String model = st.modelInput.getText().toString().trim();
        new Thread(() -> {
            final ProviderProbe.ProbeResult r;
            ProviderProbe.ProbeResult tmp;
            try {
                tmp = ProviderProbe.test(st.act, st.editing, url, key, model);
            } catch (Exception e) {
                tmp = null;
                Core.nativeDiag("provider form: probe failed ("
                    + e.getClass().getSimpleName() + ")");
            }
            r = tmp;
            st.act.runOnUiThread(() -> {
                st.testing = false;
                st.testButton.setEnabled(st.urlOk);
                st.testButton.setText("Test connection");
                if (r == null) {
                    showResult(st, "The test could not run. Check "
                        + "the address and try again.");
                    return;
                }
                showResult(st, r.message == null ? "" : r.message);
                fillModelList(st, r.models);
            });
        }).start();
    }

    private static void showResult(State st, String text) {
        st.resultLine.setText(text);
        st.resultLine.setVisibility(text.isEmpty()
            ? View.GONE : View.VISIBLE);
    }

    private static void fillModelList(final State st,
                                      List<String> models) {
        st.modelListBox.removeAllViews();
        if (models == null) return;
        for (final String m : models) {
            if (m == null || m.isEmpty()) continue;
            TextView row = UiTheme.text(st.act, UiTheme.TEXT_BODY,
                UiTheme.COLOR_BADGE_TEXT, false);
            row.setText(m);
            int v = UiTheme.dp(st.act, UiTheme.ROW_PAD_V);
            row.setPadding(0, v, 0, v);
            row.setOnClickListener(x -> st.modelInput.setText(m));
            st.modelListBox.addView(row);
        }
    }

    private static void save(final State st) {
        if (!st.urlOk) return;
        String name = st.nameInput.getText().toString().trim();
        if (name.isEmpty()) {
            st.errorLine.setText("Give the provider a name.");
            st.errorLine.setVisibility(View.VISIBLE);
            return;
        }
        String url = st.urlInput.getText().toString().trim();
        String model = st.modelInput.getText().toString().trim();
        String typedKey = null;
        boolean hadKey = st.editing != null && st.editing.hasKey;
        if (st.keyInput != null && st.keyEdited) {
            String typed = st.keyInput.getText().toString();
            typedKey = typed.isEmpty() ? null : typed;
        }
        boolean hasKey = st.spec.keyPolicy != ProviderPresets.KEY_NONE
            && (typedKey != null || (hadKey && !st.keyEdited));
        boolean first = st.editing == null
            && ProviderStore.list(st.act).isEmpty();
        ProviderStore.Record rec;
        if (st.editing != null) {
            rec = st.editing;
            rec.name = name;
            rec.baseUrl = url;
            rec.defaultModel = model;
            rec.hasKey = hasKey;
            rec.wire = st.wirePin;
        } else {
            rec = new ProviderStore.Record(st.spec.presetId, name, url);
            rec.defaultModel = model;
            rec.hasKey = hasKey;
            rec.wire = st.wirePin;
        }
        String id = rec.id;
        if (typedKey != null) {
            String verdict = KeyPoolStore.replaceDefaultValue(
                st.act, id, typedKey);
            if (!verdict.isEmpty()) {
                st.errorLine.setText(verdict);
                st.errorLine.setVisibility(View.VISIBLE);
                return;
            }
        } else if (st.keyEdited && hadKey) {
            KeyPoolStore.replaceDefaultValue(st.act, id, "");
            rec.hasKey = KeyPoolStore.defaultValue(st.act, id)
                != null;
        }
        ProviderStore.save(st.act, rec);
        if (first) {
            ProviderStore.setActive(st.act, id, model);
        }
        Core.nativeDiag("provider form: saved provider " + id);
        showStep3(st, rec);
    }

    // Step 3: the confirmation, swapped into the same sheet.
    private static void showStep3(final State st,
                                  ProviderStore.Record rec) {
        Activity act = st.act;
        st.container.removeAllViews();
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.addView(headerRow(st, "Provider saved", "3 of 3"));
        col.addView(confirmLine(act, "Name", rec.name));
        col.addView(confirmLine(act, "Host", hostOnly(rec.baseUrl)));
        col.addView(confirmLine(act, "Model",
            rec.defaultModel == null || rec.defaultModel.isEmpty()
                ? "Model picked later" : rec.defaultModel));
        col.addView(confirmLine(act, "Format",
            wireLabel(rec.wirePin())));
        col.addView(confirmLine(act, "Key",
            rec.hasKey ? "Key saved" : "No key"));
        Button done = UiTheme.primaryButton(act, "Done");
        done.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
            if (st.onDone != null) st.onDone.run();
        });
        col.addView(done, gapTop(act));
        st.container.addView(col);
    }

    private static TextView confirmLine(Activity act, String label,
                                        String value) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label + ": " + value);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        t.setLayoutParams(lp);
        return t;
    }

    private static void confirmDelete(final State st) {
        new AlertDialog.Builder(st.act)
            .setTitle("Delete provider")
            .setMessage("Delete " + st.editing.name + "? Its saved "
                + "key, custom headers, and proxy are removed too.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Delete", (d, w) -> {
                String id = st.editing.id;
                ProviderStore.delete(st.act, id);
                KeyPoolStore.removeAll(st.act, id);
                KeyVault.remove(st.act, id);
                ProviderHeaders.remove(st.act, id);
                ProviderProxy.remove(st.act, id);
                if (id.equals(ProviderStore.activeId(st.act))) {
                    ProviderStore.clearActive(st.act);
                }
                Core.nativeDiag("provider form: deleted provider "
                    + id);
                if (st.dialog != null) st.dialog.dismiss();
                if (st.onDone != null) st.onDone.run();
            })
            .show();
    }

    // The key pool section (KG8): one row per key with its
    // label, the masked display, its enabled switch, and a
    // remove action, plus the pool's rotate switch. Values
    // are never shown; the mask is the only display form.
    private static void refreshPool(final State st) {
        if (st.poolBox == null || st.editing == null) return;
        final Activity act = st.act;
        st.poolBox.removeAllViews();
        KeyPoolStore.Pool pool =
            KeyPoolStore.load(act, st.editing.id);
        for (final KeyPoolStore.Entry e : pool.entries) {
            LinearLayout row = new LinearLayout(act);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            TextView label = UiTheme.text(act, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            String value = KeyPoolStore.value(act, st.editing.id, e);
            label.setText((e.label.isEmpty() ? "Key" : e.label)
                + "  " + KeyVault.mask(value));
            row.addView(label);
            Switch sw = new Switch(act);
            sw.setChecked(e.enabled);
            sw.setOnCheckedChangeListener((b, on) ->
                KeyPoolStore.setEnabled(act, st.editing.id, e.id, on));
            row.addView(sw);
            TextView remove = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_BADGE_TEXT, false);
            remove.setText("Remove");
            remove.setOnClickListener(v -> {
                KeyPoolStore.removeKey(act, st.editing.id, e.id);
                st.editing.hasKey = KeyPoolStore.defaultValue(act,
                    st.editing.id) != null;
                ProviderStore.save(act, st.editing);
                refreshPool(st);
            });
            row.addView(remove);
            st.poolBox.addView(row, gapTop(act));
        }
        LinearLayout rotateRow = new LinearLayout(act);
        rotateRow.setOrientation(LinearLayout.HORIZONTAL);
        rotateRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView rotateLabel = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        rotateLabel.setText("Rotate keys per request");
        rotateRow.addView(rotateLabel);
        Switch rotateSw = new Switch(act);
        rotateSw.setChecked(pool.rotate);
        rotateSw.setOnCheckedChangeListener((b, on) ->
            KeyPoolStore.setRotate(act, st.editing.id, on));
        rotateRow.addView(rotateSw);
        st.poolBox.addView(rotateRow, gapTop(act));
    }

    private static void addPoolKey(final State st) {
        String value = st.poolKeyInput.getText().toString().trim();
        String label = st.poolLabelInput.getText().toString().trim();
        String verdict = KeyPoolStore.addKey(st.act, st.editing.id,
            label, value);
        if (!verdict.isEmpty()) {
            st.poolErrorLine.setText(verdict);
            st.poolErrorLine.setVisibility(View.VISIBLE);
            return;
        }
        st.poolErrorLine.setVisibility(View.GONE);
        st.poolKeyInput.setText("");
        st.poolLabelInput.setText("");
        st.editing.hasKey = true;
        ProviderStore.save(st.act, st.editing);
        refreshPool(st);
    }

    /** Host only for display: scheme and path stripped. */
    public static String hostOnly(String url) {
        if (url == null) return "";
        String s = url.trim();
        int scheme = s.indexOf("://");
        if (scheme >= 0) s = s.substring(scheme + 3);
        int slash = s.indexOf('/');
        if (slash >= 0) s = s.substring(0, slash);
        return s;
    }

    private static View headerRow(final State st, String title,
                                  String stepText) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView titleView = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText(title);
        row.addView(titleView);
        TextView step = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        step.setText(stepText);
        LinearLayout.LayoutParams stepLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        stepLp.leftMargin = UiTheme.dp(act, STEP_GAP);
        step.setLayoutParams(stepLp);
        row.addView(step);
        View spacer = new View(act);
        row.addView(spacer, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        LinearLayout closeBox = new LinearLayout(act);
        closeBox.setGravity(Gravity.CENTER);
        int btn = UiTheme.dp(act, UiTheme.ICON_BTN);
        closeBox.setLayoutParams(new LinearLayout.LayoutParams(btn, btn));
        closeBox.setContentDescription("Close");
        closeBox.addView(UiTheme.iconView(act, R.drawable.ic_close,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        closeBox.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
        });
        row.addView(closeBox);
        return row;
    }

    /** The request format chooser: a single choice dialog
     *  over the four wire words, applied on tap. */
    private static void pickWire(final State st) {
        new AlertDialog.Builder(st.act)
            .setTitle("Request format")
            .setSingleChoiceItems(WIRE_LABELS, wireIndex(st.wirePin),
                (d, which) -> {
                    st.wirePin = WIRE_PINS[which];
                    if (st.wireRow != null) {
                        st.wireRow.setText(WIRE_LABELS[which]);
                    }
                    d.dismiss();
                })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /** A tappable row styled like a form field, for chooser
     *  values that are picked from a list, not typed. */
    private static TextView choiceRow(Activity act, String text) {
        TextView row = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        row.setText(text);
        row.setBackground(UiTheme.roundedEdge(act,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        row.setPadding(h, v, h, v);
        return row;
    }

    private static TextView fieldLabel(Activity act, String label) {
        TextView t = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP + 4);
        lp.bottomMargin = UiTheme.dp(act, 4);
        t.setLayoutParams(lp);
        return t;
    }

    private static EditText field(Activity act, String hint) {
        EditText input = new EditText(act);
        input.setBackground(UiTheme.roundedEdge(act,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(hint);
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        return input;
    }

    private static LinearLayout.LayoutParams gapTop(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }
}

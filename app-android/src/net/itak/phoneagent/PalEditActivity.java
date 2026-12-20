package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;

/**
 * The Pal editor: one user Pal at a time. Fields are Name,
 * Brain, System prompt, Tool set, and Strictness.
 *
 * The Brain row opens the model picker in its provider
 * selection mode and stores the chosen entry's identity the
 * way ModelScope names a pick: the provider id and model id
 * pair (a ProviderStore record id plus its model id for a
 * remote pick, the local provider id plus the file name for an
 * on-device pick). The "Global default" choice in the same
 * dialog clears both, which is how a Pal says it uses whatever
 * brain the app is set to.
 *
 * The Tool set line is not editable: tool sets arrive with the
 * tool phases (Phase 6), so the stored value stays "none" and
 * the line says so instead of offering choices that do not
 * exist yet. Strictness is a chooser over the four ladder rung
 * names, with the plain note that a Pal can only raise the
 * floor and Full access needs the ladder itself at Full access.
 *
 * Save refuses an empty name with a plain words popup. A
 * built-in Pal can be opened here only defensively; its fields
 * are shown disabled and there is no Save, because built-ins
 * ship as core data and are not editable.
 */
public class PalEditActivity extends Activity {

    public static final String EXTRA_PAL_ID = "pal_id";

    public static void open(Context ctx, String palId) {
        Intent i = new Intent(ctx, PalEditActivity.class);
        i.putExtra(EXTRA_PAL_ID, palId == null ? "" : palId);
        ctx.startActivity(i);
    }

    private EditText nameInput;
    private EditText promptInput;
    private TextView brainValue;
    private Button strictnessButton;

    private String editingId = "";
    private boolean editingBuiltin;
    private String brainProviderId = "";
    private String brainModelId = "";
    private int strictness = UiSettings.RUNG_CONFIRM_RISKY;

    private final ModelPickerSheet.Callback pickerCallback =
        new ModelPickerSheet.Callback() {
            @Override public void onPick(ModelEntry e) {
                brainProviderId = ModelScope.providerIdFor(e);
                brainModelId = ModelScope.modelIdFor(e);
                refreshBrainLine();
            }
            @Override public void onDownload(ModelEntry e) {
                Core.nativeDiag("pals: editor picker download "
                    + "handed back to the picker flow");
            }
        };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        String wanted = getIntent() == null ? ""
            : orEmpty(getIntent().getStringExtra(EXTRA_PAL_ID));
        Pals.Pal existing = wanted.isEmpty()
            ? null : Pals.load(this).find(wanted);
        if (existing != null) {
            editingId = existing.id;
            editingBuiltin = existing.builtin;
            brainProviderId = orEmpty(existing.providerId);
            brainModelId = orEmpty(existing.modelId);
            strictness = clampRung(existing.strictness);
        }
        Core.nativeDiag(existing == null
            ? "pals: editor opened for a new Pal"
            : "pals: editor opened for Pal " + editingId);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this,
            existing == null ? "New Pal" : "Edit Pal",
            UiTheme.COLOR_TEXT));

        if (editingBuiltin) {
            TextView note = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_WARNING, false);
            note.setText("Built-in Pals ship with the app and "
                + "cannot be edited or deleted.");
            root.addView(withGap(note));
        }

        root.addView(fieldLabel("Name"));
        nameInput = field("Pal name");
        if (existing != null) nameInput.setText(existing.name);
        root.addView(withGap(nameInput));

        root.addView(fieldLabel("Brain"));
        brainValue = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        root.addView(withGap(brainValue));
        Button chooseBrain = UiTheme.secondaryButton(this,
            "Choose brain");
        chooseBrain.setOnClickListener(v -> chooseBrain());
        root.addView(withGap(chooseBrain));
        refreshBrainLine();

        root.addView(fieldLabel("System prompt"));
        promptInput = field("What this Pal should be and do");
        promptInput.setSingleLine(false);
        promptInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        promptInput.setMinLines(4);
        promptInput.setGravity(android.view.Gravity.TOP);
        if (existing != null) {
            promptInput.setText(existing.systemPrompt);
        }
        root.addView(withGap(promptInput));

        root.addView(fieldLabel("Tool set"));
        TextView toolLine = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        toolLine.setText("None. Tool sets arrive with the tool "
            + "phases, in Phase 6, so every Pal carries \"none\" "
            + "for now.");
        root.addView(withGap(toolLine));

        root.addView(fieldLabel("Strictness"));
        strictnessButton = UiTheme.secondaryButton(this, "");
        strictnessButton.setOnClickListener(v -> chooseStrictness());
        root.addView(withGap(strictnessButton));
        refreshStrictnessButton();
        TextView strictNote = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        strictNote.setText("A Pal can only raise the floor the "
            + "permission ladder sets, never lower it. Full "
            + "access takes effect only when the ladder itself "
            + "is set to Full access.");
        root.addView(withGap(strictNote));

        if (!editingBuiltin) {
            Button save = UiTheme.primaryButton(this, "Save Pal");
            save.setOnClickListener(v -> save());
            root.addView(withGap(save));
        } else {
            nameInput.setEnabled(false);
            promptInput.setEnabled(false);
            chooseBrain.setEnabled(false);
            strictnessButton.setEnabled(false);
        }

        setContentView(scroll);
    }

    private void chooseBrain() {
        new AlertDialog.Builder(this)
            .setTitle("Brain for this Pal")
            .setItems(new String[]{
                "Global default",
                "Pick a model...",
            }, (d, which) -> {
                if (which == 0) {
                    brainProviderId = "";
                    brainModelId = "";
                    refreshBrainLine();
                } else {
                    List<ModelEntry> models = ModelCatalog.load(this);
                    String currentFile =
                        ModelScope.LOCAL_PROVIDER_ID.equals(brainProviderId)
                            ? brainModelId : "";
                    ModelPickerSheet.show(this, models, currentFile,
                        pickerCallback, true);
                }
            })
            .show();
    }

    private void chooseStrictness() {
        new AlertDialog.Builder(this)
            .setTitle("Strictness")
            .setSingleChoiceItems(UiSettings.RUNG_NAMES, strictness,
                (d, which) -> {
                    strictness = which;
                    refreshStrictnessButton();
                    d.dismiss();
                })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void refreshBrainLine() {
        Pals.Pal probe = new Pals.Pal();
        probe.providerId = brainProviderId;
        probe.modelId = brainModelId;
        brainValue.setText(Pals.brainSummary(this, probe));
    }

    private void refreshStrictnessButton() {
        strictnessButton.setText(
            UiSettings.RUNG_NAMES[clampRung(strictness)]);
    }

    private void save() {
        String name = nameInput.getText() == null
            ? "" : nameInput.getText().toString().trim();
        if (name.isEmpty()) {
            new AlertDialog.Builder(this)
                .setTitle("A Pal needs a name")
                .setMessage("Give this Pal a name before saving, "
                    + "so you can pick it out in the list.")
                .setPositiveButton("OK", null)
                .show();
            return;
        }
        Pals.Pal pal = new Pals.Pal();
        pal.id = editingId;
        pal.name = name;
        pal.providerId = brainProviderId;
        pal.modelId = brainModelId;
        pal.systemPrompt = promptInput.getText() == null
            ? "" : promptInput.getText().toString();
        pal.toolSet = Pals.TOOL_SET_NONE;
        pal.strictness = strictness;
        if (Pals.saveUserPal(this, pal)) {
            Core.nativeDiag("pals: saved Pal " + pal.id);
            finish();
        } else {
            new AlertDialog.Builder(this)
                .setTitle("The Pal could not be saved")
                .setMessage("The core refused the save. The "
                    + "reason is in the diagnostic log.")
                .setPositiveButton("OK", null)
                .show();
        }
    }

    private TextView fieldLabel(String label) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        t.setLayoutParams(lp);
        return t;
    }

    private EditText field(String hint) {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(hint);
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        return input;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private static int clampRung(int rung) {
        if (rung < 0) return 0;
        if (rung >= UiSettings.RUNG_NAMES.length) {
            return UiSettings.RUNG_NAMES.length - 1;
        }
        return rung;
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }
}

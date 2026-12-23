package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.text.Editable;
import android.text.TextWatcher;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The "Add custom model" dialog (NG11): one model id field and
 * one reasoning checkbox for a single provider, in the raw
 * AlertDialog plus LinearLayout shape the other small dialogs
 * in this codebase use. There is deliberately no other
 * validation: no length cap, no format check, no duplicate
 * warning. The provider itself is the judge of whether the id
 * names a real model, and it says so at call time. Confirm
 * stores the model through ProviderStore.addCustomModel and
 * reports the added id back so the caller can select it at
 * once. Never throws to callers.
 */
public final class AddCustomModelDialog {
    private AddCustomModelDialog() {}

    /** Fired once, after the custom model has been stored. */
    public interface Callback {
        void onAdded(String modelId);
    }

    public static void show(final Activity act,
                            final ProviderStore.Record rec,
                            final Callback cb) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        col.setPadding(pad, 0, pad, 0);

        TextView body = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        body.setText("Add any model ID supported by " + rec.name + ".");
        col.addView(body);

        TextView label = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        label.setText("Model ID");
        LinearLayout.LayoutParams labelLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        labelLp.topMargin = UiTheme.dp(act, UiTheme.GAP + 4);
        labelLp.bottomMargin = UiTheme.dp(act, 4);
        label.setLayoutParams(labelLp);
        col.addView(label);

        final EditText input = new EditText(act);
        input.setBackground(UiTheme.roundedEdge(act,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint("e.g. meta-llama/llama-3.3-70b");
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        col.addView(input);

        final CheckBox reasoning = new CheckBox(act);
        reasoning.setText("Reasoning model");
        reasoning.setTextColor(UiTheme.COLOR_TEXT);
        reasoning.setTextSize(UiTheme.TEXT_BODY);
        reasoning.setChecked(false);
        LinearLayout.LayoutParams boxLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        boxLp.topMargin = UiTheme.dp(act, UiTheme.GAP + 4);
        reasoning.setLayoutParams(boxLp);
        col.addView(reasoning);

        TextView reasoningNote = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        reasoningNote.setText(
            "Enables thinking level ladder for this model");
        col.addView(reasoningNote);

        final AlertDialog dialog = new AlertDialog.Builder(act)
            .setTitle("Add custom model")
            .setView(col)
            .setPositiveButton("Add & Select", (d, w) -> {
                String id = input.getText() == null
                    ? "" : input.getText().toString().trim();
                if (id.isEmpty()) return;
                ProviderStore.addCustomModel(act, rec.id, id,
                    reasoning.isChecked() ? Boolean.TRUE : null);
                Core.nativeDiag("custom model added for "
                    + rec.name + ": " + id);
                if (cb != null) cb.onAdded(id);
            })
            .setNegativeButton("Cancel", null)
            .create();
        dialog.setOnShowListener(d -> {
            // The confirm button stays disabled until the field
            // holds a non-blank id; the watcher keeps it in step
            // with the text as the user types.
            final Button add = dialog.getButton(
                AlertDialog.BUTTON_POSITIVE);
            if (add != null) add.setEnabled(false);
            input.addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence s, int a,
                                              int b, int c) {}
                @Override
                public void onTextChanged(CharSequence s, int a,
                                          int b, int c) {}
                @Override
                public void afterTextChanged(Editable s) {
                    if (add != null) {
                        add.setEnabled(s != null
                            && !s.toString().trim().isEmpty());
                    }
                }
            });
        });
        dialog.show();
    }
}

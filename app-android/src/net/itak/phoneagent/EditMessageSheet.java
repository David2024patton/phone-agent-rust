package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The editor for one sent user message (KG4), the original's
 * EditMessageSheet shape in this app's dialog form: the
 * message's visible text in a field, ready to change, with
 * the resend behind a confirm step that names the
 * truncation before anything is deleted.
 *
 * Every label and wording comes from the caller, which read
 * them from the core's message_edit_* settings through
 * ChatStore.prepareEdit; this class holds no wording of its
 * own beyond the Cancel button, which follows the rename
 * dialog's shape. Attachments are not edited here: the
 * message's stored media and folded file blocks ride the
 * resend unchanged (ChatRunner.editAndResend), which the
 * confirm text's settings wording covers.
 */
public final class EditMessageSheet {
    private EditMessageSheet() {}

    /** Fired once with the edited text, after the confirm. */
    public interface Callback {
        void onResend(String newText);
    }

    public static final String BTN_CANCEL = "Cancel";

    public static void show(final Activity act,
                            final ChatStore.EditPrep labels,
                            String visibleText,
                            final Callback cb) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        col.setPadding(pad, 0, pad, 0);

        final EditText input = new EditText(act);
        input.setSingleLine(false);
        input.setMinLines(3);
        input.setMaxLines(10);
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setText(visibleText == null ? "" : visibleText);
        input.setSelection(input.getText().length());
        col.addView(input);

        final TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_PALE_RED, false);
        note.setText(labels.emptyRefusal);
        note.setVisibility(View.GONE);
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        nlp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(nlp);
        col.addView(note);

        final AlertDialog dialog = new AlertDialog.Builder(act)
            .setTitle(labels.sheetTitle)
            .setView(col)
            .setPositiveButton(labels.resendLabel, null)
            .setNegativeButton(BTN_CANCEL, null)
            .create();
        dialog.setOnShowListener(d -> {
            // The resend button is wired by hand so an empty
            // edit keeps the sheet open with its note showing,
            // and so the confirm step can run before anything
            // is deleted.
            dialog.getButton(AlertDialog.BUTTON_POSITIVE)
                .setOnClickListener(v -> {
                    String next = input.getText() == null
                        ? "" : input.getText().toString();
                    if (next.trim().isEmpty()) {
                        note.setVisibility(View.VISIBLE);
                        Core.nativeDiag(
                            "message_edit: sheet refused empty text");
                        return;
                    }
                    dialog.dismiss();
                    confirm(act, labels, next, cb);
                });
        });
        dialog.show();
    }

    /** The confirm step: it names the truncation, and only
     *  its positive button hands the edit to the callback. */
    private static void confirm(Activity act,
                                ChatStore.EditPrep labels,
                                final String newText,
                                final Callback cb) {
        new AlertDialog.Builder(act)
            .setTitle(labels.confirmTitle)
            .setMessage(labels.confirmText)
            .setPositiveButton(labels.resendLabel,
                (d, w) -> { if (cb != null) cb.onResend(newText); })
            .setNegativeButton(BTN_CANCEL, null)
            .show();
    }
}

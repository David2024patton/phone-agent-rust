package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The rename dialog for one chat, opened from its row menu. The
 * field starts filled with the current title. Save goes through
 * ChatStore.rename; when it refuses (an empty or all-whitespace
 * title) the dialog stays open and says so in plain words under
 * the field, instead of closing on a silent no-op.
 */
public final class ChatRenameDialog {
    private ChatRenameDialog() {}

    /** Fired once, after a rename the store accepted. */
    public interface Callback {
        void onRenamed();
    }

    public static final String TITLE = "Rename chat";
    public static final String EMPTY_NOTE =
        "Give the chat a name first. The title cannot be empty.";
    public static final String BTN_SAVE = "Save";
    public static final String BTN_CANCEL = "Cancel";

    public static void show(final Activity act, final ChatStore.ThreadData t,
                            final Callback cb) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        col.setPadding(pad, 0, pad, 0);

        final EditText input = new EditText(act);
        input.setSingleLine(true);
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint("Chat title");
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setText(t.title == null ? "" : t.title);
        input.setSelection(input.getText().length());
        col.addView(input);

        final TextView note = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_PALE_RED, false);
        note.setText(EMPTY_NOTE);
        note.setVisibility(View.GONE);
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        nlp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        note.setLayoutParams(nlp);
        col.addView(note);

        final AlertDialog dialog = new AlertDialog.Builder(act)
            .setTitle(TITLE)
            .setView(col)
            .setPositiveButton(BTN_SAVE, null)
            .setNegativeButton(BTN_CANCEL, null)
            .create();
        dialog.setOnShowListener(d -> {
            // The positive button is wired by hand so a refused
            // rename keeps the dialog open with its note showing.
            dialog.getButton(AlertDialog.BUTTON_POSITIVE)
                .setOnClickListener(v -> {
                    String next = input.getText() == null
                        ? "" : input.getText().toString();
                    if (!ChatStore.rename(act, t.id, next)) {
                        note.setVisibility(View.VISIBLE);
                        Core.nativeDiag("rename refused for thread "
                            + t.id + ": empty title");
                        return;
                    }
                    Core.nativeDiag("thread renamed: " + t.id);
                    dialog.dismiss();
                    if (cb != null) cb.onRenamed();
                });
        });
        dialog.show();
    }
}

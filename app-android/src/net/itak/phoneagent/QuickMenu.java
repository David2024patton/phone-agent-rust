package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The header overflow menu, as a bottom sheet: quick-open entries
 * for later phases, live rows for thinking, permission, find in
 * chat, and the real context limits. Slot rows dismiss the sheet
 * first, then open their placeholder screen; live rows hand back
 * to the host.
 */
public final class QuickMenu {
    private QuickMenu() {}

    public interface Host {
        void onFindInChat();
        void onOpenPermissions();
        void onOpenThinking();
        void onOpenPicker();
    }

    public static void show(final Activity act, final Host host) {
        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Quick Open");
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.bottomMargin = UiTheme.dp(act, UiTheme.GAP);
        title.setLayoutParams(tlp);
        content.addView(title);

        final Dialog[] box = new Dialog[1];

        content.addView(row(act, 0, 0, "Quick Open", null, false,
            slot(act, box, "Quick Open", "Phase 5",
                "Finding and jumping between chats, projects and files by name arrives with the agent loop in Phase 5.")));
        content.addView(row(act, 0, 0, "Search project", null, false,
            slot(act, box, "Search project", "Phase 5",
                "Searching a project by name arrives with the agent loop in Phase 5.")));
        content.addView(row(act, 0, 0, "Command palette", null, false,
            slot(act, box, "Command palette", "Phase 5",
                "The command palette arrives with the agent loop in Phase 5.")));

        content.addView(divider(act));

        content.addView(row(act, R.drawable.ic_github, UiTheme.COLOR_TEXT,
            "GitHub", null, false,
            slot(act, box, "GitHub", "Phase 11",
                "The GitHub connector arrives in Phase 11. This button is its home, and it does nothing until then.")));
        content.addView(row(act, R.drawable.ic_plan, UiTheme.COLOR_TEXT,
            "Plan mode", null, false,
            slot(act, box, "Plan mode", "Phase 5",
                "The agent plans before it acts. Plan mode arrives with the agent loop in Phase 5.")));
        content.addView(row(act, R.drawable.ic_branch, UiTheme.COLOR_TEXT,
            "Dual planning", null, false,
            slot(act, box, "Dual planning", "Phase 5",
                "Two plans side by side arrive with the agent loop in Phase 5.")));

        content.addView(row(act, R.drawable.ic_brain, UiTheme.COLOR_TEXT,
            "Thinking", "- Thinking", true, v -> {
                dismiss(box);
                if (host != null) host.onOpenThinking();
            }));

        int rung = UiSettings.rung(act);
        content.addView(row(act, R.drawable.ic_shield,
            rung == UiSettings.RUNG_FULL_ACCESS
                ? UiTheme.COLOR_WARNING : UiTheme.COLOR_MUTED,
            "Permission", "- " + UiSettings.RUNG_NAMES[rung], true, v -> {
                dismiss(box);
                if (host != null) host.onOpenPermissions();
            }));

        content.addView(row(act, R.drawable.ic_search, UiTheme.COLOR_TEXT,
            "Find in chat", null, false, v -> {
                dismiss(box);
                if (host != null) host.onFindInChat();
            }));

        content.addView(row(act, R.drawable.ic_context, UiTheme.COLOR_TEXT,
            "Context & limits", null, false, v -> {
                dismiss(box);
                new AlertDialog.Builder(act)
                    .setTitle("Context & limits")
                    .setMessage("Context window: 4,096 tokens\n"
                        + "Longest reply: " + Core.nativeMaxTokens() + " tokens\n"
                        + "Tokens used in this chat: not reported by the local engine")
                    .setPositiveButton("Close", null)
                    .show();
            }));

        content.addView(divider(act));

        content.addView(row(act, R.drawable.ic_terminal, UiTheme.COLOR_TEXT,
            "Terminal", null, false,
            slot(act, box, "Terminal", "Phase 6",
                "A terminal for the workspace arrives with tools in Phase 6.")));
        content.addView(row(act, R.drawable.ic_globe, UiTheme.COLOR_TEXT,
            "Web preview (localhost)", null, false,
            slot(act, box, "Web preview (localhost)", "Phase 6",
                "Previewing a local web server arrives with tools in Phase 6.")));

        // Undo: greyed, no click; chat changes no files yet.
        LinearLayout undo = rowLayout(act);
        android.widget.ImageView undoIcon = UiTheme.iconView(act,
            R.drawable.ic_undo, UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
        LinearLayout.LayoutParams uilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        uilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        undoIcon.setLayoutParams(uilp);
        undo.addView(undoIcon);
        TextView undoLabel = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        undoLabel.setText("Undo file changes...");
        undoLabel.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        undo.addView(undoLabel);
        TextView undoNote = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        undoNote.setText("Nothing to undo");
        undo.addView(undoNote);
        content.addView(undo);

        box[0] = SheetUi.bottomSheet(act, content);
    }

    private static void dismiss(Dialog[] box) {
        if (box[0] != null) box[0].dismiss();
    }

    private static View.OnClickListener slot(final Activity act,
                                             final Dialog[] box,
                                             final String title,
                                             final String phase,
                                             final String body) {
        return v -> {
            dismiss(box);
            SlotActivity.open(act, title, phase, body);
        };
    }

    private static View divider(Activity act) {
        View line = new View(act);
        line.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(act, 1));
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        lp.bottomMargin = UiTheme.dp(act, UiTheme.GAP);
        line.setLayoutParams(lp);
        return line;
    }

    private static LinearLayout rowLayout(Activity act) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V),
            0, UiTheme.dp(act, UiTheme.ROW_PAD_V));
        row.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        return row;
    }

    private static View row(Activity act, int iconRes, int iconTint,
                            String label, String rightText, boolean chevron,
                            View.OnClickListener click) {
        LinearLayout row = rowLayout(act);
        if (iconRes != 0) {
            android.widget.ImageView icon = UiTheme.iconView(act, iconRes,
                UiTheme.ICON_GLYPH, iconTint);
            LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
                UiTheme.dp(act, UiTheme.ICON_GLYPH),
                UiTheme.dp(act, UiTheme.ICON_GLYPH));
            ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
            icon.setLayoutParams(ilp);
            row.addView(icon);
        }
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label);
        t.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        row.addView(t);
        if (rightText != null) {
            TextView r = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            r.setText(rightText);
            row.addView(r);
        }
        if (chevron) {
            android.widget.ImageView chev = UiTheme.iconView(act,
                R.drawable.ic_chev_right, UiTheme.ICON_GLYPH,
                UiTheme.COLOR_MUTED);
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                UiTheme.dp(act, UiTheme.ICON_GLYPH),
                UiTheme.dp(act, UiTheme.ICON_GLYPH));
            clp.leftMargin = UiTheme.dp(act, 4);
            chev.setLayoutParams(clp);
            row.addView(chev);
        }
        if (click != null) row.setOnClickListener(click);
        return row;
    }
}

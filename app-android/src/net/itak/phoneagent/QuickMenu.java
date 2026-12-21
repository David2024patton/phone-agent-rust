package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.Switch;
import android.widget.TextView;

/**
 * The header overflow menu, as a floating card anchored top-right
 * under the header (drift 07 entry E1): quick-open entries for
 * later phases, live connection rows for the signed-in forges
 * (ForgeConnections), live rows for thinking, permission, find in chat,
 * the plan mode and dual planning switches (stored in
 * UiSettings), and the real Context & limits sheet. Slot rows dismiss the menu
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

        // No title header: the first row is "Quick Open" itself
        // (entry E2).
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

        // Live connection rows take the old static GitHub
        // row's spot: one row per signed-in forge, carrying
        // that forge's logo and the account signed in on
        // it, read from stored state at open time (never a
        // network call). With nothing signed in, a single
        // Sign in row opens the sign-in list instead.
        java.util.List<ForgeConnections.Link> links =
            ForgeConnections.signedIn(act);
        if (links.isEmpty()) {
            content.addView(row(act, R.drawable.ic_person,
                UiTheme.COLOR_TEXT, "Sign in", null, true, v -> {
                    dismiss(box);
                    act.startActivity(new android.content.Intent(act,
                        SignInListActivity.class));
                }));
        } else {
            for (final ForgeConnections.Link link : links) {
                content.addView(connectionRow(act, link, box));
            }
        }
        content.addView(switchRow(act, R.drawable.ic_plan,
            "Plan mode", "Applies to Code runs",
            UiSettings.planMode(act), on -> {
                UiSettings.setPlanMode(act, on);
                Core.nativeDiag("quick menu: plan mode set to " + on);
            }));
        content.addView(switchRow(act, R.drawable.ic_branch,
            "Dual planning", null,
            UiSettings.dualPlanning(act), on -> {
                UiSettings.setDualPlanning(act, on);
                Core.nativeDiag("quick menu: dual planning set to "
                    + on);
            }));

        content.addView(row(act, R.drawable.ic_brain, UiTheme.COLOR_TEXT,
            "Thinking \u00B7 On", null, true, v -> {
                dismiss(box);
                if (host != null) host.onOpenThinking();
            }));

        int rung = UiSettings.rung(act);
        content.addView(row(act, R.drawable.ic_shield,
            rung == UiSettings.RUNG_FULL_ACCESS
                ? UiTheme.COLOR_WARNING : UiTheme.COLOR_ACCENT,
            "Permission \u00B7 " + UiSettings.RUNG_NAMES[rung], null, true,
            v -> {
                dismiss(box);
                if (host != null) host.onOpenPermissions();
            }));

        content.addView(row(act, R.drawable.ic_search, UiTheme.COLOR_TEXT,
            "Find in chat", null, false, v -> {
                dismiss(box);
                if (host != null) host.onFindInChat();
            }));

        content.addView(row(act, R.drawable.ic_person, UiTheme.COLOR_TEXT,
            "Pals", null, false, v -> {
                dismiss(box);
                act.startActivity(new android.content.Intent(act,
                    PalsActivity.class));
            }));

        content.addView(row(act, R.drawable.ic_chart_search,
            UiTheme.COLOR_TEXT,
            ContextSheet.TITLE, null, false, v -> {
                dismiss(box);
                ContextSheet.show(act);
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

        // Undo: the row container is disabled, no click, no
        // right-side note; chat changes no files yet (entry E5).
        LinearLayout undo = rowLayout(act);
        undo.setEnabled(false);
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
        undoLabel.setText("Undo file changes\u2026");
        undoLabel.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        undo.addView(undoLabel);
        content.addView(undo);

        box[0] = SheetUi.topRightCard(act, content);
    }

    private static void dismiss(Dialog[] box) {
        if (box[0] != null) box[0].dismiss();
    }

    /** Receives a switch row flip with the new stored value. */
    private interface ToggleSink {
        void onToggle(boolean on);
    }

    /**
     * A switch row in the shape of the settings screens' switch
     * rows: icon, label (with an optional small subtitle under
     * it), and a Switch on the right reflecting the stored
     * value. Flipping the switch, or tapping the row, writes
     * through the sink; the menu stays open so the flip is
     * visible.
     */
    private static View switchRow(Activity act, int iconRes,
                                  String label, String subtitle,
                                  boolean on, final ToggleSink sink) {
        LinearLayout row = rowLayout(act);
        android.widget.ImageView icon = UiTheme.iconView(act, iconRes,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label);
        col.addView(t);
        if (subtitle != null) {
            TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            sub.setText(subtitle);
            col.addView(sub);
        }
        row.addView(col);
        final Switch toggle = new Switch(act);
        toggle.setContentDescription(label);
        toggle.setChecked(on);
        toggle.setOnCheckedChangeListener((btn, checked) -> {
            if (sink != null) sink.onToggle(checked);
        });
        row.addView(toggle);
        row.setOnClickListener(v -> toggle.setChecked(
            !toggle.isChecked()));
        return row;
    }

    /**
     * A connection row: the forge's logo, the signed-in
     * account as the main line, and the forge name under
     * it. When no account label is stored for the forge,
     * the forge name alone is the main line; an account
     * is never guessed. Tapping opens that forge's own
     * screen.
     */
    private static View connectionRow(final Activity act,
                                      final ForgeConnections.Link link,
                                      final Dialog[] box) {
        LinearLayout row = rowLayout(act);
        android.widget.ImageView icon = UiTheme.iconView(act,
            link.iconRes, UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        boolean hasLogin = !link.login.isEmpty();
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(hasLogin ? link.login : link.forgeName);
        col.addView(t);
        if (hasLogin) {
            TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            sub.setText(link.forgeName);
            col.addView(sub);
        }
        row.addView(col);
        row.setOnClickListener(v -> {
            dismiss(box);
            act.startActivity(new android.content.Intent(act,
                link.target));
        });
        return row;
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

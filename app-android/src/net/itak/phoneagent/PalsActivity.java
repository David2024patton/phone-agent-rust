package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The Pals manager: the built-in Pals first, then the user's
 * own Pals, one card per Pal. Each card shows the Pal name, its
 * brain summary, and its strictness name, with the effective
 * rung in plain words when the ladder in force changes what
 * the Pal's own rung alone would say, plus an Active marker on
 * the active Pal.
 *
 * Tapping a card switches the active Pal, after a plain
 * confirmation when the tap is on a different Pal. The switch
 * applies to the NEXT new chat; chats that already exist keep
 * the brain and prompt they started with, and nothing here
 * reaches into a live chat. "New Pal" opens the editor.
 * Built-in Pals cannot be edited or deleted; user Pals get
 * Edit and Delete, and deleting the active Pal clears the
 * active Pal.
 */
public class PalsActivity extends Activity {

    private LinearLayout listHost;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("pals opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, "Pals", UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A Pal is a brain, a prompt, and a "
            + "strictness, saved as one named preset. The active "
            + "Pal shapes the next new chat. Chats you already "
            + "have keep the Pal they started with.");
        root.addView(withGap(intro));

        Button newPal = UiTheme.primaryButton(this, "New Pal");
        newPal.setOnClickListener(v ->
            PalEditActivity.open(PalsActivity.this, ""));
        root.addView(withGap(newPal));

        listHost = new LinearLayout(this);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(listHost));

        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        rebuild();
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private void rebuild() {
        listHost.removeAllViews();
        Pals.State st = Pals.load(this);
        int ladder = UiSettings.rung(this);

        listHost.addView(sectionLabel("Built-in Pals"));
        for (Pals.Pal p : st.builtins) {
            listHost.addView(withGap(palCard(st, p, ladder)));
        }

        listHost.addView(sectionLabel("Your Pals"));
        if (st.user.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            none.setText("No Pals of your own yet. Use New Pal "
                + "to make one.");
            listHost.addView(withGap(none));
        }
        for (Pals.Pal p : st.user) {
            listHost.addView(withGap(palCard(st, p, ladder)));
        }
    }

    private TextView sectionLabel(String label) {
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

    private View palCard(final Pals.State st, final Pals.Pal pal,
                         int ladder) {
        LinearLayout card = UiTheme.rowCard(this);
        boolean isActive = pal.id != null && pal.id.equals(st.activeId);

        LinearLayout nameRow = new LinearLayout(this);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(pal.name);
        name.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        nameRow.addView(name);
        if (isActive) nameRow.addView(UiTheme.badge(this, "Active"));
        card.addView(nameRow);

        TextView brain = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        brain.setText("Brain: " + Pals.brainSummary(this, pal));
        card.addView(withGap(brain));

        TextView strict = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        strict.setText(strictnessLine(pal, ladder));
        card.addView(withGap(strict));

        if (!pal.builtin) {
            LinearLayout actions = new LinearLayout(this);
            actions.setOrientation(LinearLayout.HORIZONTAL);
            Button edit = UiTheme.secondaryButton(this, "Edit");
            edit.setOnClickListener(v ->
                PalEditActivity.open(PalsActivity.this, pal.id));
            actions.addView(edit, halfWidth());
            Button delete = UiTheme.secondaryButton(this, "Delete");
            delete.setTextColor(UiTheme.COLOR_PALE_RED);
            delete.setOnClickListener(v -> confirmDelete(pal));
            LinearLayout.LayoutParams dlp = halfWidth();
            dlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
            actions.addView(delete, dlp);
            card.addView(withGap(actions));
        }

        card.setOnClickListener(v -> {
            if (pal.id != null && pal.id.equals(st.activeId)) return;
            confirmSwitch(pal);
        });
        return card;
    }

    private LinearLayout.LayoutParams halfWidth() {
        return new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
    }

    /**
     * The strictness line for one Pal: its own rung name, then
     * the effective rung in plain words when it differs from
     * what the Pal's rung alone would suggest. A Pal can only
     * raise the floor the ladder sets, and a Pal at Full access
     * counts only when the ladder itself is at Full access.
     */
    private static String strictnessLine(Pals.Pal pal, int ladder) {
        String line = "Strictness: "
            + UiSettings.RUNG_NAMES[clampRung(pal.strictness)];
        int effective = clampRung(pal.effectiveStrictness);
        if (effective > ladder) {
            line += ". Raises the floor to "
                + UiSettings.RUNG_NAMES[effective] + ".";
        } else if (pal.strictness == UiSettings.RUNG_FULL_ACCESS
                && effective < pal.strictness) {
            line += ". In force: " + UiSettings.RUNG_NAMES[effective]
                + ", because Full access needs the ladder itself "
                + "set to Full access.";
        }
        return line;
    }

    private static int clampRung(int rung) {
        if (rung < 0) return 0;
        if (rung >= UiSettings.RUNG_NAMES.length) {
            return UiSettings.RUNG_NAMES.length - 1;
        }
        return rung;
    }

    private void confirmSwitch(final Pals.Pal pal) {
        new AlertDialog.Builder(this)
            .setTitle("Switch to " + pal.name + "?")
            .setMessage("New chats will use this Pal. Chats you "
                + "already have keep the Pal they started with.")
            .setPositiveButton("Switch", (d, w) -> {
                if (Pals.setActive(this, pal.id)) {
                    Core.nativeDiag("pals: active Pal is now " + pal.id);
                    rebuild();
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void confirmDelete(final Pals.Pal pal) {
        new AlertDialog.Builder(this)
            .setTitle("Delete this Pal?")
            .setMessage(pal.name + " will be removed. Chats that "
                + "already started with it keep their brain and "
                + "prompt.")
            .setPositiveButton("Delete", (d, w) -> {
                if (Pals.deleteUserPal(this, pal.id)) {
                    Core.nativeDiag("pals: deleted Pal " + pal.id);
                    rebuild();
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /** Kept for callers that open the manager by intent. */
    public static void open(android.content.Context ctx) {
        ctx.startActivity(new Intent(ctx, PalsActivity.class));
    }
}

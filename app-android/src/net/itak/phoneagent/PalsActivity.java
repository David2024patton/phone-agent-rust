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
 * reaches into a live chat. "New Pal" opens the editor, and
 * it is disabled when the user library is at its cap.
 *
 * Every card carries a Start button: it makes a fresh thread,
 * stamps that Pal's snapshot onto it, saves it, and opens the
 * chat screen on it. The card menu carries Edit, Duplicate,
 * and Delete on user Pals; built-in Pals cannot be edited or
 * deleted, so their menu carries Duplicate only, and the copy
 * is a user Pal. Duplicate opens the editor on the copy as an
 * unsaved draft, so backing out stores nothing. Deleting asks
 * first, and deleting the active Pal clears the active Pal.
 */
public class PalsActivity extends Activity {

    private LinearLayout listHost;
    private TextView countLabel;
    private Button newPalButton;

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

        root.addView(BackBar.build(this, "Pros", UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A Pro is a brain, a prompt, and a "
            + "strictness, saved as one named preset. The active "
            + "Pro shapes the next new chat. Chats you already "
            + "have keep the Pro they started with.");
        root.addView(withGap(intro));

        countLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        root.addView(withGap(countLabel));

        newPalButton = UiTheme.primaryButton(this, "New Pro");
        newPalButton.setOnClickListener(v ->
            PalEditActivity.open(PalsActivity.this, ""));
        root.addView(withGap(newPalButton));

        Button crewsButton = UiTheme.secondaryButton(this, "Crews");
        crewsButton.setOnClickListener(v ->
            CrewsActivity.open(PalsActivity.this));
        root.addView(withGap(crewsButton));

        Button proposeButton = UiTheme.secondaryButton(this,
            "Propose a new Pro");
        proposeButton.setOnClickListener(v ->
            ProCreationActivity.open(PalsActivity.this));
        root.addView(withGap(proposeButton));

        listHost = new LinearLayout(this);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(listHost));

        // The bottom navigation bar (0.36.116) is a sibling
        // under the scroll area, never an overlay on it.
        LinearLayout shell = new LinearLayout(this);
        shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(UiTheme.COLOR_BG);
        shell.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        shell.addView(BottomNav.attach(this,
            BottomNav.Section.PROS).view());
        setContentView(shell);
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
        if (countLabel != null) {
            countLabel.setText("Yours: " + st.user.size() + " of "
                + Pals.MAX_USER_PALS);
        }
        if (newPalButton != null) {
            newPalButton.setEnabled(st.user.size() < Pals.MAX_USER_PALS);
        }

        listHost.addView(sectionLabel("Built-in Pros"));
        for (Pals.Pal p : st.builtins) {
            listHost.addView(withGap(palCard(st, p, ladder)));
        }

        listHost.addView(sectionLabel("Your Pros"));
        if (st.user.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            none.setText("No Pros of your own yet. Use New Pro "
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

        if (pal.description != null && !pal.description.isEmpty()) {
            TextView desc = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            desc.setText(pal.description);
            card.addView(withGap(desc));
        }

        TextView brain = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        brain.setText("Brain: " + Pals.brainSummary(this, pal));
        card.addView(withGap(brain));

        TextView strict = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        strict.setText(strictnessLine(pal, ladder));
        card.addView(withGap(strict));

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        Button start = UiTheme.primaryButton(this, "Start");
        start.setOnClickListener(v -> startChat(pal));
        actions.addView(start, halfWidth());
        Button menu = UiTheme.secondaryButton(this, "Menu");
        menu.setOnClickListener(v -> showMenu(st, pal));
        LinearLayout.LayoutParams mlp = halfWidth();
        mlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        actions.addView(menu, mlp);
        card.addView(withGap(actions));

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
     * Start a chat with this Pal: a fresh thread is created,
     * the Pal is stamped onto it (brain, prompt, and the full
     * Pal snapshot), the thread is saved, and the chat screen
     * opens on it through the same thread id extra the thread
     * list uses.
     */
    private void startChat(final Pals.Pal pal) {
        ChatStore.ThreadData t = ChatStore.create("");
        Pals.applyPal(this, t, pal);
        ChatStore.save(this, t);
        UiSettings.setLastOpenedThread(this, t.id);
        Intent i = new Intent(this, MainActivity.class);
        i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
        startActivity(i);
    }

    /**
     * The row menu. User Pals get Edit, Duplicate, and Delete;
     * built-in Pals get Duplicate only, because they cannot be
     * edited or deleted and the copy is a user Pal.
     */
    private void showMenu(final Pals.State st, final Pals.Pal pal) {
        final String[] items = pal.builtin
            ? new String[]{"Duplicate"}
            : new String[]{"Edit", "Duplicate", "Delete"};
        new AlertDialog.Builder(this)
            .setTitle(pal.name)
            .setItems(items, (d, which) -> {
                String pick = items[which];
                if ("Edit".equals(pick)) {
                    PalEditActivity.open(PalsActivity.this, pal.id);
                } else if ("Duplicate".equals(pick)) {
                    startDuplicate(st, pal);
                } else if ("Delete".equals(pick)) {
                    confirmDelete(pal);
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /**
     * Duplicate a Pal into the editor as an unsaved draft.
     * Refused with a plain popup when the user library is at
     * its cap, because saving the copy would add a Pal.
     */
    private void startDuplicate(final Pals.State st, final Pals.Pal pal) {
        if (st.user.size() >= Pals.MAX_USER_PALS) {
            new AlertDialog.Builder(this)
                .setTitle("Your Pro library is full")
                .setMessage("You already have " + Pals.MAX_USER_PALS
                    + " Pros of your own, so a copy cannot be "
                    + "saved. Delete one first if you want this "
                    + "copy.")
                .setPositiveButton("OK", null)
                .show();
            return;
        }
        Pals.Pal copy = Pals.duplicate(this, pal);
        if (copy == null) {
            new AlertDialog.Builder(this)
                .setTitle("The copy could not be made")
                .setMessage("Something went wrong while copying "
                    + "this Pro. The reason is in the diagnostic "
                    + "log.")
                .setPositiveButton("OK", null)
                .show();
            return;
        }
        PalEditActivity.openDraft(PalsActivity.this, copy);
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
            .setMessage("New chats will use this Pro. Chats you "
                + "already have keep the Pro they started with.")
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
            .setTitle("Delete this Pro?")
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

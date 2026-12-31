package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The Pros destination module (0.36.134): the Pals
 * manager's whole surface, pulled into the static frame's
 * content socket by AppShell, and hosted standalone by
 * the thin PalsActivity wrapper for direct callers. Its
 * view is built once and kept by the frame, so its scroll
 * position survives section switches.
 *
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
public final class ProsModule implements DestinationModule {

    private final Activity host;
    private final ScrollView scroll;
    private LinearLayout listHost;
    private TextView countLabel;
    private Button newPalButton;

    public ProsModule(Activity host) {
        this.host = host;
        Core.nativeDiag("pros module built");

        scroll = new ScrollView(host);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(host);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(host, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(host, "Pros", UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(host, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A Pro is a brain, a prompt, and a "
            + "strictness, saved as one named preset. The active "
            + "Pro shapes the next new chat. Chats you already "
            + "have keep the Pro they started with.");
        root.addView(withGap(intro));

        countLabel = UiTheme.text(host, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        root.addView(withGap(countLabel));

        newPalButton = UiTheme.primaryButton(host, "New Pro");
        newPalButton.setOnClickListener(v ->
            PalEditActivity.open(host, ""));
        root.addView(withGap(newPalButton));

        Button crewsButton = UiTheme.secondaryButton(host, "Crews");
        crewsButton.setOnClickListener(v ->
            CrewsActivity.open(host));
        root.addView(withGap(crewsButton));

        Button proposeButton = UiTheme.secondaryButton(host,
            "Propose a new Pro");
        proposeButton.setOnClickListener(v ->
            ProCreationActivity.open(host));
        root.addView(withGap(proposeButton));

        listHost = new LinearLayout(host);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(listHost));
    }

    // DestinationModule: the frame's socket contract.

    @Override public String section() { return BottomNavPolicy.PROS; }

    @Override public View view() { return scroll; }

    /** Shown in the socket: the list refreshes, the job
     *  this screen's onResume did as its own activity. */
    @Override public void onShow() { rebuild(); }

    @Override public void onHide() { }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(host, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private void rebuild() {
        listHost.removeAllViews();
        Pals.State st = Pals.load(host);
        int ladder = UiSettings.rung(host);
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
            TextView none = UiTheme.text(host, UiTheme.TEXT_NOTE,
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
        TextView t = UiTheme.text(host, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(host, UiTheme.GAP);
        t.setLayoutParams(lp);
        return t;
    }

    private View palCard(final Pals.State st, final Pals.Pal pal,
                         int ladder) {
        LinearLayout card = UiTheme.rowCard(host);
        boolean isActive = pal.id != null && pal.id.equals(st.activeId);

        LinearLayout nameRow = new LinearLayout(host);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        TextView name = UiTheme.text(host, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(pal.name);
        name.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        nameRow.addView(name);
        if (isActive) nameRow.addView(UiTheme.badge(host, "Active"));
        card.addView(nameRow);

        if (pal.description != null && !pal.description.isEmpty()) {
            TextView desc = UiTheme.text(host, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            desc.setText(pal.description);
            card.addView(withGap(desc));
        }

        TextView brain = UiTheme.text(host, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        brain.setText("Brain: " + Pals.brainSummary(host, pal));
        card.addView(withGap(brain));

        TextView strict = UiTheme.text(host, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        strict.setText(strictnessLine(pal, ladder));
        card.addView(withGap(strict));

        LinearLayout actions = new LinearLayout(host);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        Button start = UiTheme.primaryButton(host, "Start");
        start.setOnClickListener(v -> startChat(pal));
        actions.addView(start, halfWidth());
        Button menu = UiTheme.secondaryButton(host, "Menu");
        menu.setOnClickListener(v -> showMenu(st, pal));
        LinearLayout.LayoutParams mlp = halfWidth();
        mlp.leftMargin = UiTheme.dp(host, UiTheme.GAP);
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
        Pals.applyPal(host, t, pal);
        ChatStore.save(host, t);
        UiSettings.setLastOpenedThread(host, t.id);
        Intent i = new Intent(host, MainActivity.class);
        i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
        host.startActivity(i);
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
        new AlertDialog.Builder(host)
            .setTitle(pal.name)
            .setItems(items, (d, which) -> {
                String pick = items[which];
                if ("Edit".equals(pick)) {
                    PalEditActivity.open(host, pal.id);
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
            new AlertDialog.Builder(host)
                .setTitle("Your Pro library is full")
                .setMessage("You already have " + Pals.MAX_USER_PALS
                    + " Pros of your own, so a copy cannot be "
                    + "saved. Delete one first if you want this "
                    + "copy.")
                .setPositiveButton("OK", null)
                .show();
            return;
        }
        Pals.Pal copy = Pals.duplicate(host, pal);
        if (copy == null) {
            new AlertDialog.Builder(host)
                .setTitle("The copy could not be made")
                .setMessage("Something went wrong while copying "
                    + "this Pro. The reason is in the diagnostic "
                    + "log.")
                .setPositiveButton("OK", null)
                .show();
            return;
        }
        PalEditActivity.openDraft(host, copy);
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
        new AlertDialog.Builder(host)
            .setTitle("Switch to " + pal.name + "?")
            .setMessage("New chats will use this Pro. Chats you "
                + "already have keep the Pro they started with.")
            .setPositiveButton("Switch", (d, w) -> {
                if (Pals.setActive(host, pal.id)) {
                    Core.nativeDiag("pals: active Pal is now " + pal.id);
                    rebuild();
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void confirmDelete(final Pals.Pal pal) {
        new AlertDialog.Builder(host)
            .setTitle("Delete this Pro?")
            .setMessage(pal.name + " will be removed. Chats that "
                + "already started with it keep their brain and "
                + "prompt.")
            .setPositiveButton("Delete", (d, w) -> {
                if (Pals.deleteUserPal(host, pal.id)) {
                    Core.nativeDiag("pals: deleted Pal " + pal.id);
                    rebuild();
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }
}

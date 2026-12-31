package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * The Pros destination module (0.36.134): the Pals
 * manager's whole surface, pulled into the static frame's
 * content socket by AppShell, and hosted standalone by
 * the thin PalsActivity wrapper for direct callers. Its
 * view is built once and kept by the frame, so its scroll
 * position survives section switches.
 *
 * The face (0.36.137): a header with the title and a
 * compact add box, a quiet door row for Propose a new
 * Pro, and one list row per Pro in the home screens'
 * row shape (ListRows): a drawn avatar mark tile, the
 * name with the Active badge, the description, and a
 * small meta line carrying the brain, the tools, and
 * the strictness, with the strictness note under it
 * when what is in force differs from the Pro's own
 * rung. Before 0.36.137 this screen stacked three
 * full-width buttons over oversized cards that each
 * carried two big buttons; David called the look AI
 * slop. No behavior changed with the face: every action
 * the cards carried is on the rows now.
 *
 * The behavior, unchanged: the built-in Pros first,
 * then the user's own. Tapping a row starts a chat with
 * that Pro: a fresh thread, stamped with the Pro's
 * snapshot, saved, and opened. The row's overflow menu
 * carries Make active (when the Pro is not the active
 * one), Edit, Duplicate, and Delete; built-in Pros
 * cannot be edited or deleted, so their menu carries
 * Duplicate only, and the copy is a user Pro. Making a
 * Pro active asks first, and the switch applies to the
 * NEXT new chat; chats that already exist keep the
 * brain and prompt they started with, and nothing here
 * reaches into a live chat. Duplicate opens the editor
 * on the copy as an unsaved draft, so backing out
 * stores nothing. Deleting asks first, and deleting
 * the active Pro clears the active Pro. The header add
 * opens the editor on a new Pro, and it is inert when
 * the user library is at its cap.
 */
public final class ProsModule implements DestinationModule {

    private final Activity host;
    private final ScrollView scroll;
    private LinearLayout headerHost;
    private LinearLayout listHost;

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

        headerHost = new LinearLayout(host);
        headerHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(headerHost);

        TextView intro = UiTheme.text(host, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A Pro is a brain, a prompt, and a "
            + "strictness, saved as one named preset. The "
            + "active Pro shapes the next new chat.");
        root.addView(withGap(intro));

        root.addView(withGap(ListRows.doorRow(host,
            R.drawable.ic_brain, "Propose a new Pro",
            v -> ProCreationActivity.open(host))));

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
        Pals.State st = Pals.load(host);
        int ladder = UiSettings.rung(host);

        // The header is rebuilt with the list because its
        // add box carries the cap state: inert when the
        // user library is full, live otherwise.
        headerHost.removeAllViews();
        headerHost.addView(ListRows.header(host, "Pros", "New Pro",
            st.user.size() < Pals.MAX_USER_PALS,
            v -> PalEditActivity.open(host, "")));

        listHost.removeAllViews();
        listHost.addView(sectionLabel("Built-in Pros"));
        for (Pals.Pal p : st.builtins) {
            listHost.addView(withGap(proRow(st, p, ladder)));
        }

        listHost.addView(sectionLabel("Your Pros: " + st.user.size()
            + " of " + Pals.MAX_USER_PALS));
        if (st.user.isEmpty()) {
            TextView none = UiTheme.text(host, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            none.setText("No Pros of your own yet. Use the "
                + "add button above to make one.");
            listHost.addView(withGap(none));
        }
        for (Pals.Pal p : st.user) {
            listHost.addView(withGap(proRow(st, p, ladder)));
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

    private View proRow(final Pals.State st, final Pals.Pal pal,
                        int ladder) {
        boolean isActive = pal.id != null && pal.id.equals(st.activeId);
        LinearLayout row = ListRows.rowShell(host);
        row.addView(ListRows.markTile(host,
            ListRows.avatarIcon(pal.avatar)));
        String meta = ListRowText.proMetaLine(
            Pals.brainSummary(host, pal), pal.toolSet,
            ListRowText.strictnessShort(pal.strictness,
                UiSettings.RUNG_NAMES));
        String note = ListRowText.strictnessNote(pal.strictness,
            pal.effectiveStrictness, ladder,
            UiSettings.RUNG_FULL_ACCESS, UiSettings.RUNG_NAMES);
        row.addView(ListRows.textColumn(host, pal.name,
            isActive ? UiTheme.badge(host, "Active") : null,
            pal.description, meta, note));
        row.addView(ListRows.overflowBox(host, pal.name + " menu",
            v -> showMenu(st, pal)));
        row.setOnClickListener(v -> startChat(pal));
        row.setOnLongClickListener(v -> {
            showMenu(st, pal);
            return true;
        });
        return row;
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
     * The row menu. Make active leads when the Pro is not
     * the active one: it is the switch the old card tap
     * carried, now that the row tap starts a chat. User
     * Pros then get Edit, Duplicate, and Delete; built-in
     * Pros get Duplicate only, because they cannot be
     * edited or deleted and the copy is a user Pro.
     */
    private void showMenu(final Pals.State st, final Pals.Pal pal) {
        boolean isActive = pal.id != null && pal.id.equals(st.activeId);
        List<String> items = new ArrayList<>();
        if (!isActive) items.add("Make active");
        if (!pal.builtin) items.add("Edit");
        items.add("Duplicate");
        if (!pal.builtin) items.add("Delete");
        final String[] labels = items.toArray(new String[0]);
        new AlertDialog.Builder(host)
            .setTitle(pal.name)
            .setItems(labels, (d, which) -> {
                String pick = labels[which];
                if ("Make active".equals(pick)) {
                    confirmSwitch(pal);
                } else if ("Edit".equals(pick)) {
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

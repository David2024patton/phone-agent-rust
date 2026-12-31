package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * The Crews destination module (0.36.134): the crews
 * list's whole surface, pulled into the static frame's
 * content socket by AppShell, and hosted standalone by
 * the thin CrewsActivity wrapper for direct callers. Its
 * view is built once and kept by the frame, so its scroll
 * position survives section switches.
 *
 * The face (0.36.137): a header with the title and a
 * compact add box, and one list row per crew in the home
 * screens' row shape (ListRows): a drawn crew mark tile,
 * the crew's name, its members in listed order, and the
 * member count. Before 0.36.137 a full-width New Crew
 * button sat over oversized cards that each carried
 * three big buttons; David called the look AI slop. No
 * behavior changed with the face.
 *
 * The behavior, unchanged (Phase 22 Step 2): tapping a
 * row opens the crew's thread on the crew chat surface.
 * The row's overflow menu carries Edit, for the crew
 * editor (name, add, remove, reorder), and Delete,
 * which deletes the crew record and its crew threads
 * and nothing else, after asking first. The header add
 * opens the editor on a fresh crew. Crews live on the
 * Assistant side, beside the Pros they are made of.
 */
public final class CrewsModule implements DestinationModule {

    private final Activity host;
    private final ScrollView scroll;
    private LinearLayout listHost;

    public CrewsModule(Activity host) {
        this.host = host;
        Core.nativeDiag("crews module built");

        scroll = new ScrollView(host);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(host);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(host, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(ListRows.header(host, "Crews", "New Crew", true,
            v -> CrewEditActivity.open(host, "")));

        TextView intro = UiTheme.text(host, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A crew is a group of Pros who talk "
            + "to each other and to you, each in its own "
            + "voice, with its own brain and prompt.");
        root.addView(withGap(intro));

        listHost = new LinearLayout(host);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(listHost));
    }

    // DestinationModule: the frame's socket contract.

    @Override public String section() { return BottomNavPolicy.CREWS; }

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
        Crews.State st = Crews.load(host);
        Pals.State pros = Pals.load(host);
        if (st.crews.isEmpty()) {
            TextView none = UiTheme.text(host, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            none.setText("No crews yet. Use the add button "
                + "above to put two or more Pros at one table.");
            listHost.addView(withGap(none));
            return;
        }
        for (Crews.Crew c : st.crews) {
            listHost.addView(withGap(crewRow(c, pros)));
        }
    }

    private View crewRow(final Crews.Crew crew, Pals.State pros) {
        LinearLayout row = ListRows.rowShell(host);
        row.addView(ListRows.markTile(host, R.drawable.ic_nodes));

        List<String> names = new ArrayList<>();
        for (String id : crew.memberIds) {
            Pals.Pal p = pros.find(id);
            names.add(p == null ? id : p.name);
        }
        row.addView(ListRows.textColumn(host, crew.name, null,
            ListRowText.memberLine(names),
            ListRowText.memberCountLine(names.size()), null));
        row.addView(ListRows.overflowBox(host, crew.name + " menu",
            v -> showMenu(crew)));
        row.setOnClickListener(v -> CrewChatActivity.open(
            host, crew.id, ""));
        row.setOnLongClickListener(v -> {
            showMenu(crew);
            return true;
        });
        return row;
    }

    /** The row menu: Edit for the crew editor, Delete
     *  behind its confirmation, the two doors the old
     *  card's buttons carried beside Open. */
    private void showMenu(final Crews.Crew crew) {
        final String[] items = {"Edit", "Delete"};
        new AlertDialog.Builder(host)
            .setTitle(crew.name)
            .setItems(items, (d, which) -> {
                if ("Edit".equals(items[which])) {
                    CrewEditActivity.open(host, crew.id);
                } else if ("Delete".equals(items[which])) {
                    confirmDelete(crew);
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void confirmDelete(final Crews.Crew crew) {
        new AlertDialog.Builder(host)
            .setTitle("Delete this crew?")
            .setMessage(crew.name + " and its crew chats will "
                + "be removed. The Pros themselves and their "
                + "own chats are not touched.")
            .setPositiveButton("Delete", (d, w) -> {
                if (Crews.delete(host, crew)) rebuild();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }
}

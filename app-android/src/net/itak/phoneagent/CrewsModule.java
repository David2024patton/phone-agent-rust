package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * The Crews destination module (0.36.134): the crews
 * list's whole surface, pulled into the static frame's
 * content socket by AppShell, and hosted standalone by
 * the thin CrewsActivity wrapper for direct callers. Its
 * view is built once and kept by the frame, so its scroll
 * position survives section switches.
 *
 * The crews list (Phase 22 Step 2): every crew, its
 * members in listed order, an Open button that opens
 * the crew's thread on the crew chat surface, an Edit
 * button for the crew editor (name, add, remove,
 * reorder), and Delete, which deletes the crew record
 * and its crew threads and nothing else. "New Crew"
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

        root.addView(BackBar.build(host, "Crews", UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(host, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A crew is a group of Pros who talk "
            + "to each other and to you, each in its own "
            + "voice, with its own brain and prompt. Pros "
            + "talk only inside their own crew.");
        root.addView(withGap(intro));

        Button newCrew = UiTheme.primaryButton(host, "New Crew");
        newCrew.setOnClickListener(v ->
            CrewEditActivity.open(host, ""));
        root.addView(withGap(newCrew));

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
            none.setText("No crews yet. Use New Crew to put "
                + "two or more Pros at one table.");
            listHost.addView(withGap(none));
            return;
        }
        for (Crews.Crew c : st.crews) {
            listHost.addView(withGap(crewCard(c, pros)));
        }
    }

    private View crewCard(final Crews.Crew crew, Pals.State pros) {
        LinearLayout card = UiTheme.rowCard(host);
        TextView name = UiTheme.text(host, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(crew.name);
        card.addView(name);

        StringBuilder members = new StringBuilder();
        for (int i = 0; i < crew.memberIds.size(); i++) {
            if (i > 0) members.append(", ");
            Pals.Pal p = pros.find(crew.memberIds.get(i));
            members.append(p == null ? crew.memberIds.get(i) : p.name);
        }
        TextView list = UiTheme.text(host, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        list.setText("Pros, in table order: " + members);
        card.addView(withGap(list));

        LinearLayout actions = new LinearLayout(host);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        Button open = UiTheme.primaryButton(host, "Open");
        open.setOnClickListener(v -> CrewChatActivity.open(
            host, crew.id, ""));
        actions.addView(open, halfWidth());
        Button edit = UiTheme.secondaryButton(host, "Edit");
        edit.setOnClickListener(v ->
            CrewEditActivity.open(host, crew.id));
        LinearLayout.LayoutParams elp = halfWidth();
        elp.leftMargin = UiTheme.dp(host, UiTheme.GAP);
        actions.addView(edit, elp);
        Button del = UiTheme.secondaryButton(host, "Delete");
        del.setOnClickListener(v -> confirmDelete(crew));
        LinearLayout.LayoutParams dlp = halfWidth();
        dlp.leftMargin = UiTheme.dp(host, UiTheme.GAP);
        actions.addView(del, dlp);
        card.addView(withGap(actions));
        return card;
    }

    private LinearLayout.LayoutParams halfWidth() {
        return new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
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

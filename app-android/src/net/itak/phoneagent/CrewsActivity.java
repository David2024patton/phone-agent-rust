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
 * The crews list (Phase 22 Step 2): every crew, its
 * members in listed order, an Open button that opens
 * the crew's thread on the crew chat surface, an Edit
 * button for the crew editor (name, add, remove,
 * reorder), and Delete, which deletes the crew record
 * and its crew threads and nothing else. "New Crew"
 * opens the editor on a fresh crew. Crews live on the
 * Assistant side, beside the Pros they are made of.
 */
public class CrewsActivity extends Activity {

    private LinearLayout listHost;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("crews opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, "Crews", UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("A crew is a group of Pros who talk "
            + "to each other and to you, each in its own "
            + "voice, with its own brain and prompt. Pros "
            + "talk only inside their own crew.");
        root.addView(withGap(intro));

        Button newCrew = UiTheme.primaryButton(this, "New Crew");
        newCrew.setOnClickListener(v ->
            CrewEditActivity.open(CrewsActivity.this, ""));
        root.addView(withGap(newCrew));

        listHost = new LinearLayout(this);
        listHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(listHost));

        // The bottom navigation bar (0.36.130) is a sibling
        // under the scroll area, never an overlay on it:
        // Crews is a stop on the bar now, so the bar stands
        // here too, marked on Crews, in the same shell
        // shape the Pros and Settings screens use.
        LinearLayout shell = new LinearLayout(this);
        shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(UiTheme.COLOR_BG);
        shell.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        shell.addView(BottomNav.attach(this,
            BottomNav.Section.CREWS).view());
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
        Crews.State st = Crews.load(this);
        Pals.State pros = Pals.load(this);
        if (st.crews.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_NOTE,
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
        LinearLayout card = UiTheme.rowCard(this);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(crew.name);
        card.addView(name);

        StringBuilder members = new StringBuilder();
        for (int i = 0; i < crew.memberIds.size(); i++) {
            if (i > 0) members.append(", ");
            Pals.Pal p = pros.find(crew.memberIds.get(i));
            members.append(p == null ? crew.memberIds.get(i) : p.name);
        }
        TextView list = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        list.setText("Pros, in table order: " + members);
        card.addView(withGap(list));

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        Button open = UiTheme.primaryButton(this, "Open");
        open.setOnClickListener(v -> CrewChatActivity.open(
            CrewsActivity.this, crew.id, ""));
        actions.addView(open, halfWidth());
        Button edit = UiTheme.secondaryButton(this, "Edit");
        edit.setOnClickListener(v ->
            CrewEditActivity.open(CrewsActivity.this, crew.id));
        LinearLayout.LayoutParams elp = halfWidth();
        elp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        actions.addView(edit, elp);
        Button del = UiTheme.secondaryButton(this, "Delete");
        del.setOnClickListener(v -> confirmDelete(crew));
        LinearLayout.LayoutParams dlp = halfWidth();
        dlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        actions.addView(del, dlp);
        card.addView(withGap(actions));
        return card;
    }

    private LinearLayout.LayoutParams halfWidth() {
        return new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
    }

    private void confirmDelete(final Crews.Crew crew) {
        new AlertDialog.Builder(this)
            .setTitle("Delete this crew?")
            .setMessage(crew.name + " and its crew chats will "
                + "be removed. The Pros themselves and their "
                + "own chats are not touched.")
            .setPositiveButton("Delete", (d, w) -> {
                if (Crews.delete(this, crew)) rebuild();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /** Kept for callers that open the list by intent. */
    public static void open(android.content.Context ctx) {
        ctx.startActivity(new Intent(ctx, CrewsActivity.class));
    }
}

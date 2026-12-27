package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * The crew editor (Phase 22 Step 2): name the crew, add
 * Pros, remove Pros, reorder them. The listed order is
 * the table order the exchange uses for unaddressed
 * turns. Membership is not editing: saving here changes
 * the crew record only and never opens, copies, or
 * alters a Pro. A crew holds two or more Pros; a save
 * below that is refused in a plain popup, and the core
 * enforces the same rule in the store.
 */
public class CrewEditActivity extends Activity {

    public static final String EXTRA_CREW_ID = "crew_id";

    private EditText nameField;
    private LinearLayout membersHost;
    private LinearLayout addHost;
    private String crewId = "";
    private long createdMs = 0L;
    private final List<String> memberIds = new ArrayList<>();
    private Pals.State pros;

    public static void open(android.content.Context ctx, String crewId) {
        Intent i = new Intent(ctx, CrewEditActivity.class);
        i.putExtra(EXTRA_CREW_ID, crewId == null ? "" : crewId);
        ctx.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        crewId = getIntent() == null ? ""
            : getIntent().getStringExtra(EXTRA_CREW_ID);
        if (crewId == null) crewId = "";
        pros = Pals.load(this);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this,
            crewId.isEmpty() ? "New Crew" : "Edit Crew",
            UiTheme.COLOR_TEXT));

        TextView nameLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        nameLabel.setText("Crew name");
        root.addView(withGap(nameLabel));
        nameField = new EditText(this);
        nameField.setSingleLine(true);
        root.addView(withGap(nameField));

        TextView membersLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        membersLabel.setText("Pros at the table, in order");
        root.addView(withGap(membersLabel));
        membersHost = new LinearLayout(this);
        membersHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(membersHost));

        TextView addLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        addLabel.setText("Add a Pro");
        root.addView(withGap(addLabel));
        addHost = new LinearLayout(this);
        addHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(addHost));

        Button save = UiTheme.primaryButton(this, "Save Crew");
        save.setOnClickListener(v -> save());
        root.addView(withGap(save));

        if (!crewId.isEmpty()) {
            Crews.Crew existing = Crews.load(this).find(crewId);
            if (existing != null) {
                nameField.setText(existing.name);
                createdMs = existing.createdMs;
                memberIds.addAll(existing.memberIds);
            }
        }
        setContentView(scroll);
        rebuildLists();
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private String proName(String id) {
        Pals.Pal p = pros == null ? null : pros.find(id);
        return p == null ? id : p.name;
    }

    private void rebuildLists() {
        membersHost.removeAllViews();
        if (memberIds.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            none.setText("No Pros at the table yet. Add at "
                + "least two below.");
            membersHost.addView(withGap(none));
        }
        for (int i = 0; i < memberIds.size(); i++) {
            final int idx = i;
            final String id = memberIds.get(i);
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            name.setText((i + 1) + ". " + proName(id));
            name.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            row.addView(name);
            Button up = UiTheme.secondaryButton(this, "Up");
            up.setEnabled(idx > 0);
            up.setOnClickListener(v -> {
                memberIds.remove(idx);
                memberIds.add(idx - 1, id);
                rebuildLists();
            });
            row.addView(up);
            Button down = UiTheme.secondaryButton(this, "Down");
            down.setEnabled(idx < memberIds.size() - 1);
            down.setOnClickListener(v -> {
                memberIds.remove(idx);
                memberIds.add(idx + 1, id);
                rebuildLists();
            });
            row.addView(down);
            Button remove = UiTheme.secondaryButton(this, "Remove");
            remove.setOnClickListener(v -> {
                memberIds.remove(idx);
                rebuildLists();
            });
            row.addView(remove);
            membersHost.addView(withGap(row));
        }

        addHost.removeAllViews();
        if (pros != null) {
            for (Pals.Pal p : pros.all()) {
                if (memberIds.contains(p.id)) continue;
                Button add = UiTheme.secondaryButton(this,
                    "Add " + p.name);
                final String id = p.id;
                add.setOnClickListener(v -> {
                    memberIds.add(id);
                    rebuildLists();
                });
                addHost.addView(withGap(add));
            }
        }
    }

    private void refuse(String message) {
        new AlertDialog.Builder(this)
            .setTitle("The crew was not saved")
            .setMessage(message)
            .setPositiveButton("OK", null)
            .show();
    }

    private void save() {
        String name = nameField.getText() == null
            ? "" : nameField.getText().toString().trim();
        if (name.isEmpty()) {
            refuse("Give the crew a name first.");
            return;
        }
        if (memberIds.size() < 2) {
            refuse("A crew holds two or more Pros. Add "
                + "another Pro before saving.");
            return;
        }
        boolean ok;
        if (crewId.isEmpty()) {
            Crews.Crew made = Crews.create(this, name,
                new ArrayList<>(memberIds));
            ok = made != null;
            if (made != null) crewId = made.id;
        } else {
            Crews.Crew c = new Crews.Crew();
            c.id = crewId;
            c.name = name;
            c.memberIds.addAll(memberIds);
            c.createdMs = createdMs;
            ok = Crews.update(this, c);
        }
        if (!ok) {
            refuse("The core refused this crew. The reason "
                + "is in the diagnostic log.");
            return;
        }
        finish();
    }
}

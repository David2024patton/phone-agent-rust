package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.View;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.UUID;

/**
 * The Pro creation proposal surface (Phase 22 addenda two
 * and three): the creation skill's front door in the shell.
 *
 * One Pro proposes a new specialist Pro. The form carries
 * the draft (name, specialty, persona, instructions,
 * Examples, Thinking habits, starters, strictness), the
 * research findings the specialty research produced, the
 * crew that wants the new Pro, and two marks of honesty:
 * whether the proposing Pro carries the Web capability
 * (no Web capability means the proposal is marked
 * unresearched, per the basis rule) and whether David
 * asked for this Pro by his own word (his word is
 * approval enough in either mode).
 *
 * Proposing runs the proposal through the core creation
 * module. Under pro_creation_mode ask, a held proposal
 * shows its research basis and then opens in the Pro
 * editor prefilled, so the tap is review and edit.
 * A refusal shows in a plain popup, with the core's own
 * wording: an empty Examples section is refused with the
 * Examples wording and nothing is written. A created Pro
 * shows its creation note, basis included, and the Pro
 * is in the Pro list when this screen is left.
 */
public class ProCreationActivity extends Activity {

    private EditText nameInput;
    private EditText descriptionInput;
    private EditText personaInput;
    private EditText promptInput;
    private EditText examplesInput;
    private EditText habitsInput;
    private EditText startersInput;
    private EditText findingsInput;
    private EditText crewInput;
    private CheckBox webBox;
    private CheckBox davidWordBox;
    private Button strictnessButton;
    private int strictness = UiSettings.RUNG_CONFIRM_RISKY;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("pro creation opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, "Propose a new Pro",
            UiTheme.COLOR_TEXT));

        TextView intro = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        intro.setText("The creation skill researches the "
            + "specialty first, then drafts the Pro from what "
            + "the research finds. Examples are required: a "
            + "proposal with no worked examples is refused. "
            + "Under the ask setting the proposal is held as "
            + "a prefilled editor draft for review.");
        root.addView(withGap(intro));

        nameInput = addField(root, "Name", "The new Pro's name");
        descriptionInput = addField(root, "Specialty",
            "What this Pro is for, in plain words");
        personaInput = addArea(root, "Persona",
            "How the Pro talks and comes across");
        promptInput = addArea(root, "Instructions",
            "What the Pro is for and what it does");
        examplesInput = addArea(root, "Examples",
            "Worked examples of good work in the specialty");
        habitsInput = addArea(root, "Thinking habits",
            "What it checks first, what it distrusts, when it asks");
        startersInput = addArea(root, "Starters",
            "One conversation starter per line, four at most");
        findingsInput = addArea(root, "Research findings",
            "What the specialty research found, and which "
                + "findings shaped the draft");
        crewInput = addField(root, "Wanted by crew",
            "The crew that wants this Pro, if any");

        webBox = new CheckBox(this);
        webBox.setText("The proposing Pro has the Web capability");
        webBox.setTextColor(UiTheme.COLOR_TEXT);
        webBox.setChecked(true);
        root.addView(withGap(webBox));

        davidWordBox = new CheckBox(this);
        davidWordBox.setText("David asked for this Pro by his own word");
        davidWordBox.setTextColor(UiTheme.COLOR_TEXT);
        root.addView(withGap(davidWordBox));

        strictnessButton = UiTheme.secondaryButton(this,
            "Strictness: " + UiSettings.RUNG_NAMES[strictness]);
        strictnessButton.setOnClickListener(v -> {
            strictness = (strictness + 1) % UiSettings.RUNG_NAMES.length;
            strictnessButton.setText(
                "Strictness: " + UiSettings.RUNG_NAMES[strictness]);
        });
        root.addView(withGap(strictnessButton));

        Button propose = UiTheme.primaryButton(this, "Propose this Pro");
        propose.setOnClickListener(v -> propose());
        root.addView(withGap(propose));

        setContentView(scroll);
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private EditText addField(LinearLayout root, String label,
                              String hint) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        root.addView(withGap(t));
        EditText input = field(hint, true);
        root.addView(withGap(input));
        return input;
    }

    private EditText addArea(LinearLayout root, String label,
                             String hint) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        root.addView(withGap(t));
        EditText input = field(hint, false);
        root.addView(withGap(input));
        return input;
    }

    private EditText field(String hint, boolean singleLine) {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(hint);
        input.setSingleLine(singleLine);
        input.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        return input;
    }

    private String textOf(EditText input) {
        return input.getText() == null ? "" : input.getText().toString();
    }

    private void propose() {
        // The proposing Pro: the active Pro when there is
        // one, otherwise a plain creator carrying only the
        // capabilities the form states. Its Web capability
        // is what the basis rule reads.
        Pals.Pal creator = Pals.active(this);
        if (creator == null) {
            creator = new Pals.Pal();
            creator.id = "creator";
            creator.name = "Proposing Pro";
        }
        creator.capabilities.clear();
        if (webBox.isChecked()) creator.capabilities.add("web");
        creator.capabilities.add("images");

        Pals.Pal draft = new Pals.Pal();
        draft.id = Pals.USER_ID_PREFIX + "-created-"
            + UUID.randomUUID().toString().replace("-", "");
        draft.name = textOf(nameInput).trim();
        draft.description = textOf(descriptionInput).trim();
        draft.persona = textOf(personaInput);
        draft.systemPrompt = textOf(promptInput);
        draft.examples = textOf(examplesInput);
        draft.thinkingHabits = textOf(habitsInput);
        draft.toolSet = Pals.TOOL_SET_NONE;
        draft.strictness = strictness;
        for (String line : textOf(startersInput).split("\n")) {
            String starter = line.trim();
            if (!starter.isEmpty()) draft.starters.add(starter);
        }

        ProCreation.Outcome out = ProCreation.propose(
            creator, draft, textOf(findingsInput),
            textOf(crewInput).trim(), davidWordBox.isChecked());
        Core.nativeDiag("pro creation: outcome " + out.outcome);
        if ("held".equals(out.outcome)) {
            showHeld(out);
        } else if ("created".equals(out.outcome)) {
            new AlertDialog.Builder(this)
                .setTitle("Pro created")
                .setMessage(out.note)
                .setPositiveButton("OK", (d, w) -> finish())
                .show();
        } else {
            new AlertDialog.Builder(this)
                .setTitle("Proposal refused")
                .setMessage(out.reason == null || out.reason.isEmpty()
                    ? "The proposal was refused. Nothing was written."
                    : out.reason)
                .setPositiveButton("OK", null)
                .show();
        }
    }

    /** A held proposal: show the research basis first,
     *  then open the prefilled editor draft. Saving in
     *  the editor creates the Pro; backing out drops the
     *  proposal. */
    private void showHeld(final ProCreation.Outcome out) {
        String message = "Research basis: " + out.basis
            + "\n\nStrictness: "
            + UiSettings.RUNG_NAMES[clampRung(
                out.draft == null ? 0 : out.draft.strictness)]
            + "\n\nThe proposal opens in the Pro editor "
            + "prefilled. Saving creates the Pro; backing "
            + "out drops the proposal.";
        new AlertDialog.Builder(this)
            .setTitle("Proposal held for your review")
            .setMessage(message)
            .setPositiveButton("Review in editor", (d, w) -> {
                if (out.draft != null) {
                    PalEditActivity.openDraft(
                        ProCreationActivity.this, out.draft);
                }
            })
            .setNegativeButton("Discard", null)
            .show();
    }

    private static int clampRung(int rung) {
        if (rung < 0) return 0;
        if (rung >= UiSettings.RUNG_NAMES.length) {
            return UiSettings.RUNG_NAMES.length - 1;
        }
        return rung;
    }

    public static void open(android.content.Context ctx) {
        ctx.startActivity(
            new android.content.Intent(ctx, ProCreationActivity.class));
    }
}

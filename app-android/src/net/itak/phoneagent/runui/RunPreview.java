package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.UiTheme;

/**
 * The shape preview SlotActivity appends under the phase note
 * for the run owning phases (5, 6, and 7): the four run
 * primitives from drift 06, built with the example content of
 * the reference hello.py run (captures 31 to 33).
 *
 * This is a design preview, not a working feature. The heading
 * and note say so on screen, the approval buttons are not
 * wired, and nothing here runs, approves, or verifies anything.
 */
public final class RunPreview {
    private RunPreview() {}

    public static final String PHASE_AGENT_LOOP = "Phase 5";
    public static final String PHASE_TOOLS = "Phase 6";
    public static final String PHASE_APPROVALS = "Phase 7";

    public static final String HEADING = "Shape preview";
    public static final String NOTE =
        "Design preview only. These are the run shapes this phase "
        + "will use, shown with example content. Nothing here runs, "
        + "approves, or checks anything yet.";

    // Example content: the hello.py run from captures 31 to 33.
    public static final String EXAMPLE_FILE_BODY = "Creating hello.py\u2026";
    public static final int EXAMPLE_DIFF_LINE = 1;
    public static final String EXAMPLE_ADDED_LINE = "print(\"Hello, World!\")";
    public static final long EXAMPLE_THOUGHTS_SECONDS = 1;
    public static final long EXAMPLE_THOUGHTS_TOKENS = 148;
    public static final long EXAMPLE_WORK_SECONDS = 53;
    public static final int EXAMPLE_WORK_DONE = 2;
    public static final int EXAMPLE_WORK_TOTAL = 2;
    public static final String EXAMPLE_VERIFY_STATE = "Checks not run";

    /** True only for the phases that own the run shapes. */
    public static boolean isRunPhase(String phase) {
        return PHASE_AGENT_LOOP.equals(phase)
            || PHASE_TOOLS.equals(phase)
            || PHASE_APPROVALS.equals(phase);
    }

    public static View build(Context ctx) {
        LinearLayout section = new LinearLayout(ctx);
        section.setOrientation(LinearLayout.VERTICAL);

        TextView heading = UiTheme.text(ctx, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        heading.setText(HEADING);
        section.addView(heading);

        TextView note = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        note.setText(NOTE);
        note.setLineSpacing(0, 1.3f);
        LinearLayout.LayoutParams nlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        nlp.topMargin = UiTheme.dp(ctx, UiTheme.GAP);
        note.setLayoutParams(nlp);
        section.addView(note);

        section.addView(below(ctx, ApprovalCard.buildFile(ctx,
            EXAMPLE_FILE_BODY, EXAMPLE_DIFF_LINE, EXAMPLE_ADDED_LINE)));
        section.addView(below(ctx, ThoughtsRow.build(ctx,
            EXAMPLE_THOUGHTS_SECONDS, EXAMPLE_THOUGHTS_TOKENS, true)));
        section.addView(below(ctx, WorkSummaryCard.build(ctx,
            EXAMPLE_WORK_SECONDS, EXAMPLE_WORK_DONE, EXAMPLE_WORK_TOTAL)));
        section.addView(below(ctx, VerificationCard.build(ctx,
            EXAMPLE_VERIFY_STATE)));
        return section;
    }

    private static View below(Context ctx, View v) {
        v.setLayoutParams(RunUi.belowGap(ctx));
        return v;
    }
}

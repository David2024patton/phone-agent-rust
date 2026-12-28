package net.itak.phoneagent.runui;

import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.R;
import net.itak.phoneagent.UiTheme;

/**
 * The approval card shape (drift 06 entries 1 to 4): a grey
 * rounded in-flow card, shield glyph in a tinted blob at top
 * left, bold title, a progressive body line, a white inset
 * preview box, and a right aligned button row. The preview box
 * has two shapes: a diff preview for a file change and a plain
 * monospace preview for a command run. The middle button label
 * is scope dependent: LABEL_ALWAYS for the file shape,
 * LABEL_THIS_RUN for the command shape.
 *
 * Shape primitive only. The buttons carry no click listeners
 * and approve or deny nothing; the real approval behavior is
 * Phase 7.
 */
public final class ApprovalCard {
    private ApprovalCard() {}

    public static final String TITLE = "Approve this action?";
    public static final String LABEL_DENY = "Deny";
    public static final String LABEL_ALWAYS = "Always";
    public static final String LABEL_THIS_RUN = "This run";
    public static final String LABEL_ALLOW = "Allow";
    public static final String DIFF_MARK_ADDED = "+";

    /** File change shape: diff preview, middle button Always. */
    public static View buildFile(Context ctx, String body, int lineNumber,
                                 String addedLine) {
        return build(ctx, body, LABEL_ALWAYS,
            diffPreview(ctx, lineNumber, addedLine));
    }

    /** Command run shape: plain monospace preview, middle This run. */
    public static View buildCommand(Context ctx, String body, String command) {
        return build(ctx, body, LABEL_THIS_RUN, commandPreview(ctx, command));
    }

    private static View build(Context ctx, String body, String middleLabel,
                              View preview) {
        LinearLayout card = RunUi.card(ctx);

        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(RunUi.circle(ctx, RunUi.COLOR_BLOB_BG,
            UiTheme.iconView(ctx, R.drawable.ic_shield, RunUi.GLYPH_DP,
                RunUi.COLOR_BLOB_GLYPH)));
        TextView title = UiTheme.text(ctx, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        title.setLayoutParams(tlp);
        header.addView(title);
        card.addView(header);

        TextView bodyView = UiTheme.text(ctx, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        bodyView.setText(body);
        bodyView.setLayoutParams(RunUi.belowGap(ctx));
        card.addView(bodyView);

        preview.setLayoutParams(RunUi.belowGap(ctx));
        card.addView(preview);

        card.addView(buttonRow(ctx, middleLabel));
        return card;
    }

    private static View diffPreview(Context ctx, int lineNumber,
                                    String addedLine) {
        LinearLayout box = previewBox(ctx);
        LinearLayout line = new LinearLayout(ctx);
        line.setOrientation(LinearLayout.HORIZONTAL);
        line.setGravity(Gravity.CENTER_VERTICAL);
        line.setBackground(UiTheme.rounded(ctx, RunUi.COLOR_DIFF_BG,
            RunUi.DIFF_RADIUS_DP));
        int hp = UiTheme.dp(ctx, RunUi.DIFF_PAD_H_DP);
        int vp = UiTheme.dp(ctx, RunUi.DIFF_PAD_V_DP);
        line.setPadding(hp, vp, hp, vp);

        line.addView(previewText(ctx, String.valueOf(lineNumber),
            RunUi.COLOR_PREVIEW_MUTED, false));
        TextView mark = previewText(ctx, DIFF_MARK_ADDED,
            RunUi.COLOR_DIFF_MARK, true);
        LinearLayout.LayoutParams mlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        mlp.leftMargin = UiTheme.dp(ctx, RunUi.DIFF_CELL_GAP_DP);
        mark.setLayoutParams(mlp);
        line.addView(mark);
        TextView code = previewText(ctx, addedLine,
            RunUi.COLOR_PREVIEW_TEXT, false);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.leftMargin = UiTheme.dp(ctx, RunUi.DIFF_CELL_GAP_DP);
        code.setLayoutParams(clp);
        line.addView(code);

        box.addView(line);
        return box;
    }

    private static View commandPreview(Context ctx, String command) {
        LinearLayout box = previewBox(ctx);
        box.addView(previewText(ctx, command, RunUi.COLOR_PREVIEW_TEXT, false));
        return box;
    }

    private static LinearLayout previewBox(Context ctx) {
        LinearLayout box = new LinearLayout(ctx);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackground(UiTheme.rounded(ctx, RunUi.COLOR_PREVIEW_BG,
            RunUi.PREVIEW_RADIUS_DP));
        int p = UiTheme.dp(ctx, RunUi.PREVIEW_PAD_DP);
        box.setPadding(p, p, p, p);
        return box;
    }

    private static TextView previewText(Context ctx, String value, int color,
                                        boolean bold) {
        TextView t = UiTheme.text(ctx, UiTheme.TEXT_NOTE, color, bold);
        t.setText(value);
        t.setTypeface(Typeface.MONOSPACE, bold ? Typeface.BOLD : Typeface.NORMAL);
        return t;
    }

    private static View buttonRow(Context ctx, String middleLabel) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.RIGHT | Gravity.CENTER_VERTICAL);
        row.setLayoutParams(RunUi.belowGap(ctx));

        // Deny is plain text only, no pill, per the reference
        // hierarchy. No button in this row is wired to anything.
        TextView deny = UiTheme.text(ctx, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, false);
        deny.setText(LABEL_DENY);
        int dp = UiTheme.dp(ctx, RunUi.BTN_PAD_H_DP);
        int dv = UiTheme.dp(ctx, RunUi.BTN_PAD_V_DP);
        deny.setPadding(dp, dv, dp, dv);
        row.addView(deny);

        TextView middle = RunUi.pillLabel(ctx, middleLabel,
            RunUi.COLOR_PILL_LIGHT_BG, RunUi.COLOR_PILL_LIGHT_TEXT, false);
        LinearLayout.LayoutParams mlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        mlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        middle.setLayoutParams(mlp);
        row.addView(middle);

        TextView allow = RunUi.pillLabel(ctx, LABEL_ALLOW,
            RunUi.COLOR_ALLOW_BG, UiTheme.COLOR_ON_ACCENT, true);
        LinearLayout.LayoutParams alp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        alp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        allow.setLayoutParams(alp);
        row.addView(allow);

        return row;
    }
}

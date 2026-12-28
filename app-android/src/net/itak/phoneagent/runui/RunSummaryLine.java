package net.itak.phoneagent.runui;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import net.itak.phoneagent.R;
import net.itak.phoneagent.UiTheme;

/**
 * The compact run summary: one slim muted line under a reply,
 * a small green check and "Worked for 7s", plus the step count
 * only when the run had more than one step, plus the
 * verification state only when it says something (a run whose
 * checks were not run adds nothing). It replaces the two tall
 * Work summary and Verification cards, which took half the
 * screen and showed nothing that was not on this line.
 */
public final class RunSummaryLine {
    private RunSummaryLine() {}

    private static final int CHECK_DP = 14;
    private static final String SEP = " \u00B7 ";

    /** True when a verification string carries real information. */
    static boolean meaningful(String verification) {
        if (verification == null) return false;
        String v = verification.trim();
        if (v.isEmpty()) return false;
        return !v.equalsIgnoreCase("Checks not run");
    }

    public static View build(Context ctx, long seconds, int done,
                             int total, String verification) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setLayoutParams(RunUi.belowGap(ctx));
        int pad = UiTheme.dp(ctx, 6);
        row.setPadding(0, pad, 0, pad);

        View check = UiTheme.iconView(ctx, R.drawable.ic_check, CHECK_DP,
            RunUi.COLOR_SEG_DONE);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            UiTheme.dp(ctx, CHECK_DP), UiTheme.dp(ctx, CHECK_DP));
        clp.rightMargin = UiTheme.dp(ctx, 6);
        check.setLayoutParams(clp);
        row.addView(check);

        StringBuilder sb = new StringBuilder("Worked for ")
            .append(seconds).append("s");
        if (total > 1) {
            sb.append(SEP).append(done).append("/").append(total)
              .append(" steps");
        }
        if (meaningful(verification)) {
            sb.append(SEP).append(verification.trim());
        }
        TextView line = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        line.setText(sb.toString());
        row.addView(line);
        return row;
    }
}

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
 * The live write card (0.36.144): while a write-family
 * tool call's arguments are still streaming in, the card
 * shows the file being written, how many completed lines
 * have arrived, and the tail of those lines in monospace.
 * The facts come from WritePreview's reading of the
 * partial arguments; the card is replaced in place as the
 * draft grows and removed when the call settles into its
 * tool card. Information only: no animation dressing.
 */
public final class WriteCard {
    private WriteCard() {}

    /** One live card for one draft, rebuilt on each update. */
    public static View build(Context ctx, WritePreview.Draft draft) {
        LinearLayout card = RunUi.card(ctx);

        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(RunUi.circle(ctx, RunUi.COLOR_CIRCLE_BLUE_BG,
            UiTheme.iconView(ctx, R.drawable.ic_code, RunUi.GLYPH_DP,
                UiTheme.COLOR_ON_ACCENT)));

        TextView titleView = UiTheme.text(ctx, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        titleView.setText("Writing");
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        tlp.leftMargin = UiTheme.dp(ctx, UiTheme.GAP);
        titleView.setLayoutParams(tlp);
        header.addView(titleView);
        card.addView(header);

        TextView pathView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        pathView.setText(draft.pathLabel());
        pathView.setLayoutParams(RunUi.belowGap(ctx));
        card.addView(pathView);

        TextView countView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        countView.setText(draft.limited
            ? "Writing line " + draft.lines + "+"
            : "Writing line " + draft.lines);
        countView.setLayoutParams(RunUi.belowGap(ctx));
        card.addView(countView);

        if (draft.tail.length > 0) {
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < draft.tail.length; i++) {
                if (i > 0) sb.append('\n');
                sb.append(draft.tail[i]);
            }
            TextView tailView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, false);
            tailView.setTypeface(Typeface.MONOSPACE);
            tailView.setText(sb.toString());
            tailView.setLayoutParams(RunUi.belowGap(ctx));
            card.addView(tailView);
        }
        card.setContentDescription("Writing " + draft.pathLabel());
        return card;
    }
}

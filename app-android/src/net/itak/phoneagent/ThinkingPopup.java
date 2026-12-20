package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The thinking pill's popup: a floating card anchored top-left
 * under the header (drift 07 entry D1). The local model manages
 * its own effort and its thinking is filtered from view, so the
 * body says exactly that; the level rows are entries for the
 * controls that arrive with the provider system in Phase 1, and
 * the switch row hands back to the host.
 */
public final class ThinkingPopup {
    private ThinkingPopup() {}

    public interface Host {
        void onSwitchModel();
    }

    public static void show(final Activity act, final Host host) {
        LinearLayout content = new LinearLayout(act);
        content.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_CARD);
        content.setPadding(pad, pad, pad, pad);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Thinking level");
        content.addView(title);

        TextView body = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        body.setText("This model manages its own effort. Its thinking is "
            + "filtered from view; only the answer is shown.");
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        blp.bottomMargin = UiTheme.dp(act, UiTheme.GAP);
        body.setLayoutParams(blp);
        content.addView(body);

        content.addView(divider(act));

        final Dialog[] box = new Dialog[1];
        View.OnClickListener levelSlot = v -> {
            if (box[0] != null) box[0].dismiss();
            SlotActivity.open(act, "Thinking levels", "Phase 1",
                "Custom thinking levels arrive with the provider system in Phase 1, where models report their levels.");
        };
        content.addView(row(act, R.drawable.ic_plan, UiTheme.COLOR_TEXT,
            "Customize thinking", levelSlot));
        content.addView(row(act, R.drawable.ic_plus, UiTheme.COLOR_ACCENT,
            "Add thinking level", levelSlot));
        content.addView(row(act, R.drawable.ic_swap, UiTheme.COLOR_ACCENT,
            "Switch model\u2026", v -> {
            if (box[0] != null) box[0].dismiss();
            if (host != null) host.onSwitchModel();
        }));

        box[0] = SheetUi.topLeftCard(act, content);
    }

    private static View divider(Activity act) {
        View line = new View(act);
        line.setBackgroundColor(UiTheme.COLOR_EDGE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(act, 1));
        line.setLayoutParams(lp);
        return line;
    }

    private static View row(Activity act, int iconRes, int iconTint,
                            String label, View.OnClickListener click) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, UiTheme.dp(act, UiTheme.ROW_PAD_V),
            0, UiTheme.dp(act, UiTheme.ROW_PAD_V));
        row.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        android.widget.ImageView icon = UiTheme.iconView(act, iconRes,
            UiTheme.ICON_GLYPH, iconTint);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH),
            UiTheme.dp(act, UiTheme.ICON_GLYPH));
        ilp.rightMargin = UiTheme.dp(act, UiTheme.GAP);
        icon.setLayoutParams(ilp);
        row.addView(icon);
        TextView t = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        t.setText(label);
        row.addView(t);
        if (click != null) row.setOnClickListener(click);
        return row;
    }
}

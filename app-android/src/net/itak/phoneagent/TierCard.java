package net.itak.phoneagent;

import android.content.Context;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * One model tier card for the onboarding model pick: a drawn icon
 * in a white rounded tile, the tier name with a Recommended pill
 * badge when the core recommends it, the one-line description, the
 * plain typing-speed line, and the size with the device fit
 * verdict. While a download runs, the
 * card carries the progress percent itself and takes the accent
 * outline. The fit verdicts and the recommended flag come from
 * the Rust core through ModelEntry; this class only renders them
 * and owns the display labels for the verdicts.
 */
public class TierCard {
    private final Context ctx;
    private final ModelEntry entry;
    private final LinearLayout root;
    private final TextView percent;

    /** Display label for a Rust fit verdict. */
    public static String fitLabel(ModelEntry e) {
        if ("comfort".equals(e.fit)) return "Fits this phone well";
        if ("tight".equals(e.fit)) return "Tight on this phone, may run slow";
        return "Too big for this phone";
    }

    /** A tier the phone cannot run is shown dimmed and untappable. */
    public static boolean fits(ModelEntry e) {
        return !"toobig".equals(e.fit);
    }

    public TierCard(Context ctx, ModelEntry entry, int iconRes) {
        this.ctx = ctx;
        this.entry = entry;

        root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.HORIZONTAL);
        root.setGravity(android.view.Gravity.CENTER_VERTICAL);
        int pad = UiTheme.dp(ctx, UiTheme.PAD_CARD);
        root.setPadding(pad, pad, pad, pad);
        root.setBackground(UiTheme.roundedEdge(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, entry.recommended));
        LinearLayout.LayoutParams rootLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rootLp.setMargins(0, UiTheme.dp(ctx, 6), 0, UiTheme.dp(ctx, 6));
        root.setLayoutParams(rootLp);

        ImageView icon = new ImageView(ctx);
        icon.setImageResource(iconRes);
        int tile = UiTheme.dp(ctx, UiTheme.TILE_ICON);
        LinearLayout.LayoutParams iconLp = new LinearLayout.LayoutParams(tile, tile);
        iconLp.setMargins(0, 0, UiTheme.dp(ctx, 12), 0);
        icon.setLayoutParams(iconLp);
        root.addView(icon);

        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        LinearLayout titleRow = new LinearLayout(ctx);
        titleRow.setOrientation(LinearLayout.HORIZONTAL);
        titleRow.setGravity(android.view.Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(ctx, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        title.setText(entry.title);
        titleRow.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        if (entry.recommended) {
            titleRow.addView(UiTheme.badge(ctx, "Recommended"));
        }
        percent = UiTheme.text(ctx, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        percent.setVisibility(View.GONE);
        LinearLayout.LayoutParams pctLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        pctLp.setMargins(UiTheme.dp(ctx, 8), 0, 0, 0);
        percent.setLayoutParams(pctLp);
        titleRow.addView(percent);
        col.addView(titleRow);

        TextView blurb = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        blurb.setText(entry.blurb);
        col.addView(blurb);

        TextView speed = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_TEXT, false);
        speed.setText(entry.speedLine);
        col.addView(speed);

        TextView sizeFit = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            entry.recommended ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED, false);
        sizeFit.setText(entry.sizeText + "  -  " + fitLabel(entry));
        col.addView(sizeFit);

        root.addView(col);

        if (!fits(entry)) root.setAlpha(0.45f);
    }

    public View view() {
        return root;
    }

    public ModelEntry entry() {
        return entry;
    }

    /** Download starting: accent outline, percent showing at 0. */
    public void setDownloading() {
        root.setBackground(UiTheme.roundedEdge(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, true));
        percent.setText("0%");
        percent.setVisibility(View.VISIBLE);
    }

    public void setPercent(int pct) {
        percent.setText(pct + "%");
        percent.setVisibility(View.VISIBLE);
    }

    /** Download stopped: the card says so; the page carries why. */
    public void setStopped() {
        percent.setText("Stopped");
        percent.setVisibility(View.VISIBLE);
    }
}

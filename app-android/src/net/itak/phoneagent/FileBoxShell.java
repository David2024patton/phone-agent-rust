package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;

/**
 * The shared shell of the file boxes (0.36.139): the
 * card, the header row (kind mark, name, a facts line),
 * and the doors row (Open and Share pills) that the
 * picture, PDF, sheet, and generic file boxes are all
 * built on, so the family shares one shape and each
 * box class only adds its own preview. One engine per
 * job: the doors live in FileDoors, the shell here,
 * the previews in the box classes.
 */
public final class FileBoxShell {
    private FileBoxShell() {}

    static final int PAD_DP = 12;
    static final int MARK_BOX_DP = 40;
    static final int MARK_GLYPH_DP = 20;
    static final int BODY_GAP_DP = 8;
    static final int PILL_PAD_H_DP = 12;
    static final int PILL_PAD_V_DP = 6;
    static final int PILL_GAP_DP = 8;

    /** The card every file box sits in. */
    public static LinearLayout card(Context ctx) {
        LinearLayout root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(UiTheme.roundedEdge(ctx,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_CARD, false));
        int pad = UiTheme.dp(ctx, PAD_DP);
        root.setPadding(pad, pad, pad, pad);
        return root;
    }

    /** The header row: a kind mark tile, then the name
     *  over a facts line. Returns the name view so the
     *  caller (and find-in-chat) can read it. */
    public static TextView header(Context ctx,
            LinearLayout root, int iconRes, String name,
            String facts) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout mark = new LinearLayout(ctx);
        mark.setGravity(Gravity.CENTER);
        mark.setBackground(UiTheme.rounded(ctx,
            UiTheme.COLOR_BADGE_BG, UiTheme.LIST_MARK_RADIUS));
        int ms = UiTheme.dp(ctx, MARK_BOX_DP);
        mark.setLayoutParams(
            new LinearLayout.LayoutParams(ms, ms));
        mark.addView(UiTheme.iconView(ctx, iconRes,
            MARK_GLYPH_DP, UiTheme.COLOR_BADGE_TEXT));
        row.addView(mark);

        LinearLayout words = new LinearLayout(ctx);
        words.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams wlp =
            new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        wlp.leftMargin = UiTheme.dp(ctx, BODY_GAP_DP);
        words.setLayoutParams(wlp);
        TextView nameView = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, true);
        nameView.setText(name == null ? "" : name);
        nameView.setSingleLine(true);
        nameView.setEllipsize(
            android.text.TextUtils.TruncateAt.END);
        words.addView(nameView);
        TextView factsView = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        factsView.setText(facts == null ? "" : facts);
        factsView.setSingleLine(true);
        factsView.setEllipsize(
            android.text.TextUtils.TruncateAt.END);
        words.addView(factsView);
        row.addView(words);
        root.addView(row);
        return nameView;
    }

    /** The doors row under a preview: Open hands the
     *  file to its system viewer, Share to the share
     *  sheet, both through FileDoors. */
    public static void doors(Context ctx, LinearLayout root,
            final File file) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams rlp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = UiTheme.dp(ctx, BODY_GAP_DP);
        row.setLayoutParams(rlp);
        row.addView(pill(ctx, "Open",
            v -> FileDoors.open(ctx, file)));
        row.addView(pill(ctx, "Share",
            v -> FileDoors.share(ctx, file)));
        root.addView(row);
    }

    /** One tappable text pill of the doors row. */
    public static TextView pill(Context ctx, String label,
            View.OnClickListener click) {
        TextView b = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_TEXT, false);
        b.setText(label);
        b.setBackground(UiTheme.pill(ctx,
            UiTheme.COLOR_SEG_SELECTED));
        b.setPadding(UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP),
            UiTheme.dp(ctx, PILL_PAD_H_DP),
            UiTheme.dp(ctx, PILL_PAD_V_DP));
        LinearLayout.LayoutParams lp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.rightMargin = UiTheme.dp(ctx, PILL_GAP_DP);
        b.setLayoutParams(lp);
        b.setOnClickListener(click);
        return b;
    }

    /** Layout params for a preview area under the
     *  header: full width, the given height, the
     *  family's gap above it. */
    public static LinearLayout.LayoutParams previewLp(
            Context ctx, int heightDp) {
        LinearLayout.LayoutParams lp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                heightDp <= 0
                    ? LinearLayout.LayoutParams.WRAP_CONTENT
                    : UiTheme.dp(ctx, heightDp));
        lp.topMargin = UiTheme.dp(ctx, BODY_GAP_DP);
        return lp;
    }
}

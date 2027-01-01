package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The diagram box (0.36.139): a diagram written into a
 * reply, shown drawn rather than as source. This
 * release renders SVG, the diagram form the platform
 * draws natively: the box leads with the SVG rendered
 * in a small WebView, scaled to the box's width. A
 * toggle flips between Preview and Source; the Source
 * face is the code box carrying the SVG text. Tapping
 * the preview opens the diagram full screen with zoom
 * (BoxFullView), the tap-to-zoom the brief calls for.
 *
 * Mermaid fences do not land here: no mermaid renderer
 * ships in the app, so ContentBoxes keeps them in the
 * code box rather than faking a rendered face. The
 * DRIFT for 0.36.139 names that remainder.
 */
public class DiagramBoxView {

    private static final int PAD_DP = 12;
    private static final int BODY_GAP_DP = 8;
    private static final int GLYPH_DP = 16;
    private static final int BTN_BOX_DP = 32;
    private static final int PREVIEW_H_DP = 220;

    private final LinearLayout root;
    private final WebView preview;
    private final View previewCover;
    private final CodeBlockView codeBox;
    private final TextView toggleLabel;
    private String svg;
    private boolean showPreview = true;
    private boolean previewLoaded;

    public DiagramBoxView(Context ctx, String svg, boolean open) {
        this.svg = svg == null ? "" : svg;
        root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(UiTheme.roundedEdge(ctx,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_CARD, false));
        int pad = UiTheme.dp(ctx, PAD_DP);
        root.setPadding(pad, pad, pad, pad);

        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout mark = new LinearLayout(ctx);
        mark.setGravity(Gravity.CENTER);
        int bs = UiTheme.dp(ctx, BTN_BOX_DP);
        mark.setLayoutParams(
            new LinearLayout.LayoutParams(bs, bs));
        mark.addView(UiTheme.iconView(ctx, R.drawable.ic_branch,
            GLYPH_DP, UiTheme.COLOR_MUTED));
        header.addView(mark);
        TextView title = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        title.setText("Diagram");
        title.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        header.addView(title);

        toggleLabel = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_TEXT, false);
        toggleLabel.setBackground(
            UiTheme.pill(ctx, UiTheme.COLOR_SEG_SELECTED));
        int ph = UiTheme.dp(ctx, 10);
        int pv = UiTheme.dp(ctx, 4);
        toggleLabel.setPadding(ph, pv, ph, pv);
        toggleLabel.setContentDescription(
            "Switch between the diagram and its source");
        toggleLabel.setOnClickListener(v -> {
            showPreview = !showPreview;
            applyFace();
        });
        header.addView(toggleLabel);
        root.addView(header);

        FrameLayout body = new FrameLayout(ctx);
        LinearLayout.LayoutParams blp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(ctx, BODY_GAP_DP);
        body.setLayoutParams(blp);

        preview = new WebView(ctx);
        WebSettings settings = preview.getSettings();
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        preview.setFocusable(false);
        preview.setBackgroundColor(UiTheme.COLOR_SURFACE);
        preview.setLayoutParams(new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(ctx, PREVIEW_H_DP)));
        body.addView(preview);
        previewCover = new View(ctx);
        previewCover.setLayoutParams(new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(ctx, PREVIEW_H_DP)));
        previewCover.setContentDescription(
            "Open the diagram full size");
        previewCover.setOnClickListener(v ->
            BoxFullView.showWeb(ctx, "Diagram",
                wrappedPage(this.svg), "text/html"));
        body.addView(previewCover);

        codeBox = new CodeBlockView(ctx, "svg", this.svg, open);
        body.addView(codeBox.view());
        root.addView(body);
        if (open) showPreview = false;
        applyFace();
    }

    /** Grows or replaces the diagram source, the
     *  streaming road, in step with the site box: the
     *  rendered face waits for the block to close. */
    public void setSvg(String newSvg, boolean nowOpen) {
        svg = newSvg == null ? "" : newSvg;
        codeBox.setCode(svg, nowOpen);
        if (!nowOpen) {
            showPreview = true;
            previewLoaded = false;
            applyFace();
        } else if (showPreview) {
            previewLoaded = false;
            loadPreview();
        }
    }

    private void applyFace() {
        toggleLabel.setText(showPreview ? "Source" : "Preview");
        preview.setVisibility(
            showPreview ? View.VISIBLE : View.GONE);
        previewCover.setVisibility(
            showPreview ? View.VISIBLE : View.GONE);
        codeBox.view().setVisibility(
            showPreview ? View.GONE : View.VISIBLE);
        if (showPreview) loadPreview();
    }

    private void loadPreview() {
        if (previewLoaded) return;
        previewLoaded = true;
        preview.loadDataWithBaseURL(null, wrappedPage(svg),
            "text/html", "UTF-8", null);
    }

    /** The SVG wrapped in the smallest page that scales
     *  it to the view's width on the app's own ground. */
    private static String wrappedPage(String svg) {
        return "<!doctype html><html><head><meta name=\"viewport\""
            + " content=\"width=device-width, initial-scale=1\">"
            + "<style>html,body{margin:0;padding:0;background:"
            + "#1A1F27}svg{width:100%;height:auto}</style>"
            + "</head><body>" + svg + "</body></html>";
    }

    public View view() {
        return root;
    }

    /** The source's text view, so find-in-chat can read it. */
    public TextView codeView() {
        return codeBox.codeView();
    }
}

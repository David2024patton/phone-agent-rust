package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;

/**
 * The site box (0.36.139): a web page written into a
 * reply, shown as the site itself rather than its
 * source. The box leads with a small live rendered
 * preview of the page (a WebView the size of the box,
 * not interactive). A toggle in the header flips the
 * box between Preview and Code; the Code face is the
 * code box with the page's source and its copy
 * control. Tapping the preview opens the page full
 * size in the phone's browser: the page is written to
 * a cache file and handed over through the share
 * provider. When no browser takes it, the tap falls
 * back to a full-screen in-app preview instead, so the
 * door never dead-ends.
 *
 * While the reply is still streaming, the box shows
 * its Code face growing (a half-written page renders
 * as broken glass); the preview loads when the block
 * closes, or when the user flips the toggle by hand.
 */
public class SiteBoxView {

    private static final int PAD_DP = 12;
    private static final int BODY_GAP_DP = 8;
    private static final int GLYPH_DP = 16;
    private static final int BTN_BOX_DP = 32;
    /** The in-box preview height: tall enough to read
     *  as the page, small enough to stay a box. */
    private static final int PREVIEW_H_DP = 220;
    private static final String CACHE_DIR = "content-box";

    private final Context ctx;
    private final LinearLayout root;
    private final FrameLayout body;
    private final WebView preview;
    private final View previewCover;
    private final CodeBlockView codeBox;
    private final TextView toggleLabel;
    private String html;
    private boolean open;
    private boolean showPreview;
    private boolean previewLoaded;

    public SiteBoxView(Context ctx, String html, boolean open) {
        this.ctx = ctx;
        this.html = html == null ? "" : html;
        this.open = open;
        this.showPreview = !open;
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
        mark.addView(UiTheme.iconView(ctx, R.drawable.ic_globe,
            GLYPH_DP, UiTheme.COLOR_MUTED));
        header.addView(mark);
        TextView title = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        title.setText("Site");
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
            "Switch between the page preview and its code");
        toggleLabel.setOnClickListener(v -> flip());
        header.addView(toggleLabel);
        root.addView(header);

        body = new FrameLayout(ctx);
        LinearLayout.LayoutParams blp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.topMargin = UiTheme.dp(ctx, BODY_GAP_DP);
        body.setLayoutParams(blp);

        preview = new WebView(ctx);
        WebSettings settings = preview.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        preview.setFocusable(false);
        preview.setLayoutParams(new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(ctx, PREVIEW_H_DP)));
        body.addView(preview);
        // A clear cover takes the tap: the preview itself
        // never scrolls, zooms, or follows links in the
        // box; a tap means "open it bigger".
        previewCover = new View(ctx);
        previewCover.setLayoutParams(new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(ctx, PREVIEW_H_DP)));
        previewCover.setContentDescription(
            "Open the page full size");
        previewCover.setOnClickListener(v -> openPage());
        body.addView(previewCover);

        codeBox = new CodeBlockView(ctx, "html", this.html, open);
        body.addView(codeBox.view());
        root.addView(body);
        applyFace();
    }

    /** Grows or replaces the page source, the streaming
     *  road. The preview loads when the block closes;
     *  while it is open the Code face grows instead,
     *  unless the user flipped to Preview by hand. */
    public void setHtml(String newHtml, boolean nowOpen) {
        html = newHtml == null ? "" : newHtml;
        open = nowOpen;
        codeBox.setCode(html, nowOpen);
        if (!nowOpen) {
            showPreview = true;
            previewLoaded = false;
            applyFace();
        } else if (showPreview) {
            previewLoaded = false;
            loadPreview();
        }
    }

    private void flip() {
        showPreview = !showPreview;
        applyFace();
    }

    private void applyFace() {
        toggleLabel.setText(showPreview ? "Code" : "Preview");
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
        preview.loadDataWithBaseURL(null, html, "text/html",
            "UTF-8", null);
    }

    /** The preview tap: the page, full size, in the
     *  phone's browser. The fallback is the in-app
     *  full-screen preview, never a dead end. */
    private void openPage() {
        File file = writeCachePage();
        if (file != null && FileDoors.openAs(ctx, file,
                "text/html")) {
            return;
        }
        if (file == null) {
            Core.nativeDiag("site box: cache write failed, "
                + "using the in-app preview");
        }
        BoxFullView.showWeb(ctx, "Site", html, "text/html");
    }

    /** Writes the page into the app's cache so the
     *  browser can be handed a servable file. The name
     *  is the content's own hash, so reopens of the
     *  same page reuse the same file. */
    private File writeCachePage() {
        try {
            File dir = new File(ctx.getCacheDir(), CACHE_DIR);
            if (!dir.isDirectory() && !dir.mkdirs()) {
                return null;
            }
            File file = new File(dir,
                "site-" + Integer.toHexString(html.hashCode())
                    + ".html");
            if (!file.isFile() || file.length() != html.length()) {
                FileOutputStream out = new FileOutputStream(file);
                out.write(html.getBytes(StandardCharsets.UTF_8));
                out.close();
            }
            return file;
        } catch (Exception e) {
            Core.nativeDiag("site box: cache write failed: " + e);
            return null;
        }
    }

    public View view() {
        return root;
    }

    /** The source's text view, so find-in-chat can read it. */
    public TextView codeView() {
        return codeBox.codeView();
    }
}

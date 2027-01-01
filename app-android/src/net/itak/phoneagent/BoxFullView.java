package net.itak.phoneagent;

import android.app.Dialog;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.view.Gravity;
import android.view.ViewGroup;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;

/**
 * The full-size views the content boxes open into
 * (0.36.139): a page or a diagram rendered big, a
 * picture at full size. One plain full-screen dialog
 * shape for all of them: a header row with the title
 * and a close control, the content under it, the app's
 * own colors. The site box also lands here when no
 * browser on the phone takes its page, so the live
 * preview still has a full-size door.
 */
public final class BoxFullView {
    private BoxFullView() {}

    private static final int HEADER_PAD_DP = 12;

    /** A full-screen rendered view of web content: a
     *  site page or an SVG diagram. Zoom controls are
     *  on (buttons hidden) so a diagram can be pinched
     *  bigger, which is the diagram box's tap-to-zoom. */
    public static void showWeb(Context ctx, String title,
            String content, String mime) {
        Dialog dialog = new Dialog(ctx,
            android.R.style.Theme_Black_NoTitleBar_Fullscreen);
        LinearLayout root = shell(ctx, dialog, title);
        WebView web = new WebView(ctx);
        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(true);
        settings.setDomStorageEnabled(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        web.loadDataWithBaseURL(null, content, mime,
            "UTF-8", null);
        root.addView(web, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        dialog.setContentView(root);
        dialog.show();
    }

    /** A full-screen rendered view of a page file,
     *  served through the share provider (0.36.141):
     *  the site box's in-app door when no browser takes
     *  its page. Loading the file gives the page the
     *  same real origin the in-box preview uses, so
     *  DOM storage works here too and the view shows
     *  exactly the bytes the browser would have got. */
    public static void showWebFile(Context ctx, String title,
            File file) {
        Dialog dialog = new Dialog(ctx,
            android.R.style.Theme_Black_NoTitleBar_Fullscreen);
        LinearLayout root = shell(ctx, dialog, title);
        WebView web = new WebView(ctx);
        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(true);
        settings.setDomStorageEnabled(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        web.loadUrl(ShareFileProvider.uriFor(ctx, file).toString());
        root.addView(web, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        dialog.setContentView(root);
        dialog.show();
    }

    /** A picture at full size, sampled to the screen:
     *  tap anywhere closes it. A file that will not
     *  decode shows a plain note instead of a black
     *  screen, with the reason in diag. */
    public static void showImage(Context ctx, File file) {
        Bitmap bmp = decodeSampled(file,
            ctx.getResources().getDisplayMetrics().widthPixels,
            ctx.getResources().getDisplayMetrics().heightPixels);
        Dialog dialog = new Dialog(ctx,
            android.R.style.Theme_Black_NoTitleBar_Fullscreen);
        LinearLayout root = shell(ctx, dialog,
            file == null ? "Picture" : file.getName());
        if (bmp == null) {
            Core.nativeDiag("box full view: picture would "
                + "not decode: "
                + (file == null ? "null" : file.getPath()));
            TextView note = UiTheme.text(ctx, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            note.setText("This picture cannot be shown.");
            note.setGravity(Gravity.CENTER);
            root.addView(note, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        } else {
            ImageView img = new ImageView(ctx);
            img.setImageBitmap(bmp);
            img.setScaleType(ImageView.ScaleType.FIT_CENTER);
            img.setOnClickListener(v -> dialog.dismiss());
            root.addView(img, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        }
        dialog.setContentView(root);
        dialog.show();
    }

    /** Decodes an image file sampled down to about the
     *  requested bounds; null when it will not decode.
     *  Shared with the picture box's thumbnail. */
    public static Bitmap decodeSampled(File file,
            int wantW, int wantH) {
        if (file == null || !file.isFile()) return null;
        BitmapFactory.Options bounds =
            new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(file.getAbsolutePath(), bounds);
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) {
            return null;
        }
        int sample = 1;
        while ((bounds.outWidth / sample) > Math.max(wantW, 1) * 2
                || (bounds.outHeight / sample)
                    > Math.max(wantH, 1) * 2) {
            sample *= 2;
        }
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inSampleSize = sample;
        return BitmapFactory.decodeFile(
            file.getAbsolutePath(), opts);
    }

    /** The dialog shell: background, header row with
     *  the title and a close control. */
    private static LinearLayout shell(Context ctx,
            Dialog dialog, String title) {
        LinearLayout root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        int pad = UiTheme.dp(ctx, HEADER_PAD_DP);
        header.setPadding(pad, pad, pad, pad);
        TextView titleView = UiTheme.text(ctx,
            UiTheme.TEXT_SHEET_TITLE, UiTheme.COLOR_TEXT, true);
        titleView.setText(title == null ? "" : title);
        titleView.setLayoutParams(new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        header.addView(titleView);
        LinearLayout close = new LinearLayout(ctx);
        close.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(ctx, UiTheme.ICON_BTN);
        close.setLayoutParams(
            new LinearLayout.LayoutParams(s, s));
        close.addView(UiTheme.iconView(ctx, R.drawable.ic_close,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        close.setContentDescription("Close");
        close.setOnClickListener(v -> dialog.dismiss());
        header.addView(close);
        root.addView(header);
        return root;
    }
}

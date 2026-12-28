package net.itak.phoneagent.runui;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;

import net.itak.phoneagent.Core;
import net.itak.phoneagent.UiTheme;

import java.io.File;

/**
 * A screenshot thumbnail for a tool result that carries a
 * capture: the perception capture outcome text names its
 * saved file on a marker line, and this builder turns that
 * line into a small picture the run flow and the record
 * sheet can show under the result text.
 *
 * Any result without the marker, and any capture that
 * cannot be loaded, builds nothing: the caller adds the
 * returned view only when it is non-null, so a missing
 * thumbnail never changes the card around it.
 */
public final class CaptureThumb {
    private CaptureThumb() {}

    /** The marker that starts the capture file value in a
     *  capture outcome's text. This literal is
     *  pa-perception's contract constant CAPTURE_FILE_MARKER
     *  (core/09-perception contract), copied here because the
     *  Java side reads the outcome text, not the crate. */
    public static final String CAPTURE_FILE_MARKER = "Capture file: ";

    /** Captures live under this folder inside the app files
     *  dir, the PerceptionTools save convention. */
    private static final String CAPTURES_DIR = "captures";

    /** The decode target width: the bitmap is sampled down
     *  so its width lands at most about this many pixels. */
    private static final int TARGET_WIDTH_PX = 720;

    /** The tallest the thumbnail shows on a card, in dp. */
    private static final int MAX_HEIGHT_DP = 320;

    /**
     * The thumbnail view for a tool result text, or null
     * when the text carries no capture marker or the named
     * file cannot be decoded. A marker whose file cannot be
     * loaded logs one diagnostic line, with no file values
     * in it.
     */
    public static View build(Context ctx, String resultText) {
        if (ctx == null || resultText == null) return null;
        int at = resultText.indexOf(CAPTURE_FILE_MARKER);
        if (at < 0) return null;
        try {
            String rest = resultText.substring(
                at + CAPTURE_FILE_MARKER.length());
            int eol = rest.indexOf('\n');
            String value = (eol >= 0 ? rest.substring(0, eol) : rest)
                .trim();
            if (value.isEmpty()) {
                Core.nativeDiag("run card: a capture thumbnail "
                    + "could not be loaded");
                return null;
            }
            File file = value.contains("/")
                ? new File(value)
                : new File(new File(ctx.getFilesDir(), CAPTURES_DIR),
                    value);
            if (!file.exists()) {
                Core.nativeDiag("run card: a capture thumbnail "
                    + "could not be loaded");
                return null;
            }
            Bitmap bitmap = decodeDownscaled(file.getPath());
            if (bitmap == null) {
                Core.nativeDiag("run card: a capture thumbnail "
                    + "could not be loaded");
                return null;
            }
            ImageView iv = new ImageView(ctx);
            iv.setImageBitmap(bitmap);
            iv.setAdjustViewBounds(true);
            iv.setMaxHeight(UiTheme.dp(ctx, MAX_HEIGHT_DP));
            iv.setContentDescription(
                "Screenshot taken by the assistant");
            LinearLayout.LayoutParams lp = RunUi.belowGap(ctx);
            iv.setLayoutParams(lp);
            return iv;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("run card: a capture thumbnail "
                    + "could not be loaded");
            } catch (Throwable ignored) {}
            return null;
        }
    }

    /** Decodes the file at a power of two sample size chosen
     *  from its bounds, so the decoded width is at most about
     *  TARGET_WIDTH_PX. Null when the file does not decode. */
    private static Bitmap decodeDownscaled(String path) {
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(path, bounds);
        if (bounds.outWidth <= 0) return null;
        int sample = 1;
        while (bounds.outWidth / sample > TARGET_WIDTH_PX) {
            sample *= 2;
        }
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inSampleSize = sample;
        return BitmapFactory.decodeFile(path, opts);
    }
}

package net.itak.phoneagent;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;

/**
 * The settings row icon tile: an irregular wavy blob, drawn
 * as a closed curve through anchor points around the tile.
 * Each anchor sits at a radius that varies between the named
 * wave limits in SettingsPalette, picked by a small hash of
 * the tile seed and the anchor index, so a given tile always
 * draws the same shape, tiles share one family look, and no
 * two tiles are quite the same blob. A GradientDrawable
 * cannot do this: it only rounds the corners of a rectangle.
 * The fill color comes from the caller (the section tile
 * color in SettingsPalette); the glyph is a separate view
 * drawn on top by the row.
 */
public class BlobDrawable extends Drawable {

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private final int seed;

    public BlobDrawable(int color, int seed) {
        this.seed = seed;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(color);
    }

    /** Deterministic fraction in [0, 1) for one anchor. */
    private float wave(int anchor) {
        int h = seed * 31 + anchor * 1013904223;
        h ^= h >>> 13;
        h *= 1274126177;
        h ^= h >>> 16;
        return ((h >>> 8) & 0xFFFF) / 65536f;
    }

    private void rebuild(Rect b) {
        int n = SettingsPalette.BLOB_ANCHORS;
        float cx = b.exactCenterX();
        float cy = b.exactCenterY();
        float rx = b.width() / 2f;
        float ry = b.height() / 2f;
        float[] xs = new float[n];
        float[] ys = new float[n];
        for (int i = 0; i < n; i++) {
            double angle = -Math.PI / 2 + i * 2 * Math.PI / n;
            float f = SettingsPalette.BLOB_WAVE_MIN
                + SettingsPalette.BLOB_WAVE_SPAN * wave(i);
            xs[i] = cx + (float) (Math.cos(angle) * rx * f);
            ys[i] = cy + (float) (Math.sin(angle) * ry * f);
        }
        path.reset();
        path.moveTo(xs[0], ys[0]);
        // Closed Catmull-Rom curve, written as cubic segments:
        // each anchor is passed through, with control points
        // taken from its neighbours, so the outline stays
        // smooth and scalloped instead of polygonal.
        for (int i = 0; i < n; i++) {
            int p0 = (i + n - 1) % n;
            int p1 = i;
            int p2 = (i + 1) % n;
            int p3 = (i + 2) % n;
            float c1x = xs[p1] + (xs[p2] - xs[p0]) / 6f;
            float c1y = ys[p1] + (ys[p2] - ys[p0]) / 6f;
            float c2x = xs[p2] - (xs[p3] - xs[p1]) / 6f;
            float c2y = ys[p2] - (ys[p3] - ys[p1]) / 6f;
            path.cubicTo(c1x, c1y, c2x, c2y, xs[p2], ys[p2]);
        }
        path.close();
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        super.onBoundsChange(bounds);
        rebuild(bounds);
    }

    @Override
    public void draw(Canvas canvas) {
        if (path.isEmpty()) rebuild(getBounds());
        canvas.drawPath(path, paint);
    }

    @Override
    public void setAlpha(int alpha) {
        paint.setAlpha(alpha);
        invalidateSelf();
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        paint.setColorFilter(filter);
        invalidateSelf();
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}

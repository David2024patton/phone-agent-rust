package net.itak.phoneagent.runui;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.View;

import net.itak.phoneagent.UiTheme;

/**
 * Drawn glyphs for run primitives whose icons have no drawable
 * in the app set: the sparkle on the Thoughts row and the
 * question mark on the Verification tile. Both are drawn with
 * canvas paths, never text characters and never emoji.
 */
public final class RunGlyphs {
    private RunGlyphs() {}

    /** A four point sparkle, filled, in the given tint. */
    public static View sparkle(Context ctx, int sizeDp, int tint) {
        return new SparkleView(ctx, sizeDp, tint);
    }

    /** A question mark, stroked, in the given tint. */
    public static View question(Context ctx, int sizeDp, int tint) {
        return new QuestionView(ctx, sizeDp, tint);
    }

    private static View sized(View v, Context ctx, int sizeDp) {
        int s = UiTheme.dp(ctx, sizeDp);
        v.setLayoutParams(new android.view.ViewGroup.LayoutParams(s, s));
        return v;
    }

    private abstract static class GlyphView extends View {
        private final int sizePx;

        GlyphView(Context ctx, int sizeDp) {
            super(ctx);
            sizePx = UiTheme.dp(ctx, sizeDp);
            sized(this, ctx, sizeDp);
        }

        @Override
        protected void onMeasure(int widthSpec, int heightSpec) {
            setMeasuredDimension(sizePx, sizePx);
        }
    }

    private static final class SparkleView extends GlyphView {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        SparkleView(Context ctx, int sizeDp, int tint) {
            super(ctx, sizeDp);
            paint.setColor(tint);
            paint.setStyle(Paint.Style.FILL);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float w = getWidth();
            float h = getHeight();
            float cx = w / 2f;
            float cy = h / 2f;
            // Four points joined by concave curves through the
            // center: the classic sparkle silhouette.
            Path p = new Path();
            p.moveTo(cx, 0f);
            p.quadTo(cx, cy, w, cy);
            p.quadTo(cx, cy, cx, h);
            p.quadTo(cx, cy, 0f, cy);
            p.quadTo(cx, cy, cx, 0f);
            p.close();
            canvas.drawPath(p, paint);
        }
    }

    private static final class QuestionView extends GlyphView {
        private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);

        QuestionView(Context ctx, int sizeDp, int tint) {
            super(ctx, sizeDp);
            stroke.setColor(tint);
            stroke.setStyle(Paint.Style.STROKE);
            stroke.setStrokeCap(Paint.Cap.ROUND);
            fill.setColor(tint);
            fill.setStyle(Paint.Style.FILL);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float s = getWidth();
            stroke.setStrokeWidth(s * 0.11f);
            // Top curve: left, over the top, down the right side.
            RectF oval = new RectF(s * 0.24f, s * 0.06f, s * 0.76f, s * 0.56f);
            canvas.drawArc(oval, 180f, 270f, false, stroke);
            // Stem from the bottom of the curve to mid height.
            canvas.drawLine(s * 0.5f, s * 0.56f, s * 0.5f, s * 0.68f, stroke);
            // Dot.
            canvas.drawCircle(s * 0.5f, s * 0.86f, s * 0.055f, fill);
        }
    }
}

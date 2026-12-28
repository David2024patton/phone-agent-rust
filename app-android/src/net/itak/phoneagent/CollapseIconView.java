package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

/**
 * The collapse-sidebar glyph for the drawer header: two stacked
 * lines with a left chevron at their left end, drawn with Paint
 * because no drawable resource carries this shape. Stroke color
 * and square size come from the caller (UiTheme values), so the
 * glyph follows the theme like the generated line icons do.
 */
public final class CollapseIconView extends View {
    private static final float STROKE_FRACTION = 0.07f;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

    public CollapseIconView(Context ctx, int sizeDp, int tint) {
        super(ctx);
        paint.setColor(tint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeCap(Paint.Cap.ROUND);
        int s = UiTheme.dp(ctx, sizeDp);
        setLayoutParams(new android.view.ViewGroup.LayoutParams(s, s));
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float w = getWidth();
        float h = getHeight();
        paint.setStrokeWidth(w * STROKE_FRACTION);
        float chevLeft = w * 0.10f;
        float chevMidX = w * 0.34f;
        float topY = h * 0.30f;
        float botY = h * 0.70f;
        float midY = h * 0.50f;
        float right = w * 0.92f;
        // The chevron: two strokes meeting at the left point.
        canvas.drawLine(chevMidX, topY, chevLeft, midY, paint);
        canvas.drawLine(chevLeft, midY, chevMidX, botY, paint);
        // The stacked lines run from beside the chevron to the right.
        float lineLeft = w * 0.46f;
        canvas.drawLine(lineLeft, topY, right, topY, paint);
        canvas.drawLine(lineLeft, botY, right, botY, paint);
    }
}

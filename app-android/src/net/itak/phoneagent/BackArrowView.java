package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

/**
 * A drawn back arrow: a shaft and a two stroke head, painted on
 * canvas. The provider screens use this instead of a text glyph,
 * matching the reference screens, which carry a real Back icon
 * with the content description "Back".
 */
public class BackArrowView extends View {

    private static final int STROKE_DP = 2;
    private static final float SHAFT_LEFT = 0.30f;
    private static final float SHAFT_RIGHT = 0.72f;
    private static final float HEAD_TOP = 0.30f;
    private static final float HEAD_BOTTOM = 0.70f;
    private static final float MID = 0.5f;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

    public BackArrowView(Context ctx) {
        super(ctx);
        paint.setColor(UiTheme.COLOR_TEXT);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(UiTheme.dp(ctx, STROKE_DP));
        paint.setStrokeCap(Paint.Cap.ROUND);
        setContentDescription("Back");
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float w = getWidth();
        float h = getHeight();
        float midY = h * MID;
        float headX = w * SHAFT_LEFT;
        canvas.drawLine(w * SHAFT_LEFT, midY, w * SHAFT_RIGHT, midY,
            paint);
        canvas.drawLine(headX, midY, w * 0.52f, h * HEAD_TOP, paint);
        canvas.drawLine(headX, midY, w * 0.52f, h * HEAD_BOTTOM, paint);
    }
}

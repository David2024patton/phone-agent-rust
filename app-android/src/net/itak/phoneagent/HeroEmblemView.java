package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.os.SystemClock;
import android.provider.Settings;
import android.view.MotionEvent;
import android.view.View;

import org.json.JSONObject;

/**
 * The workspace hero emblem as a living mechanical mark.
 *
 * The emblem art is David's launcher art (the ic_launcher_foreground PNG),
 * drawn into the slot and circle-clipped exactly the way the
 * plain ImageView hero drew it before. Around and over its rim
 * this view draws machinery, all of it on Canvas, no image
 * sequence or video: a segmented outer ring that turns in small
 * stepped increments like a gear, armor plates that shift a
 * fraction and lock back, and a seam scan, a short run of lit
 * segments that travels the ring segment by segment in discrete
 * steps. Motion is servo-like throughout: each move is a short
 * eased step between two held positions, with a precise start
 * and stop and no drift between moves. The colors are the
 * emblem's own teal-to-blue family, sampled from the art.
 *
 * States come from GenerationState. IDLE is slow: an occasional
 * stepped ring turn and a single seam scan now and then.
 * WORKING (a chat turn is thinking or answering) runs the seam
 * scan in a working cycle and steps the ring more often, and
 * the plates lock once when the state arrives. A tap gets a
 * mechanical answer only: the plates compress a fraction and
 * lock back. The tap does nothing else; no action hides behind
 * it.
 *
 * Voice level is RESERVED in this release. setLevel(float)
 * stores a 0..1 level and level() exposes it, and nothing in
 * this release lets it move the mark; Phase 13 (voice) will
 * feed it and drive the mark through the onLevelReserved hook.
 * It is here now so that phase plugs into a finished seam
 * instead of reopening this view.
 *
 * Motion runs only behind two gates, either of which stills
 * the mark completely. The first is the named setting
 * hero_motion_enabled, read through
 * Core.nativeMultimodalConfigJson key "heroMotionEnabled"
 * (default on when the key or the config is absent). The
 * second is the system reduced-motion signal: an animator
 * duration scale of 0. When motion is off by either route the
 * view draws the static emblem exactly as the hero looked
 * before this view existed and starts no frame loop. The loop
 * also runs only while the view is attached and shown; it
 * stops on detach or when the view is no longer shown, so no
 * handler outlives the surface. Motion events (loop start and
 * stop, state switches, tap answers, a still verdict and its
 * reason) are reported through Core.nativeDiag.
 */
public class HeroEmblemView extends View {

    // Ring geometry: the ring is drawn as this many segments
    // with a small gap between neighbors, straddling the rim
    // of the emblem circle.
    private static final int RING_SEGMENTS = 24;
    private static final float RING_RADIUS_FRAC = 0.94f;
    private static final float RING_STROKE_FRAC = 0.075f;
    private static final float SEGMENT_GAP_DEG = 3.0f;
    // One ring step turns the ring by half a segment pitch, so
    // a segment lands where a gap was: a gear indexing forward.
    private static final float STEP_DEGREES = 360.0f / RING_SEGMENTS / 2.0f;
    private static final long STEP_ANIM_MS = 150;

    // Armor plates: thick arcs inside the ring. A press moves
    // them inward by PLATE_SHIFT_FRAC of the view size, holds
    // (the lock), and returns.
    private static final int PLATE_COUNT = 6;
    private static final float PLATE_RADIUS_FRAC = 0.78f;
    private static final float PLATE_STROKE_FRAC = 0.09f;
    private static final float PLATE_ARC_DEG = 38.0f;
    private static final float PLATE_SHIFT_FRAC = 0.014f;
    private static final long PLATE_PRESS_MS = 300;
    private static final float PLATE_PRESS_IN_END = 0.35f;
    private static final float PLATE_LOCK_END = 0.62f;

    // Seam scan: SCAN_TRAIL consecutive ring segments lit,
    // advancing one segment per SCAN_STEP_MS.
    private static final int SCAN_TRAIL = 3;
    private static final long SCAN_STEP_MS = 90;

    // Cadences per state.
    private static final long IDLE_RING_STEP_PERIOD_MS = 2400;
    private static final long IDLE_SCAN_PERIOD_MS = 5200;
    private static final long WORKING_RING_STEP_PERIOD_MS = 700;
    private static final long WORKING_SCAN_PAUSE_MS = 350;

    // Frame loop period while motion runs.
    private static final long FRAME_MS = 33;

    // The emblem's teal-to-blue family, sampled from the art,
    // plus the scan's bright seam light.
    private static final int COLOR_TEAL = 0xFF3FA78F;
    private static final int COLOR_BLUE = 0xFF3B82F6;
    private static final int COLOR_PLATE = 0xFF14486B;
    private static final int COLOR_SCAN = 0xFF9BE8D8;
    private static final int RING_ALPHA = 150;
    private static final int PLATE_ALPHA = 165;

    private static final String CONFIG_KEY_HERO_MOTION = "heroMotionEnabled";

    private final Bitmap emblem;
    private final Paint emblemPaint = new Paint(Paint.ANTI_ALIAS_FLAG
        | Paint.FILTER_BITMAP_FLAG);
    private final Paint ringPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint platePaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint scanPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path clipPath = new Path();
    private final RectF ringRect = new RectF();
    private final RectF plateRect = new RectF();
    private final RectF destRect = new RectF();

    private boolean motionEnabled = false;
    private boolean gateRead = false;
    private boolean loopRunning = false;
    private GenerationState.State state = GenerationState.State.IDLE;

    // Ring step animation: rotation eases from ringFromDeg to
    // ringToDeg over STEP_ANIM_MS starting at ringAnimStartMs,
    // then holds at ringToDeg until the next step.
    private float ringFromDeg = 0f;
    private float ringToDeg = 0f;
    private long ringAnimStartMs = 0;
    private long nextRingStepAtMs = 0;

    // Seam scan: scanHead is the leading lit segment index of
    // the current pass, or -1 when no pass is running.
    private int scanHead = -1;
    private long scanNextStepAtMs = 0;
    private long nextScanAtMs = 0;

    // Plate press: press start time, or -1 at rest.
    private long platePressStartMs = -1;

    // Reserved for Phase 13 voice: stored and exposed, and in
    // this release it drives nothing. See the class doc.
    private volatile float voiceLevel = 0f;

    private final GenerationState.Listener stateListener =
        new GenerationState.Listener() {
            @Override
            public void onGenerationState(final GenerationState.State next) {
                // Generation callbacks arrive on background
                // threads; the view's state changes on its own
                // thread.
                post(new Runnable() {
                    @Override
                    public void run() {
                        applyState(next);
                    }
                });
            }
        };

    private final Runnable frameTick = new Runnable() {
        @Override
        public void run() {
            if (!loopRunning) return;
            advance(SystemClock.uptimeMillis());
            invalidate();
            postDelayed(this, FRAME_MS);
        }
    };

    public HeroEmblemView(Context ctx) {
        super(ctx);
        // The foreground PNG, not R.mipmap.ic_launcher: on API 26+
        // that id resolves to the adaptive-icon XML, which
        // BitmapFactory cannot decode (it returned null and the
        // hero showed the ring with no emblem; caught on the
        // 0.20.0 emulator captures).
        emblem = BitmapFactory.decodeResource(
            getResources(), R.mipmap.ic_launcher_foreground);
        if (emblem == null) {
            Core.nativeDiag("hero emblem: foreground art failed to decode");
        }
        ringPaint.setStyle(Paint.Style.STROKE);
        ringPaint.setStrokeCap(Paint.Cap.BUTT);
        platePaint.setStyle(Paint.Style.STROKE);
        platePaint.setStrokeCap(Paint.Cap.BUTT);
        platePaint.setColor(COLOR_PLATE);
        platePaint.setAlpha(PLATE_ALPHA);
        scanPaint.setStyle(Paint.Style.STROKE);
        scanPaint.setStrokeCap(Paint.Cap.BUTT);
        scanPaint.setColor(COLOR_SCAN);
    }

    /**
     * Reserved voice level input, 0..1, for Phase 13. Stored
     * and exposed through level(); in this release it moves
     * nothing. Out-of-range values are clamped.
     */
    public void setLevel(float level) {
        float clamped = level < 0f ? 0f : (level > 1f ? 1f : level);
        voiceLevel = clamped;
        onLevelReserved(clamped);
    }

    /** The reserved voice level, 0..1. See setLevel. */
    public float level() {
        return voiceLevel;
    }

    /**
     * The hook Phase 13 will drive the mark from when voice
     * lands. Deliberately empty in this release: the level is
     * stored, never acted on.
     */
    protected void onLevelReserved(float level) {
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        readGate();
        state = GenerationState.current();
        GenerationState.addListener(stateListener);
        updateLoop();
    }

    @Override
    protected void onDetachedFromWindow() {
        GenerationState.removeListener(stateListener);
        stopLoop();
        super.onDetachedFromWindow();
    }

    @Override
    protected void onVisibilityChanged(View changedView, int visibility) {
        super.onVisibilityChanged(changedView, visibility);
        updateLoop();
    }

    @Override
    protected void onWindowVisibilityChanged(int visibility) {
        super.onWindowVisibilityChanged(visibility);
        updateLoop();
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (!motionEnabled) return false;
        if (event.getAction() == MotionEvent.ACTION_UP) {
            performClick();
            answerTap();
            return true;
        }
        return event.getAction() == MotionEvent.ACTION_DOWN
            || super.onTouchEvent(event);
    }

    @Override
    public boolean performClick() {
        super.performClick();
        return true;
    }

    /** The tap's whole answer: the plates compress and lock once. */
    private void answerTap() {
        platePressStartMs = SystemClock.uptimeMillis();
        Core.nativeDiag("hero emblem: tap answer (plate press)");
        invalidate();
    }

    private void applyState(GenerationState.State next) {
        if (next == state) return;
        state = next;
        Core.nativeDiag("hero emblem: state " + next.name());
        long now = SystemClock.uptimeMillis();
        if (next == GenerationState.State.WORKING) {
            // Arriving at work: the plates lock once and the
            // scan starts at once, then the working cadence
            // takes over.
            platePressStartMs = now;
            if (scanHead < 0) nextScanAtMs = now;
            nextRingStepAtMs = Math.min(nextRingStepAtMs,
                now + WORKING_RING_STEP_PERIOD_MS);
        }
        invalidate();
    }

    /**
     * Reads the two motion gates once per attach: the named
     * hero_motion_enabled setting (JSON key heroMotionEnabled,
     * default on) and the system animator duration scale
     * (0 means the user asked for reduced motion).
     */
    private void readGate() {
        gateRead = true;
        boolean settingOn = true;
        try {
            String json = Core.nativeMultimodalConfigJson();
            if (json != null && !json.isEmpty()) {
                settingOn = new JSONObject(json)
                    .optBoolean(CONFIG_KEY_HERO_MOTION, true);
            }
        } catch (Throwable t) {
            // A missing or unreadable config leaves the default:
            // the setting ships on.
            settingOn = true;
        }
        if (!settingOn) {
            motionEnabled = false;
            Core.nativeDiag("hero emblem: still (hero_motion_enabled off)");
            return;
        }
        boolean reduced = false;
        try {
            float scale = Settings.Global.getFloat(
                getContext().getContentResolver(),
                Settings.Global.ANIMATOR_DURATION_SCALE, 1f);
            reduced = scale == 0f;
        } catch (Throwable t) {
            reduced = false;
        }
        motionEnabled = !reduced;
        if (reduced) {
            Core.nativeDiag("hero emblem: still (system reduced motion)");
        }
    }

    private void updateLoop() {
        if (!gateRead) return;
        boolean want = motionEnabled && isAttachedToWindow() && isShown();
        if (want) {
            startLoop();
        } else {
            stopLoop();
        }
    }

    private void startLoop() {
        if (loopRunning) return;
        loopRunning = true;
        long now = SystemClock.uptimeMillis();
        nextRingStepAtMs = now + ringStepPeriodMs();
        nextScanAtMs = now + scanPeriodMs();
        scanHead = -1;
        Core.nativeDiag("hero emblem: motion started, state "
            + state.name());
        postDelayed(frameTick, FRAME_MS);
    }

    private void stopLoop() {
        if (!loopRunning) return;
        loopRunning = false;
        removeCallbacks(frameTick);
        Core.nativeDiag("hero emblem: motion stopped");
    }

    private long ringStepPeriodMs() {
        return state == GenerationState.State.WORKING
            ? WORKING_RING_STEP_PERIOD_MS : IDLE_RING_STEP_PERIOD_MS;
    }

    private long scanPeriodMs() {
        return state == GenerationState.State.WORKING
            ? WORKING_SCAN_PAUSE_MS : IDLE_SCAN_PERIOD_MS;
    }

    /** Advances every scheduled mechanism to time now. */
    private void advance(long now) {
        if (now >= nextRingStepAtMs) {
            ringFromDeg = ringToDeg;
            ringToDeg += STEP_DEGREES;
            ringAnimStartMs = now;
            nextRingStepAtMs = now + ringStepPeriodMs();
        }
        if (scanHead < 0 && now >= nextScanAtMs) {
            scanHead = 0;
            scanNextStepAtMs = now + SCAN_STEP_MS;
        }
        if (scanHead >= 0 && now >= scanNextStepAtMs) {
            scanHead++;
            scanNextStepAtMs = now + SCAN_STEP_MS;
            if (scanHead - SCAN_TRAIL >= RING_SEGMENTS) {
                scanHead = -1;
                nextScanAtMs = now + scanPeriodMs();
            }
        }
        if (platePressStartMs >= 0
                && now - platePressStartMs >= PLATE_PRESS_MS) {
            platePressStartMs = -1;
        }
    }

    private float ringRotationDeg(long now) {
        float t = STEP_ANIM_MS <= 0 ? 1f
            : (now - ringAnimStartMs) / (float) STEP_ANIM_MS;
        if (t >= 1f) return ringToDeg;
        if (t <= 0f) return ringFromDeg;
        return ringFromDeg + (ringToDeg - ringFromDeg) * easeOutCubic(t);
    }

    private float plateShiftPx(long now, float size) {
        if (platePressStartMs < 0) return 0f;
        float t = (now - platePressStartMs) / (float) PLATE_PRESS_MS;
        if (t >= 1f) return 0f;
        float depth;
        if (t < PLATE_PRESS_IN_END) {
            depth = easeOutCubic(t / PLATE_PRESS_IN_END);
        } else if (t < PLATE_LOCK_END) {
            depth = 1f;
        } else {
            depth = 1f - easeOutCubic(
                (t - PLATE_LOCK_END) / (1f - PLATE_LOCK_END));
        }
        return depth * PLATE_SHIFT_FRAC * size;
    }

    private static float easeOutCubic(float t) {
        float inv = 1f - t;
        return 1f - inv * inv * inv;
    }

    private static int segmentColor(int index) {
        float f = index / (float) RING_SEGMENTS;
        int r = Math.round(Color.red(COLOR_TEAL)
            + (Color.red(COLOR_BLUE) - Color.red(COLOR_TEAL)) * f);
        int g = Math.round(Color.green(COLOR_TEAL)
            + (Color.green(COLOR_BLUE) - Color.green(COLOR_TEAL)) * f);
        int b = Math.round(Color.blue(COLOR_TEAL)
            + (Color.blue(COLOR_BLUE) - Color.blue(COLOR_TEAL)) * f);
        return Color.rgb(r, g, b);
    }

    private boolean segmentLit(int index) {
        if (scanHead < 0) return false;
        int rel = (index - scanHead) % RING_SEGMENTS;
        if (rel < 0) rel += RING_SEGMENTS;
        int back = (RING_SEGMENTS - rel) % RING_SEGMENTS;
        return back < SCAN_TRAIL;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float size = Math.min(getWidth(), getHeight());
        if (size <= 0) return;
        float cx = getWidth() / 2f;
        float cy = getHeight() / 2f;
        float radius = size / 2f;

        // The emblem itself, circle-clipped, exactly the static
        // hero's drawing; everything else is drawn over it.
        clipPath.reset();
        clipPath.addCircle(cx, cy, radius, Path.Direction.CW);
        canvas.save();
        canvas.clipPath(clipPath);
        if (emblem != null) {
            destRect.set(cx - radius, cy - radius, cx + radius, cy + radius);
            canvas.drawBitmap(emblem, null, destRect, emblemPaint);
        }
        canvas.restore();

        if (!motionEnabled) return;

        long now = SystemClock.uptimeMillis();
        float rotation = ringRotationDeg(now);

        // Armor plates, shifted inward while a press is live.
        float plateRadius = radius * PLATE_RADIUS_FRAC
            - plateShiftPx(now, size);
        platePaint.setStrokeWidth(size * PLATE_STROKE_FRAC);
        plateRect.set(cx - plateRadius, cy - plateRadius,
            cx + plateRadius, cy + plateRadius);
        float platePitch = 360f / PLATE_COUNT;
        for (int i = 0; i < PLATE_COUNT; i++) {
            float start = rotation + i * platePitch
                + (platePitch - PLATE_ARC_DEG) / 2f;
            canvas.drawArc(plateRect, start, PLATE_ARC_DEG, false,
                platePaint);
        }

        // The segmented ring, with the seam scan's lit run
        // drawn bright over the base segments.
        float ringRadius = radius * RING_RADIUS_FRAC;
        float stroke = size * RING_STROKE_FRAC;
        ringPaint.setStrokeWidth(stroke);
        scanPaint.setStrokeWidth(stroke);
        ringRect.set(cx - ringRadius, cy - ringRadius,
            cx + ringRadius, cy + ringRadius);
        float segPitch = 360f / RING_SEGMENTS;
        float segSweep = segPitch - SEGMENT_GAP_DEG;
        for (int i = 0; i < RING_SEGMENTS; i++) {
            float start = rotation + i * segPitch + SEGMENT_GAP_DEG / 2f;
            if (segmentLit(i)) {
                canvas.drawArc(ringRect, start, segSweep, false, scanPaint);
            } else {
                ringPaint.setColor(segmentColor(i));
                ringPaint.setAlpha(RING_ALPHA);
                canvas.drawArc(ringRect, start, segSweep, false, ringPaint);
            }
        }
    }
}

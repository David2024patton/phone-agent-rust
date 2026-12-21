package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.SystemClock;
import android.provider.Settings;
import android.view.MotionEvent;
import android.view.View;

import org.json.JSONObject;

import java.lang.ref.WeakReference;

/**
 * The workspace hero emblem as a living mechanical mark.
 *
 * The hero draws the vector twin of David's emblem
 * (EmblemTwin): his triangular armored A redrawn as named
 * vector pieces, one path per plate, edge run, and silver
 * inlay, drawn into the slot at the size his flat artwork
 * sat at, the emblem alone on the screen background with
 * nothing drawn around it. The twin exists because a flat
 * picture cannot move its own pieces (David's order,
 * 2026-12-21: "turn it into a vector and each little piece
 * is its own little vector"). His original artwork is
 * untouched and still serves as the launcher icon and
 * everywhere else; the twin is the hero only.
 *
 * The pieces are the moving parts, and their motion is
 * mechanical: changes land in discrete held steps, out
 * and back, with no smooth easing and no drift between
 * steps. On each pulse the pieces spread a notch away
 * from the emblem center and lock back, each traveling
 * by its own weight, so the seams between them open and
 * close; the whole emblem still scales with the pulse,
 * as it did before the twin. States come from
 * GenerationState. IDLE is mostly still, with one small
 * stepped pulse on the idle cadence. WORKING (a chat turn
 * is thinking or answering) pulses at once and then on
 * the quicker working cadence. A tap gets a mechanical
 * answer only: the emblem compresses a fraction in steps
 * and its pieces squeeze in with it, then return. The
 * tap does nothing else; no action hides behind it.
 *
 * Voice level (Phase 13 part one). setLevel(float) stores a
 * 0..1 level and level() exposes it, and the level drives
 * the emblem itself through the onLevelReserved hook: while
 * the level sits above a small floor, the emblem's scale and
 * a slight upward shift follow the level in quantized steps,
 * so the emblem looks like it is talking, and a level peak
 * triggers one emblem scale pulse. The twin's pieces ride
 * the same detents at their own rates: the edge runs and
 * the silver inlays spread furthest and catch a light lift
 * as the level rises, the left edge at full rate and the
 * right edge slower, so the emblem talks with its pieces,
 * not as one block. When the level falls back under the
 * floor the emblem returns to its rest size and its
 * GenerationState cadence. The static feedVoiceLevel
 * entry point lets the microphone capture and the speech
 * player reach whichever instance is currently attached,
 * without holding it.
 *
 * Motion runs only behind two gates, either of which stills
 * the emblem completely. The first is the named setting
 * hero_motion_enabled, read through
 * Core.nativeMultimodalConfigJson key "heroMotionEnabled"
 * (default on when the key or the config is absent). The
 * second is the system reduced-motion signal: an animator
 * duration scale of 0. When motion is off by either route the
 * view draws the emblem at rest and starts no frame
 * loop. The loop also runs only while the view is attached
 * and shown; it stops on detach or when the view is no longer
 * shown, so no handler outlives the surface. Motion events
 * (loop start and stop, state switches, tap answers, a still
 * verdict and its reason) are reported through Core.nativeDiag.
 */
public class HeroEmblemView extends View {

    // Emblem pulse shape: a pulse is EMBLEM_PULSE_STEPS held
    // steps of EMBLEM_PULSE_STEP_MS each, scaling out through
    // the first half of the steps and back through the second
    // half. No interpolation happens inside a step, so the
    // emblem lands on each size and holds it, like a servo
    // indexing between detents.
    private static final int EMBLEM_PULSE_STEPS = 6;
    private static final long EMBLEM_PULSE_STEP_MS = 75;
    private static final float EMBLEM_IDLE_PULSE_SCALE = 0.030f;
    private static final float EMBLEM_WORKING_PULSE_SCALE = 0.045f;
    private static final float EMBLEM_VOICE_PEAK_SCALE = 0.060f;
    private static final float EMBLEM_TAP_COMPRESS_SCALE = 0.050f;

    // Pulse cadences per state: the idle and working periods
    // keep the values the first version stepped its ring on,
    // now driving the emblem's own pulses instead.
    private static final long IDLE_EMBLEM_PULSE_PERIOD_MS = 2400;
    private static final long WORKING_EMBLEM_PULSE_PERIOD_MS = 700;

    // Frame loop period while motion runs.
    private static final long FRAME_MS = 33;

    // The twin's box inside the hero square, as fractions
    // of the square: measured off the launcher foreground
    // PNG (432 px: the emblem's non-transparent box runs
    // x 84..348, y 95..337), so the twin occupies the size
    // the flat picture occupied in this slot.
    private static final float ART_LEFT_FRAC = 0.194f;
    private static final float ART_TOP_FRAC = 0.220f;
    private static final float ART_W_FRAC = 0.612f;
    private static final float ART_H_FRAC = 0.560f;

    // Piece spread: how far a full-weight piece travels in
    // emblem units (of the twin's 1000 space) at pulse
    // depth 1, and how far one voice detent moves it. The
    // travel is small on purpose: the pieces shift and
    // lock, they do not fly apart.
    private static final float PIECE_SPREAD_PULSE_MAX = 13f;
    private static final float PIECE_SPREAD_VOICE_STEP = 1.7f;

    // Piece flare: the light lift on the flare pieces
    // (edge runs, silver inlays) at full voice detent and
    // at pulse depth 1, as white overlay alpha fractions.
    private static final float PIECE_FLARE_VOICE_MAX = 0.18f;
    private static final float PIECE_FLARE_PULSE = 0.10f;

    private static final String CONFIG_KEY_HERO_MOTION = "heroMotionEnabled";

    // Voice level drive (Phase 13 part one): the level must
    // clear the floor before it moves the emblem at all, and
    // a peak is an upward crossing of the peak line. Above
    // the floor the level is quantized into VOICE_SCALE_STEPS
    // detents; each detent adds one scale step and one upward
    // shift step to the emblem, so the emblem talks in held
    // sizes, never in a smooth swell.
    private static final float VOICE_LEVEL_FLOOR = 0.03f;
    private static final float VOICE_PEAK_LEVEL = 0.85f;
    private static final float VOICE_PEAK_REARM = 0.5f;
    private static final int VOICE_SCALE_STEPS = 6;
    private static final float VOICE_SCALE_STEP_FRAC = 0.0075f;
    private static final float VOICE_SHIFT_STEP_FRAC = 0.004f;

    /** The attached instance, held weakly so the static feed
     *  never keeps a dead surface alive. */
    private static WeakReference<HeroEmblemView> attachedInstance;

    // The flare overlay paint: white at a per-frame alpha,
    // drawn over the flare pieces when the voice or a
    // pulse lifts them.
    private final Paint flarePaint = new Paint(Paint.ANTI_ALIAS_FLAG);

    private boolean motionEnabled = false;
    private boolean gateRead = false;
    private boolean loopRunning = false;
    private GenerationState.State state = GenerationState.State.IDLE;

    // Emblem pulse state: the start time of the pulse in
    // flight, or -1 at rest, with the pulse's signed size.
    // A positive size grows the emblem out and back; the tap
    // answer carries a negative size, compressing it instead.
    // nextEmblemPulseAtMs is when the state cadence next
    // starts a pulse on its own.
    private long emblemPulseStartMs = -1;
    private float emblemPulseScale = 0f;
    private long nextEmblemPulseAtMs = 0;

    // The voice level, 0..1: stored by setLevel and read by
    // the draw path's quantized scale and shift and by the
    // peak check in onLevelReserved. See the class doc.
    private volatile float voiceLevel = 0f;
    private boolean voicePeakArmed = true;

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
        // Build the twin's piece map once, here, so the
        // first draw does not pay for it, and say in the
        // diagnostics which drawing is on the hero.
        Core.nativeDiag("hero emblem: vector twin, "
            + EmblemTwin.pieces().size() + " pieces");
        flarePaint.setStyle(Paint.Style.FILL);
        flarePaint.setColor(0xFFFFFFFF);
    }

    /**
     * Voice level input, 0..1, from Phase 13: the microphone
     * capture feeds it while dictating and the speech player
     * feeds it while a reply is spoken. Stored, exposed
     * through level(), and acted on by onLevelReserved and
     * the draw path's quantized scale and shift. Out-of-range
     * values are clamped.
     */
    public void setLevel(float level) {
        float clamped = level < 0f ? 0f : (level > 1f ? 1f : level);
        voiceLevel = clamped;
        onLevelReserved(clamped);
    }

    /** The voice level, 0..1. See setLevel. */
    public float level() {
        return voiceLevel;
    }

    /**
     * Feeds a voice level to the attached instance, if one
     * is attached. The feed lands on the view's own thread;
     * with no instance attached the level is simply dropped,
     * since a mark that is not on screen has nothing to move.
     */
    public static void feedVoiceLevel(final float level) {
        WeakReference<HeroEmblemView> ref = attachedInstance;
        final HeroEmblemView view = ref == null ? null : ref.get();
        if (view == null) return;
        view.post(new Runnable() {
            @Override public void run() {
                view.setLevel(level);
            }
        });
    }

    /**
     * The voice drive hook: a level peak (an upward crossing
     * of VOICE_PEAK_LEVEL) fires one emblem scale pulse, a
     * single snap out and back. The peak rearms only after
     * the level falls back under VOICE_PEAK_REARM, so one
     * loud passage is one pulse, not a rattle. The level's
     * steady drive lives in the draw path, which quantizes
     * voiceLevel into scale and shift detents on every frame.
     */
    protected void onLevelReserved(float level) {
        if (level >= VOICE_PEAK_LEVEL && voicePeakArmed) {
            voicePeakArmed = false;
            if (motionEnabled) {
                startEmblemPulse(EMBLEM_VOICE_PEAK_SCALE,
                    SystemClock.uptimeMillis());
                Core.nativeDiag("hero emblem: voice peak emblem pulse");
                invalidate();
            }
        } else if (level < VOICE_PEAK_REARM) {
            voicePeakArmed = true;
        }
    }

    /** Starts one emblem pulse of the given signed scale now. */
    private void startEmblemPulse(float signedScale, long now) {
        emblemPulseStartMs = now;
        emblemPulseScale = signedScale;
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        attachedInstance = new WeakReference<>(this);
        readGate();
        state = GenerationState.current();
        GenerationState.addListener(stateListener);
        updateLoop();
    }

    @Override
    protected void onDetachedFromWindow() {
        WeakReference<HeroEmblemView> ref = attachedInstance;
        if (ref != null && ref.get() == this) {
            attachedInstance = null;
        }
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

    /** The tap's whole answer: the emblem itself compresses once. */
    private void answerTap() {
        startEmblemPulse(-EMBLEM_TAP_COMPRESS_SCALE,
            SystemClock.uptimeMillis());
        Core.nativeDiag("hero emblem: tap answer (emblem compress)");
        invalidate();
    }

    private void applyState(GenerationState.State next) {
        if (next == state) return;
        state = next;
        Core.nativeDiag("hero emblem: state " + next.name());
        long now = SystemClock.uptimeMillis();
        if (next == GenerationState.State.WORKING) {
            // Arriving at work: the emblem pulses at once,
            // then the working cadence takes over.
            startEmblemPulse(EMBLEM_WORKING_PULSE_SCALE, now);
            nextEmblemPulseAtMs = now + WORKING_EMBLEM_PULSE_PERIOD_MS;
        } else {
            nextEmblemPulseAtMs = now + IDLE_EMBLEM_PULSE_PERIOD_MS;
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
        nextEmblemPulseAtMs = now + emblemPulsePeriodMs();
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

    private long emblemPulsePeriodMs() {
        return state == GenerationState.State.WORKING
            ? WORKING_EMBLEM_PULSE_PERIOD_MS
            : IDLE_EMBLEM_PULSE_PERIOD_MS;
    }

    private float emblemPulseScaleForState() {
        return state == GenerationState.State.WORKING
            ? EMBLEM_WORKING_PULSE_SCALE : EMBLEM_IDLE_PULSE_SCALE;
    }

    /**
     * Advances the emblem's own schedule to time now. A live voice level
     * suppresses the cadence pulses: while the level is up,
     * the level itself drives the emblem, and only its peak
     * pulse (started in onLevelReserved) interrupts.
     */
    private void advance(long now) {
        if (emblemPulseStartMs >= 0
                && now - emblemPulseStartMs
                    >= EMBLEM_PULSE_STEPS * EMBLEM_PULSE_STEP_MS) {
            emblemPulseStartMs = -1;
            emblemPulseScale = 0f;
        }
        if (voiceLevel > VOICE_LEVEL_FLOOR) return;
        if (emblemPulseStartMs < 0 && now >= nextEmblemPulseAtMs) {
            startEmblemPulse(emblemPulseScaleForState(), now);
            nextEmblemPulseAtMs = now + emblemPulsePeriodMs();
        }
    }

    /**
     * The pulse depth at time now, as a held detent value:
     * the step index picks one of the step sizes outright,
     * with no interpolation between steps. The first half of
     * the steps climbs to full depth, the second half steps
     * back down, and the last step still holds a third of the
     * depth before the pulse ends at rest.
     */
    private float emblemPulseDepth(long now) {
        if (emblemPulseStartMs < 0) return 0f;
        long elapsed = now - emblemPulseStartMs;
        if (elapsed < 0) return 0f;
        long step = elapsed / EMBLEM_PULSE_STEP_MS;
        if (step >= EMBLEM_PULSE_STEPS) return 0f;
        int climb = (int) Math.min(step, EMBLEM_PULSE_STEPS - step);
        int half = EMBLEM_PULSE_STEPS / 2;
        return climb / (float) half;
    }

    /**
     * The voice detent for the current level: 0 at or under
     * the floor, then 1 to VOICE_SCALE_STEPS as the level
     * rises. The emblem's voice scale and shift are whole
     * multiples of this detent, so a steady level holds a
     * steady size.
     */
    private int voiceDetent() {
        float level = voiceLevel;
        if (level <= VOICE_LEVEL_FLOOR) return 0;
        float frac = (level - VOICE_LEVEL_FLOOR)
            / (1f - VOICE_LEVEL_FLOOR);
        int detent = (int) Math.ceil(frac * VOICE_SCALE_STEPS);
        if (detent < 1) detent = 1;
        if (detent > VOICE_SCALE_STEPS) detent = VOICE_SCALE_STEPS;
        return detent;
    }

    /** The emblem's scale at time now: voice detent plus pulse. */
    private float emblemScale(long now) {
        float scale = 1f + voiceDetent() * VOICE_SCALE_STEP_FRAC;
        float depth = emblemPulseDepth(now);
        if (depth > 0f) {
            if (emblemPulseScale < 0f) {
                scale *= 1f + depth * emblemPulseScale;
            } else {
                scale += depth * emblemPulseScale;
            }
        }
        return scale;
    }

    /** The emblem's vertical shift at time now, from the voice detent. */
    private float emblemShiftPx(float size) {
        return -voiceDetent() * VOICE_SHIFT_STEP_FRAC * size;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float size = Math.min(getWidth(), getHeight());
        if (size <= 0) return;
        float cx = getWidth() / 2f;
        float cy = getHeight() / 2f;
        float radius = size / 2f;

        // The twin alone, with no clip and nothing drawn
        // around it. The whole emblem still takes the
        // stepped pulse scale and the voice lift, as it did
        // as a flat picture; the pieces inside it take
        // their own motion on top of that (below). When
        // motion is off the twin sits at rest, pieces home.
        long now = SystemClock.uptimeMillis();
        float emblemScale = motionEnabled ? emblemScale(now) : 1f;
        float emblemShift = motionEnabled ? emblemShiftPx(size) : 0f;
        float boxHalf = radius * emblemScale;
        float boxSize = boxHalf * 2f;
        float boxCx = cx;
        float boxCy = cy + emblemShift;

        // The twin's box inside the hero square, inset by
        // the fractions the flat artwork carried, so the
        // twin occupies the size the picture occupied.
        float twinLeft = boxCx - boxHalf + ART_LEFT_FRAC * boxSize;
        float twinTop = boxCy - boxHalf + ART_TOP_FRAC * boxSize;
        float twinScaleX = ART_W_FRAC * boxSize / EmblemTwin.SPACE;
        float twinScaleY = ART_H_FRAC * boxSize / EmblemTwin.SPACE;

        // This frame's piece motion: the signed pulse depth
        // (negative on the tap's compression) and the voice
        // detent. Both are already quantized into held
        // steps by the pulse and detent math, so the pieces
        // land on their offsets and hold them.
        float signedDepth = 0f;
        if (motionEnabled) {
            float depth = emblemPulseDepth(now);
            if (depth > 0f) {
                signedDepth = emblemPulseScale < 0f ? -depth : depth;
            }
        }
        int detent = motionEnabled ? voiceDetent() : 0;

        canvas.save();
        canvas.translate(twinLeft, twinTop);
        canvas.scale(twinScaleX, twinScaleY);
        for (EmblemTwin.Piece piece : EmblemTwin.pieces()) {
            float mag = 0f;
            if (motionEnabled && piece.spreadWeight > 0f) {
                mag = signedDepth * PIECE_SPREAD_PULSE_MAX
                        * piece.spreadWeight
                    + detent * PIECE_SPREAD_VOICE_STEP
                        * piece.spreadWeight * piece.voiceRate;
            }
            float dx = 0f;
            float dy = 0f;
            if (mag != 0f) {
                float vx = piece.anchorX - EmblemTwin.CENTER_X;
                float vy = piece.anchorY - EmblemTwin.CENTER_Y;
                float len = (float) Math.sqrt(vx * vx + vy * vy);
                if (len > 0f) {
                    dx = vx / len * mag;
                    dy = vy / len * mag;
                }
            }
            canvas.save();
            if (dx != 0f || dy != 0f) canvas.translate(dx, dy);
            canvas.drawPath(piece.path, piece.fill);
            if (piece.flare && motionEnabled) {
                float flare = detent / (float) VOICE_SCALE_STEPS
                        * piece.voiceRate * PIECE_FLARE_VOICE_MAX
                    + Math.max(signedDepth, 0f) * PIECE_FLARE_PULSE;
                if (flare > 0.01f) {
                    flarePaint.setAlpha(
                        (int) (255f * Math.min(flare, 1f)));
                    canvas.drawPath(piece.path, flarePaint);
                }
            }
            canvas.restore();
        }
        canvas.restore();
    }
}

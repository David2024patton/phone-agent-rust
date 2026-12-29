package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.content.res.AssetFileDescriptor;
import android.graphics.Color;
import android.graphics.SurfaceTexture;
import android.media.MediaPlayer;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.Surface;
import android.view.TextureView;
import android.widget.FrameLayout;

import org.json.JSONObject;

/**
 * The opening logo (0.36.19): on a true cold start into the
 * launcher, David's animated emblem plays once on black,
 * centered at its natural size, then hands off to HomeActivity,
 * which runs its usual flow (the onboarding gate included)
 * exactly as before. This activity is the launcher root and
 * finishes itself at the handoff, so it is gone from the stack
 * and never replays on a warm return to the app.
 *
 * The player is the platform's own MediaPlayer rendering into
 * a TextureView, no added libraries. A VideoView build played
 * the clip to completion with the right timing on the test
 * emulator but its separate surface layer captured black in
 * both screencap and screenrecord there, so the picture could
 * not be proven on the rig; the TextureView path renders in
 * the window and proves frame by frame. The full story is in
 * docs/DRIFT-0.36.19.md.
 *
 * The user is never trapped here: a tap ends the emblem
 * pass, a decode or playback error ends it too, and a
 * named fallback delay ends it even if playback stalls
 * with no error; since 0.36.128 each of those completes
 * the emblem side of the gate, and the handoff runs when
 * the loading side has also landed. The clip itself is
 * res/raw/opening_emblem.mp4, trimmed from David's
 * supplied video (the source of record is in
 * icon-source/); it carries no sound.
 *
 * One logo only (0.36.39): this activity's theme is
 * OpeningTheme, whose starting window is plain black and
 * whose Android 12+ system splash carries a transparent
 * icon on black, so no static logo appears before the video.
 * The first emblem on screen is the clip fading in from its
 * own black first frame. The clip was also re-trimmed to
 * OPENING_CLIP_DURATION_MS and the emblem display scaled up
 * in the same release; the full story is in
 * docs/DRIFT-0.36.39.md.
 *
 * Loading behind the splash (0.36.128, David's order of
 * 2026-12-29): the handoff now waits for startup loading
 * as well as the clip. The splash dismisses at the LATER
 * of the emblem finishing its pass and the privilege
 * bridge's launch raise landing (the one async startup
 * step that used to spill past the home screen's
 * appearance; its landed signal is
 * Alpha83PrivilegeAutoStart.awaitLaunchRaise). The
 * decision is the pure OpeningGate state machine. A
 * raise that lands down is still a landing: the failure
 * surfaces inside the app exactly as before, never as a
 * splash that never ends. The gate carries no timeout of
 * its own; the raise's steps carry theirs (the discovery
 * wait, the starter's named timeout) and its latch lands
 * on every exit. The emblem shows at the named
 * opening_emblem_scale_percent setting, which ships at
 * twice the size 0.36.39 shipped. The full inventory of
 * startup steps and which ones gate is in
 * docs/DRIFT-0.36.128.md.
 */
public class OpeningActivity extends Activity
        implements TextureView.SurfaceTextureListener {

    // The shipped clip length (0.36.39): res/raw/
    // opening_emblem.mp4 is trimmed to exactly this long,
    // 4.50 seconds (108 frames at 24 fps), down from the
    // 7.00 seconds 0.36.19 shipped. It keeps the fade-in
    // from black and the full glow sweep, whose peak sits
    // near 4.0 seconds, plus a short settle beat.
    private static final long OPENING_CLIP_DURATION_MS = 4500;

    // Mirror of the opening_emblem_scale_percent config
    // default (240), used only when the config cannot be
    // read. The setting is the value's home; this is the
    // same fallback shape HomeSurface keeps for
    // hero_emblem_size_dp. A screen too small for the
    // scaled size still shrinks the clip to fit, keeping
    // the aspect.
    private static final int FALLBACK_EMBLEM_SCALE_PERCENT =
        240;

    // Longest the opening may hold the emblem side when
    // playback neither finishes nor errors: the clip
    // length plus room. The fallback marks the emblem
    // side done; the handoff itself still waits for the
    // loading side of the gate.
    private static final long FALLBACK_HANDOFF_MS =
        OPENING_CLIP_DURATION_MS + 2500;

    private final Handler handler =
        new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private TextureView texture;
    private MediaPlayer player;
    private boolean handedOff = false;
    private volatile boolean destroyed = false;
    private int emblemScalePercent =
        FALLBACK_EMBLEM_SCALE_PERCENT;
    private final OpeningGate gate = new OpeningGate();
    private final Runnable fallback = this::emblemFallback;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // The fallback is posted before anything else, and the
        // setup sits in a guard: any failure while building the
        // opening hands off instead of stranding the user.
        handler.postDelayed(fallback, FALLBACK_HANDOFF_MS);
        // The loading waiter starts before the UI build, so
        // a raise that lands during setup is still the
        // signal the gate consumes.
        startLoadingWaiter();
        try {
            buildOpening();
        } catch (Throwable t) {
            diag("opening: setup failed: "
                + t.getClass().getSimpleName());
            forceHandoff();
        }
    }

    // Waits, off the main thread, for the privilege
    // bridge's launch raise to land, then reports the
    // loading side ready to the gate on the main thread.
    // The raise was started in App.onCreate, before this
    // activity existed; awaitLaunchRaise returns at once
    // when it already landed or none is in flight. A
    // landed raise counts ready whether it came up or
    // down: the down state's surfaces live inside the
    // app, as they did before the splash gated on it.
    private void startLoadingWaiter() {
        new Thread(() -> {
            Alpha83PrivilegeAutoStart.awaitLaunchRaise();
            handler.post(() -> {
                diag("opening: startup loading ready");
                if (gate.loadingReady()) handoff();
            });
        }).start();
    }

    // The emblem side finished, by whichever road brought
    // it here. The handoff runs only when the loading
    // side has also landed; until then the emblem's last
    // frame stays on screen, which is the point of the
    // gate: loading shows the logo while it works.
    private void emblemFinished(String why) {
        diag("opening: emblem pass done (" + why + ")");
        if (gate.emblemDone()) handoff();
    }

    private void emblemFallback() {
        emblemFinished("playback fallback");
    }

    private void buildOpening() {
        emblemScalePercent = openingEmblemScalePercent();
        root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        // No background on the TextureView itself: TextureView
        // refuses one (it throws), and the root's black plus
        // the clip's own black ground are the backdrop.
        texture = new TextureView(this);
        root.addView(texture, new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.WRAP_CONTENT,
            FrameLayout.LayoutParams.WRAP_CONTENT,
            Gravity.CENTER));
        setContentView(root);

        // A tap anywhere ends the emblem pass. The
        // handoff still waits for the loading side of
        // the gate; the emblem's frame stays up while
        // loading finishes.
        root.setOnClickListener(v -> emblemFinished("tap"));
        texture.setOnClickListener(v ->
            emblemFinished("tap"));

        texture.setSurfaceTextureListener(this);
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture surface,
                                          int width, int height) {
        try {
            player = new MediaPlayer();
            AssetFileDescriptor clip = getResources()
                .openRawResourceFd(R.raw.opening_emblem);
            player.setDataSource(clip.getFileDescriptor(),
                clip.getStartOffset(), clip.getLength());
            clip.close();
            player.setSurface(new Surface(surface));
            player.setOnPreparedListener(mp -> {
                fitDisplaySize(mp.getVideoWidth(),
                    mp.getVideoHeight());
                diag("opening: playing the emblem clip at "
                    + texture.getLayoutParams().width + "x"
                    + texture.getLayoutParams().height);
                mp.start();
            });
            player.setOnCompletionListener(mp ->
                emblemFinished("clip completed"));
            player.setOnErrorListener((mp, what, extra) -> {
                diag("opening: playback failed (what=" + what
                    + ", extra=" + extra + ")");
                emblemFinished("playback error");
                return true;
            });
            player.prepareAsync();
        } catch (Throwable t) {
            diag("opening: the emblem clip could not be opened: "
                + t.getClass().getSimpleName());
            emblemFinished("clip open failed");
        }
    }

    // Reads the opening_emblem_scale_percent setting, in
    // the same shape HomeSurface reads heroEmblemSizeDp
    // from the same JSON. A missing or unreadable config,
    // or a value that is not positive, falls back to
    // FALLBACK_EMBLEM_SCALE_PERCENT, which mirrors the
    // setting's shipped default.
    private static int openingEmblemScalePercent() {
        int percent = FALLBACK_EMBLEM_SCALE_PERCENT;
        try {
            String json = Core.nativeMultimodalConfigJson();
            if (json != null && !json.isEmpty()) {
                int configured = new JSONObject(json).optInt(
                    "openingEmblemScalePercent",
                    FALLBACK_EMBLEM_SCALE_PERCENT);
                if (configured > 0) {
                    percent = configured;
                }
            }
        } catch (Throwable t) {
            percent = FALLBACK_EMBLEM_SCALE_PERCENT;
        }
        return percent;
    }

    // The clip shows centered at its natural size scaled
    // by the opening_emblem_scale_percent setting; a
    // screen too small for the scaled size shrinks it to
    // fit, keeping the aspect.
    private void fitDisplaySize(int videoW, int videoH) {
        if (videoW <= 0 || videoH <= 0) return;
        int availW = root.getWidth();
        int availH = root.getHeight();
        int w = Math.round(videoW
            * emblemScalePercent / 100f);
        int h = Math.round(videoH
            * emblemScalePercent / 100f);
        if (availW > 0 && availH > 0
                && (w > availW || h > availH)) {
            float scale = Math.min((float) availW / w,
                (float) availH / h);
            w = Math.round(w * scale);
            h = Math.round(h * scale);
        }
        FrameLayout.LayoutParams lp =
            (FrameLayout.LayoutParams) texture.getLayoutParams();
        lp.width = w;
        lp.height = h;
        lp.gravity = Gravity.CENTER;
        texture.setLayoutParams(lp);
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture surface,
                                            int width, int height) {}

    @Override
    public boolean onSurfaceTextureDestroyed(
            SurfaceTexture surface) {
        releasePlayer();
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture surface) {}

    private void releasePlayer() {
        try {
            if (player != null) {
                player.release();
                player = null;
            }
        } catch (Throwable ignored) {}
    }

    private void handoff() {
        if (handedOff || destroyed) return;
        handedOff = true;
        handler.removeCallbacks(fallback);
        releasePlayer();
        startActivity(new Intent(this, HomeActivity.class));
        finish();
    }

    // The broken-splash escape: the opening itself failed
    // to build, so there is no emblem to hold and nothing
    // for the gate to protect. Hands off at once, as the
    // opening did before the gate existed. Only the setup
    // guard calls this; playback and loading outcomes go
    // through the gate.
    private void forceHandoff() {
        handoff();
    }

    @Override
    protected void onDestroy() {
        destroyed = true;
        handler.removeCallbacksAndMessages(null);
        releasePlayer();
        super.onDestroy();
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }
}

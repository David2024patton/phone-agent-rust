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
 * The user is never trapped here: a tap skips straight to the
 * handoff, a decode or playback error hands off at once, and
 * a named fallback delay hands off even if playback stalls
 * with no error. The clip itself is res/raw/opening_emblem.mp4,
 * trimmed from David's supplied video (the source of record is
 * in icon-source/); it carries no sound.
 *
 * One logo only (0.36.39): this activity's theme is
 * OpeningTheme, whose starting window is plain black and
 * whose Android 12+ system splash carries a transparent
 * icon on black, so no static logo appears before the video.
 * The first emblem on screen is the clip fading in from its
 * own black first frame. The clip was also re-trimmed to
 * OPENING_CLIP_DURATION_MS and the emblem display scaled up
 * by OPENING_EMBLEM_SCALE_PERCENT in the same release; the
 * full story is in docs/DRIFT-0.36.39.md.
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

    // How much larger than the clip's natural size the
    // emblem shows on the opening (0.36.39): 120 percent,
    // a fifth larger than 0.36.19's natural size. A screen
    // too small for the scaled size still shrinks the clip
    // to fit, keeping the aspect.
    private static final int OPENING_EMBLEM_SCALE_PERCENT = 120;

    // Longest the opening may hold the screen when playback
    // neither finishes nor errors: the clip length plus
    // room, and still a guaranteed handoff.
    private static final long FALLBACK_HANDOFF_MS =
        OPENING_CLIP_DURATION_MS + 2500;

    private final Handler handler =
        new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private TextureView texture;
    private MediaPlayer player;
    private boolean handedOff = false;
    private final Runnable fallback = this::handoff;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // The fallback is posted before anything else, and the
        // setup sits in a guard: any failure while building the
        // opening hands off instead of stranding the user.
        handler.postDelayed(fallback, FALLBACK_HANDOFF_MS);
        try {
            buildOpening();
        } catch (Throwable t) {
            diag("opening: setup failed: "
                + t.getClass().getSimpleName());
            handoff();
        }
    }

    private void buildOpening() {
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

        // A tap anywhere skips the rest of the opening.
        root.setOnClickListener(v -> handoff());
        texture.setOnClickListener(v -> handoff());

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
            player.setOnCompletionListener(mp -> handoff());
            player.setOnErrorListener((mp, what, extra) -> {
                diag("opening: playback failed (what=" + what
                    + ", extra=" + extra + "), handing off");
                handoff();
                return true;
            });
            player.prepareAsync();
        } catch (Throwable t) {
            diag("opening: the emblem clip could not be opened: "
                + t.getClass().getSimpleName());
            handoff();
        }
    }

    // The clip shows centered at its natural size scaled by
    // OPENING_EMBLEM_SCALE_PERCENT; a screen too small for
    // the scaled size shrinks it to fit, keeping the aspect.
    private void fitDisplaySize(int videoW, int videoH) {
        if (videoW <= 0 || videoH <= 0) return;
        int availW = root.getWidth();
        int availH = root.getHeight();
        int w = Math.round(videoW
            * OPENING_EMBLEM_SCALE_PERCENT / 100f);
        int h = Math.round(videoH
            * OPENING_EMBLEM_SCALE_PERCENT / 100f);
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
        if (handedOff) return;
        handedOff = true;
        handler.removeCallbacks(fallback);
        releasePlayer();
        startActivity(new Intent(this, HomeActivity.class));
        finish();
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacks(fallback);
        releasePlayer();
        super.onDestroy();
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }
}

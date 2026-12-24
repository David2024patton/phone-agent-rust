package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.widget.FrameLayout;
import android.widget.VideoView;

/**
 * The opening logo (0.36.19): on a true cold start into the
 * launcher, David's animated emblem plays once on black,
 * centered at its natural size, then hands off to HomeActivity,
 * which runs its usual flow (the onboarding gate included)
 * exactly as before. This activity is the launcher root and
 * finishes itself at the handoff, so it is gone from the stack
 * and never replays on a warm return to the app.
 *
 * The user is never trapped here: a tap skips straight to the
 * handoff, a decode or playback error hands off at once, and a
 * named fallback delay hands off even if playback stalls with
 * no error. The clip itself is res/raw/opening_emblem.mp4,
 * trimmed from David's supplied video (the source of record is
 * in icon-source/); it carries no sound.
 */
public class OpeningActivity extends Activity {

    // Longest the opening may hold the screen when playback
    // neither finishes nor errors: the clip runs 7 seconds, so
    // this leaves it room and still guarantees the handoff.
    private static final long FALLBACK_HANDOFF_MS = 9000;

    private final Handler handler =
        new Handler(Looper.getMainLooper());
    private VideoView video;
    private boolean handedOff = false;
    private final Runnable fallback = this::handoff;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        video = new VideoView(this);
        video.setBackgroundColor(Color.BLACK);
        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.WRAP_CONTENT,
            FrameLayout.LayoutParams.WRAP_CONTENT,
            Gravity.CENTER);
        root.addView(video, lp);
        setContentView(root);

        // A tap anywhere skips the rest of the opening.
        root.setOnClickListener(v -> handoff());
        video.setOnClickListener(v -> handoff());

        video.setOnPreparedListener(mp -> {
            mp.setLooping(false);
            video.start();
        });
        video.setOnCompletionListener(mp -> handoff());
        video.setOnErrorListener((mp, what, extra) -> {
            diag("opening: playback failed (what=" + what
                + ", extra=" + extra + "), handing off");
            handoff();
            return true;
        });
        handler.postDelayed(fallback, FALLBACK_HANDOFF_MS);
        try {
            video.setVideoURI(Uri.parse("android.resource://"
                + getPackageName() + "/" + R.raw.opening_emblem));
        } catch (Throwable t) {
            diag("opening: the emblem clip could not be opened: "
                + t.getClass().getSimpleName());
            handoff();
        }
    }

    private void handoff() {
        if (handedOff) return;
        handedOff = true;
        handler.removeCallbacks(fallback);
        try {
            video.stopPlayback();
        } catch (Throwable ignored) {}
        startActivity(new Intent(this, HomeActivity.class));
        finish();
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacks(fallback);
        super.onDestroy();
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }
}

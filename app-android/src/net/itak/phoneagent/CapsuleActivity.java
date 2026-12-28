package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

/**
 * The capsule viewer (Phase 8 part two): the screen that
 * shows the second screen. The frame from
 * VirtualDisplaySession fills the middle, refreshed twice a
 * second while this screen is visible, and the buttons
 * around it drive the session.
 *
 * Every effect goes through the session policy first, by
 * stepping VirtualDisplayTools with one event word; the
 * platform work (creating or releasing the display) happens
 * only on the answer the policy gives. The policy's
 * user_line is the status line, shown exactly as the core
 * words it.
 *
 * Plain and functional on purpose: this is a working
 * capsule, not a design surface.
 */
public class CapsuleActivity extends Activity {

    public static final String TITLE = "Second screen";

    public static final String CREATE_FAILED_LINE =
        "The second screen could not be started.";
    public static final String HANDS_OFF_LINE =
        "You have the screen. The assistant's hands are off "
            + "until you hand it back.";
    public static final String NO_APP_LINE =
        "Nothing is open on the second screen yet.";
    public static final String NO_FRAME_LINE =
        "The second screen is on. Its picture will show here.";

    /** How often the frame refreshes while visible. */
    private static final long FRAME_REFRESH_MS = 500L;

    private TextView statusLine;
    private TextView handsLine;
    private ImageView frameView;
    private Button startButton;
    private Button endButton;
    private Button takeoverButton;
    private Button resumeButton;
    private Button bringButton;
    private Button permissionButton;

    private JSONObject lastStep;
    private Bitmap shownFrame;
    private boolean refreshing;

    private final Handler handler =
        new Handler(Looper.getMainLooper());
    private final Runnable frameTick = new Runnable() {
        @Override
        public void run() {
            refreshFrame();
            if (refreshing) {
                handler.postDelayed(this, FRAME_REFRESH_MS);
            }
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("capsule opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, TITLE, UiTheme.COLOR_TEXT));

        LinearLayout card = UiTheme.rowCard(this);
        statusLine = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        statusLine.setLineSpacing(0, 1.3f);
        card.addView(statusLine);
        handsLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        handsLine.setLineSpacing(0, 1.3f);
        handsLine.setLayoutParams(withGap());
        card.addView(handsLine);
        root.addView(withGapView(card));

        frameView = new ImageView(this);
        frameView.setAdjustViewBounds(true);
        frameView.setBackgroundColor(UiTheme.COLOR_SURFACE);
        root.addView(withGapView(frameView));

        startButton = UiTheme.secondaryButton(this, "Start session");
        startButton.setLayoutParams(withGap());
        startButton.setOnClickListener(v -> onStartSession());
        root.addView(startButton);

        endButton = UiTheme.secondaryButton(this, "End session");
        endButton.setLayoutParams(withGap());
        endButton.setOnClickListener(v -> onEndSession());
        root.addView(endButton);

        takeoverButton = UiTheme.secondaryButton(this, "Take over");
        takeoverButton.setLayoutParams(withGap());
        takeoverButton.setOnClickListener(v -> onTakeover());
        root.addView(takeoverButton);

        resumeButton = UiTheme.secondaryButton(this, "Hand it back");
        resumeButton.setLayoutParams(withGap());
        resumeButton.setOnClickListener(v -> onResumeSession());
        root.addView(resumeButton);

        bringButton = UiTheme.secondaryButton(this,
            "Bring to my screen");
        bringButton.setLayoutParams(withGap());
        bringButton.setOnClickListener(v -> onBringToMyScreen());
        root.addView(bringButton);

        permissionButton = UiTheme.secondaryButton(this,
            "Request Shizuku permission");
        permissionButton.setLayoutParams(withGap());
        permissionButton.setOnClickListener(v -> onRequestPermission());
        root.addView(permissionButton);

        setContentView(scroll);
        applyStep(VirtualDisplayTools.step(this, "probe"));
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshing = true;
        handler.removeCallbacks(frameTick);
        handler.post(frameTick);
    }

    @Override
    protected void onPause() {
        refreshing = false;
        handler.removeCallbacks(frameTick);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (shownFrame != null) {
            try { shownFrame.recycle(); } catch (Throwable ignored) {}
            shownFrame = null;
        }
        super.onDestroy();
    }

    // ---- Policy steps and their platform effects ---------------

    /** Renders one step reply: the status line, and the Start
     *  button gate. Input is open only when the policy says
     *  so; the one exception is the ready state, where Start
     *  stays enabled so the session can begin. */
    private void applyStep(JSONObject step) {
        lastStep = step;
        if (step == null) return;
        String userLine = step.optString("user_line", "");
        if (statusLine != null && !userLine.isEmpty()) {
            statusLine.setText(userLine);
        }
        String state = step.optString("state", "");
        boolean inputAllowed = step.optBoolean("input_allowed", false);
        if (startButton != null) {
            startButton.setEnabled(inputAllowed
                || "ready".equals(state));
        }
        refreshFrame();
    }

    private void onStartSession() {
        JSONObject step = VirtualDisplayTools.step(this, "start_session");
        applyStep(step);
        if (step == null || !"active".equals(step.optString("state", ""))) {
            return;
        }
        if (VirtualDisplaySession.create(this)) {
            return;
        }
        // The policy said go but the platform could not build
        // the display: step back down and say so plainly.
        applyStep(VirtualDisplayTools.step(this, "stop_session"));
        if (statusLine != null) statusLine.setText(CREATE_FAILED_LINE);
        Toast.makeText(this, CREATE_FAILED_LINE,
            Toast.LENGTH_LONG).show();
    }

    private void onEndSession() {
        applyStep(VirtualDisplayTools.step(this, "stop_session"));
        VirtualDisplaySession.release();
        if (handsLine != null) handsLine.setText("");
        refreshFrame();
    }

    private void onTakeover() {
        applyStep(VirtualDisplayTools.step(this, "takeover"));
        if (handsLine != null) handsLine.setText(HANDS_OFF_LINE);
    }

    private void onResumeSession() {
        applyStep(VirtualDisplayTools.step(this, "resume"));
        if (handsLine != null) handsLine.setText("");
    }

    /** Opens the session's app on the phone's real screen,
     *  then steps takeover so the assistant stays off it
     *  there too. */
    private void onBringToMyScreen() {
        String pkg = "";
        try {
            pkg = VirtualDisplaySession.foregroundPackage();
        } catch (Throwable ignored) {}
        if (pkg == null || pkg.isEmpty()) {
            Toast.makeText(this, NO_APP_LINE,
                Toast.LENGTH_LONG).show();
            return;
        }
        try {
            Intent intent = getPackageManager()
                .getLaunchIntentForPackage(pkg);
            if (intent == null) throw new IllegalStateException(
                "no launch intent");
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(intent);
        } catch (Throwable t) {
            Core.nativeDiag("capsule: the app could not be "
                + "brought to the main screen ("
                + t.getClass().getSimpleName() + ")");
            Toast.makeText(this,
                "That app could not be opened on your screen.",
                Toast.LENGTH_LONG).show();
            return;
        }
        onTakeover();
    }

    private void onRequestPermission() {
        ShizukuShim.requestPermission(this, granted -> {
            if (granted) {
                ShizukuShim.recordPairedBoot(CapsuleActivity.this);
                applyStep(VirtualDisplayTools.step(
                    CapsuleActivity.this, "permission_granted"));
            } else {
                applyStep(VirtualDisplayTools.step(
                    CapsuleActivity.this, "permission_denied"));
            }
            applyStep(VirtualDisplayTools.step(
                CapsuleActivity.this, "probe"));
        });
    }

    // ---- Frame ---------------------------------------------------

    /** Shows the newest frame while a session is active;
     *  clears the picture when none is. */
    private void refreshFrame() {
        if (frameView == null) return;
        boolean active = false;
        try {
            active = VirtualDisplaySession.isActive();
        } catch (Throwable ignored) {}
        if (!active) {
            frameView.setImageBitmap(null);
            Bitmap old = shownFrame;
            shownFrame = null;
            if (old != null) {
                try { old.recycle(); } catch (Throwable ignored) {}
            }
            return;
        }
        Bitmap frame = null;
        try {
            frame = VirtualDisplaySession.latestFrame();
        } catch (Throwable ignored) {}
        if (frame == null) {
            if (handsLine != null
                    && (handsLine.getText() == null
                        || handsLine.getText().length() == 0)) {
                handsLine.setText(NO_FRAME_LINE);
            }
            return;
        }
        Bitmap old = shownFrame;
        shownFrame = frame;
        frameView.setImageBitmap(frame);
        if (old != null && old != frame) {
            try { old.recycle(); } catch (Throwable ignored) {}
        }
    }

    // ---- Layout helpers (the PerceptionActivity pattern) ---------

    private LinearLayout.LayoutParams withGap() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private View withGapView(View v) {
        v.setLayoutParams(withGap());
        return v;
    }
}

package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.PopupMenu;
import android.widget.ProgressBar;
import android.widget.TextView;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;

/**
 * AlphaAide chat home: dark chat screen with a model chip, a
 * bubble message list, a rounded composer, and a small round
 * overflow button carrying the utility actions (share debug log,
 * check for updates, auto pulse). The app name shows once, in the
 * system app bar; there is no second heading inside the page.
 *
 * The first-run model pick and privacy step live in
 * OnboardingActivity, launched from here when no model is chosen
 * and none is downloaded yet.
 *
 * This activity is only UI and Android platform calls. All logic
 * (settings, pulses, the model catalog, downloads, updates) lives
 * in the Rust core behind Core. All colors and sizes come from
 * UiTheme; the message bubbles come from ChatLog.
 */
public class MainActivity extends Activity {
    private TextView status;
    private TextView chip;
    private ChatLog chatLog;
    private TextView currentReply;
    private EditText input;
    private Button sendBtn;
    private Button dlBtn;
    private ProgressBar progress;
    private LlamaBridge bridge;
    private boolean modelReady = false;
    private boolean busy = false;
    private Updater updater;
    private Button installUpdateBtn;
    private File pendingUpdateApk;
    // Launch update pop-up state: shown at most once per launch,
    // and held back while the onboarding flow is in front.
    private boolean updatePromptShown = false;
    private boolean onboardingShowing = false;
    private String pendingPromptName;
    private String pendingPromptNotes;
    private ModelEntry selected;
    private final List<ModelEntry> models = new ArrayList<>();
    private Button chooseBtn;
    private static final int REQ_ONBOARDING = 7;
    private volatile boolean animating = false;
    private boolean animRunning = false;
    private int animDots = 0;

    private void runUpdateCheck() {
        updater = new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) { setStatus(msg); }
            @Override public void onUpToDate() {
                diag("update check: up to date");
            }
            @Override public void onUpdateReady(File apk, String versionName) {
                diag("update ready: " + versionName + " at " + apk.getAbsolutePath());
                pendingUpdateApk = apk;
                installUpdateBtn.setText("Install update " + versionName);
                installUpdateBtn.setVisibility(View.VISIBLE);
                setStatus("Update " + versionName + " downloaded. Tap Install update.");
            }
        });
        updater.check();
    }

    // The launch check: info only, no download. An available
    // update announces itself in a pop-up (UpdatePrompt); "Update
    // now" there runs runUpdateCheck(), the same full flow as the
    // menu item. Up to date and failures stay silent here: both
    // land in the diagnostics log and nowhere else.
    private void runAutoUpdateCheck() {
        Updater info = new Updater(this, new Updater.Callback() {
            @Override public void onStatus(String msg) { }
            @Override public void onUpdateReady(File apk, String versionName) { }
            @Override public void onUpToDate() { }
        });
        info.fetchInfo(new Updater.InfoCallback() {
            @Override public void onInfo(boolean available, String versionName, String notes) {
                if (!available) {
                    diag("update check: up to date");
                    return;
                }
                diag("update available: " + versionName);
                pendingPromptName = versionName;
                pendingPromptNotes = notes;
                showPendingUpdatePrompt();
            }
            @Override public void onInfoError(String error) {
                diag("update check failed: " + error);
            }
        });
    }

    // Show the held pop-up once this launch, and only while the
    // chat home is the screen in front. While onboarding is up,
    // the prompt waits in the pending fields and
    // onActivityResult calls this again.
    private void showPendingUpdatePrompt() {
        if (updatePromptShown || pendingPromptName == null) return;
        if (onboardingShowing || isFinishing()) return;
        updatePromptShown = true;
        final String name = pendingPromptName;
        final String notes = pendingPromptNotes == null ? "" : pendingPromptNotes;
        pendingPromptName = null;
        pendingPromptNotes = null;
        UpdatePrompt.show(this, name, notes,
            () -> {
                diag("update pop-up: update now for " + name);
                runUpdateCheck();
            },
            () -> diag("update pop-up: later for " + name));
    }

    // Diagnostics: every step and failure lands in diag.log on the
    // phone (written by the Rust core). The Share debug log menu
    // item sends it wherever David picks. The native bridge keeps
    // last-step.txt current, including a CRASH note if the engine
    // itself dies.
    private File diagFile() { return new File(getFilesDir(), "diag.log"); }
    private File stepFile() { return new File(getFilesDir(), "last-step.txt"); }

    private void diag(String msg) {
        Core.nativeDiag(msg);
    }

    private String readFile(File f) {
        try {
            return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
        } catch (Exception e) {
            return "";
        }
    }

    // The chip names the current model, or its state when there is
    // no model yet.
    private void refreshChip() {
        if (chip == null) return;
        if (selected == null) {
            chip.setText("No model");
        } else if (modelReady) {
            chip.setText(selected.title + " - on this phone");
        } else {
            chip.setText(selected.title);
        }
    }

    // The overflow menu carries the utility actions that used to be
    // stacked buttons on the face.
    private void showMenu(View anchor) {
        PopupMenu menu = new PopupMenu(this, anchor);
        menu.getMenu().add(0, 1, 0, "Share debug log");
        menu.getMenu().add(0, 2, 0, "Check for updates");
        menu.getMenu().add(0, 3, 0,
            "Auto pulse: " + (Core.nativePulseIsOn() ? "ON" : "OFF"));
        menu.setOnMenuItemClickListener(item -> {
            switch (item.getItemId()) {
                case 1: shareDebugLog(); return true;
                case 2:
                    setStatus("Checking for updates...");
                    runUpdateCheck();
                    return true;
                case 3: togglePulse(); return true;
                default: return false;
            }
        });
        menu.show();
    }

    private void shareDebugLog() {
        String body = "Last step: " + readFile(stepFile()) + "\n\n" + readFile(diagFile());
        android.content.Intent send = new android.content.Intent(android.content.Intent.ACTION_SEND);
        send.setType("text/plain");
        send.putExtra(android.content.Intent.EXTRA_SUBJECT, "AlphaAide debug log");
        send.putExtra(android.content.Intent.EXTRA_TEXT, body);
        startActivity(android.content.Intent.createChooser(send, "Send debug log"));
    }

    private void togglePulse() {
        boolean on = !Core.nativePulseIsOn();
        Core.nativePulseSetOn(on);
        diag("pulse switch set to " + on);
        if (on) Core.nativePulse("pulse_on");
        setStatus("Auto pulse: " + (on ? "ON" : "OFF"));
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        Thread.setDefaultUncaughtExceptionHandler((t, e) -> {
            diag("JAVA CRASH: " + e);
            android.os.Process.killProcess(android.os.Process.myPid());
        });
        diag("app start, android " + android.os.Build.VERSION.RELEASE
            + ", device " + android.os.Build.MODEL);
        String lastStep = readFile(stepFile());
        if (lastStep.startsWith("CRASH")) {
            diag("previous run: " + lastStep);
        }

        models.addAll(ModelCatalog.load(this));

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        // Header row: only the overflow button, small and round at
        // the right edge. The app name itself shows once, in the
        // system app bar.
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.RIGHT);
        TextView menuBtn = UiTheme.text(this, UiTheme.TEXT_GLYPH, UiTheme.COLOR_TEXT, true);
        menuBtn.setText("\u2026");
        menuBtn.setGravity(Gravity.CENTER);
        menuBtn.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int menuSize = UiTheme.dp(this, UiTheme.MENU_BTN);
        menuBtn.setLayoutParams(new LinearLayout.LayoutParams(menuSize, menuSize));
        menuBtn.setOnClickListener(v -> showMenu(v));
        header.addView(menuBtn);
        root.addView(header);

        // Model chip under the title: names the brain or its state.
        chip = UiTheme.text(this, UiTheme.TEXT_CHIP, UiTheme.COLOR_TEXT, false);
        chip.setBackground(UiTheme.pill(this, UiTheme.COLOR_SURFACE));
        int chipPad = UiTheme.dp(this, 8);
        chip.setPadding(chipPad * 2, chipPad, chipPad * 2, chipPad);
        LinearLayout.LayoutParams chipLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        chipLp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        chip.setLayoutParams(chipLp);
        root.addView(chip);

        status = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        LinearLayout.LayoutParams statusLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        statusLp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        status.setLayoutParams(statusLp);
        root.addView(status);

        dlBtn = UiTheme.primaryButton(this, "Download model (2.7 GB)");
        root.addView(dlBtn);

        chooseBtn = UiTheme.secondaryButton(this, "Choose a model");
        chooseBtn.setVisibility(View.GONE);
        chooseBtn.setOnClickListener(v -> launchOnboarding(true));
        root.addView(chooseBtn);

        installUpdateBtn = UiTheme.primaryButton(this, "Install update");
        installUpdateBtn.setVisibility(View.GONE);
        installUpdateBtn.setOnClickListener(v -> {
            if (pendingUpdateApk != null && updater != null) {
                diag("installing update from " + pendingUpdateApk.getAbsolutePath());
                updater.install(pendingUpdateApk);
            }
        });
        root.addView(installUpdateBtn);

        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setMax(1000);
        progress.setVisibility(View.GONE);
        progress.setProgressTintList(
            android.content.res.ColorStateList.valueOf(UiTheme.COLOR_ACCENT));
        root.addView(progress);

        chatLog = new ChatLog(this);
        root.addView(chatLog.view(), new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        // Composer: rounded field, accent send button.
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        input = new EditText(this);
        input.setHint("Say something");
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setBackground(UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
        int inPad = UiTheme.dp(this, 14);
        input.setPadding(inPad, inPad, inPad, inPad);
        row.addView(input, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        sendBtn = UiTheme.primaryButton(this, "Send");
        sendBtn.setEnabled(false);
        LinearLayout.LayoutParams sendLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        sendLp.setMargins(UiTheme.dp(this, UiTheme.GAP), 0, 0, 0);
        sendBtn.setLayoutParams(sendLp);
        row.addView(sendBtn);
        root.addView(row);

        setContentView(root);

        if (lastStep.startsWith("CRASH")) {
            setStatus("Heads up: last run crashed. " + lastStep + ". The Share debug log item in the menu sends me the details.");
        }
        // A complete model on the phone, or a partial one to
        // resume, means the app goes straight to work. Anything
        // else is a first run: hand over to the onboarding flow.
        resolveSelection();
        refreshChip();
        if (hasCompleteModel() || hasPartialModel()) {
            enterFromState(false);
        } else {
            selected = null;
            refreshChip();
            dlBtn.setVisibility(View.GONE);
            launchOnboarding(false);
        }

        if (android.os.Build.VERSION.SDK_INT >= 33
            && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
                != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 1);
        }

        dlBtn.setOnClickListener(v -> startDownload());
        sendBtn.setOnClickListener(v -> sendMessage());

        diag("auto update check on start");
        runAutoUpdateCheck();

        Core.nativePulse("app_start");
        startHeartbeat();
    }

    // A thin alive-pulse on a named interval while the app is open.
    // Core.nativePulse is a no-op while the switch is off.
    private boolean heartbeatStarted = false;
    private void startHeartbeat() {
        if (heartbeatStarted) return;
        heartbeatStarted = true;
        status.postDelayed(new Runnable() {
            @Override public void run() {
                Core.nativePulse("pulse");
                status.postDelayed(this, Core.nativeHeartbeatMs());
            }
        }, Core.nativeHeartbeatMs());
    }

    private File modelFile() {
        return new File(getFilesDir(),
            selected != null ? selected.fileName : "unused");
    }

    // Pick the model to use from what is already on the phone. The
    // Rust core resolves the saved choice against what is actually
    // downloaded (complete files first, then a partial to resume)
    // and hands back the winning file name, or "" for none.
    private void resolveSelection() {
        String saved = getPreferences(MODE_PRIVATE).getString("model_file", null);
        String chosen = Core.nativeResolveSelection(saved == null ? "" : saved);
        selected = null;
        if (chosen != null && !chosen.isEmpty()) {
            for (ModelEntry e : models) {
                if (e.fileName.equals(chosen)) {
                    selected = e;
                    return;
                }
            }
        }
    }

    // Entry state resolution. Used on first create and again when
    // the onboarding flow returns: a complete model loads, a
    // partial one resumes, and anything else leaves the chat home
    // in no-model mode with the Choose a model button showing.
    private boolean hasCompleteModel() {
        if (selected == null) return false;
        File model = modelFile();
        return model.exists() && model.length() == selected.bytes;
    }

    private boolean hasPartialModel() {
        if (selected == null) return false;
        File part = new File(getFilesDir(), selected.fileName + ".part");
        return part.exists() && part.length() > 0;
    }

    private void enterFromState(boolean afterOnboarding) {
        resolveSelection();
        refreshChip();
        if (hasCompleteModel()) {
            dlBtn.setVisibility(View.GONE);
            chooseBtn.setVisibility(View.GONE);
            setStatus("Model on phone (" + selected.title + "). Loading it...");
            loadStarted = true;
            loadModel();
        } else if (hasPartialModel()) {
            File part = new File(getFilesDir(), selected.fileName + ".part");
            dlBtn.setText("Resume download");
            dlBtn.setVisibility(View.VISIBLE);
            chooseBtn.setVisibility(View.GONE);
            setStatus("Part of the " + selected.title + " model is already here (" + (part.length() / 1_000_000)
                + " MB). Resuming where it left off.");
            startDownload();
        } else {
            dlBtn.setVisibility(View.GONE);
            selected = null;
            refreshChip();
            chooseBtn.setVisibility(View.VISIBLE);
            if (afterOnboarding) {
                setStatus("No model loaded. Everything else still works. Tap Choose a model whenever you are ready.");
            }
        }
    }

    private void launchOnboarding(boolean pickOnly) {
        onboardingShowing = true;
        Intent i = new Intent(this, OnboardingActivity.class);
        i.putExtra(OnboardingActivity.EXTRA_PICK_ONLY, pickOnly);
        startActivityForResult(i, REQ_ONBOARDING);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_ONBOARDING) {
            onboardingShowing = false;
            enterFromState(true);
            showPendingUpdatePrompt();
        }
    }

    private void setStatus(String s) {
        runOnUiThread(() -> status.setText(s));
    }

    private final android.os.Handler poller = new android.os.Handler(android.os.Looper.getMainLooper());
    private boolean loadStarted = false;

    private void startDownload() {
        String fn = modelFile().getName();
        diag("download requested, model=" + fn + ", part bytes="
            + (new File(getFilesDir(), fn + ".part").exists()
                ? new File(getFilesDir(), fn + ".part").length() : 0));
        dlBtn.setEnabled(false);
        progress.setVisibility(View.VISIBLE);
        android.content.Intent svc = new android.content.Intent(this, DownloadService.class);
        if (selected != null) {
            svc.putExtra("url", selected.url);
            svc.putExtra("fileName", selected.fileName);
            svc.putExtra("bytes", selected.bytes);
        }
        if (android.os.Build.VERSION.SDK_INT >= 26) startForegroundService(svc);
        else startService(svc);
        pollDownload();
    }

    private void pollDownload() {
        poller.postDelayed(() -> {
            long done = DownloadService.doneBytes;
            long total = DownloadService.totalBytes;
            if (total > 0) progress.setProgress((int) (done * 1000 / total));
            switch (DownloadService.state) {
                case "downloading":
                    setStatus("Downloading: " + (done / 1_000_000) + " of "
                        + (total / 1_000_000) + " MB"
                        + (DownloadService.detail.isEmpty() ? "" : " (" + DownloadService.detail + ")")
                        + ". You can turn the screen off, it keeps going.");
                    pollDownload();
                    break;
                case "done":
                    diag("service reports download done");
                    progress.setVisibility(View.GONE);
                    dlBtn.setVisibility(View.GONE);
                    setStatus("Download done. Loading the model...");
                    if (!loadStarted) { loadStarted = true; loadModel(); }
                    break;
                case "failed":
                    diag("service reports FAILED: " + DownloadService.detail);
                    setStatus("Download stopped: " + DownloadService.detail);
                    progress.setVisibility(View.GONE);
                    dlBtn.setEnabled(true);
                    dlBtn.setText("Resume download");
                    break;
                default:
                    pollDownload();
            }
        }, 600);
    }

    private void loadModel() {
        diag("load start");
        new Thread(() -> {
            try {
                bridge = new LlamaBridge();
                bridge.nativeSetDiagPath(stepFile().getAbsolutePath());
                boolean ok = bridge.nativeLoad(modelFile().getAbsolutePath(), 4096, 4);
                diag("load result ok=" + ok);
                modelReady = ok;
                Core.nativePulse(ok ? "load_ok" : "load_error");
                setStatus(ok ? "Ready. The brain is on this phone now. Say hello."
                             : "Model failed to load.");
                runOnUiThread(() -> { refreshChip(); sendBtn.setEnabled(ok); });
            } catch (Throwable t) {
                diag("load ERROR: " + t);
                Core.nativePulse("load_error");
                setStatus("Load error: " + t.getMessage());
            }
        }).start();
    }

    // The thinking animation: animated dots in the status line
    // while the model is inside its think block (or has not
    // produced any visible answer yet). The think text itself
    // never reaches the chat: pieces arriving from the bridge are
    // already think-filtered by the Rust core.
    private void startThinkAnim() {
        if (animRunning) return;
        animRunning = true;
        animating = true;
        animDots = 0;
        status.post(new Runnable() {
            @Override public void run() {
                if (!animating) { animRunning = false; return; }
                StringBuilder sb = new StringBuilder("Thinking");
                for (int i = 0; i < animDots % 4; i++) sb.append('.');
                animDots++;
                status.setText(sb.toString());
                status.postDelayed(this, 400);
            }
        });
    }

    private void stopThinkAnim() { animating = false; }

    private void renderReply(StringBuilder visible) {
        if (currentReply != null) currentReply.setText(visible.toString());
        chatLog.scrollToBottom();
    }

    private void sendMessage() {
        if (!modelReady || busy) return;
        String text = input.getText().toString().trim();
        if (text.isEmpty()) return;
        input.setText("");
        busy = true;
        sendBtn.setEnabled(false);
        chatLog.addUser(text);
        currentReply = chatLog.addAssistant();

        StringBuilder visible = new StringBuilder();
        java.util.concurrent.atomic.AtomicBoolean firstVisible = new java.util.concurrent.atomic.AtomicBoolean(false);
        bridge.setTokenListener(piece -> {
            if (!piece.isEmpty()) {
                visible.append(piece);
                if (firstVisible.compareAndSet(false, true)) {
                    stopThinkAnim();
                    runOnUiThread(() -> setStatus("Answering..."));
                }
                runOnUiThread(() -> renderReply(visible));
            }
        });
        startThinkAnim();
        new Thread(() -> {
            diag("generate start, chars=" + text.length());
            boolean ok = bridge.nativeGenerate(
                text.getBytes(StandardCharsets.UTF_8), Core.nativeMaxTokens());
            diag("generate result ok=" + ok + ", thought=" + Core.nativeLastGenerateThought());
            Core.nativePulse(ok ? "generate_ok" : "generate_error");
            runOnUiThread(() -> {
                stopThinkAnim();
                renderReply(visible);
                if (!ok && currentReply != null) currentReply.append("\n[generation failed]");
                setStatus("Ready. The brain is on this phone now. Say hello.");
                sendBtn.setEnabled(true);
            });
            busy = false;
        }).start();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (bridge != null) {
            try { bridge.nativeFree(); } catch (Throwable ignored) {}
        }
    }
}

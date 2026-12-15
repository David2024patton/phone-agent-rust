package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Phase 1 quick build: download the model inside the app, load it,
 * hold a streaming chat on the phone itself. Nothing leaves the
 * device after the one download.
 *
 * This activity is only UI and Android platform calls. All logic
 * (settings, pulses, the model catalog, downloads, updates) lives
 * in the Rust core behind Core.
 */
public class MainActivity extends Activity {
    private TextView status;
    private TextView transcript;
    private ScrollView scroller;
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
    private ModelEntry selected;
    private final List<ModelEntry> models = new ArrayList<>();
    private LinearLayout chooser;
    private Button chooseBtn;
    private Button pulseBtn;
    private volatile boolean animating = false;
    private boolean animRunning = false;
    private int animDots = 0;
    private String replyBase = "";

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

    // Diagnostics: every step and failure lands in diag.log on the
    // phone (written by the Rust core). The Share button sends it
    // wherever David picks. The native bridge keeps last-step.txt
    // current, including a CRASH note if the engine itself dies.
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

    // The model catalog, fit verdicts, and the recommended flag all
    // come from the Rust core as JSON. Java keeps only the parsed
    // holders for rendering.
    private void loadModels() {
        models.clear();
        try {
            String json = Core.nativeChooserJson(totalRamBytes());
            if (json == null || json.trim().isEmpty()) return;
            JSONArray arr = null;
            String trimmed = json.trim();
            if (trimmed.startsWith("[")) {
                arr = new JSONArray(trimmed);
            } else {
                JSONObject obj = new JSONObject(trimmed);
                arr = obj.optJSONArray("models");
                if (arr == null) arr = obj.optJSONArray("entries");
                if (arr == null) arr = obj.optJSONArray("chooser");
            }
            if (arr == null) return;
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                models.add(new ModelEntry(
                    o.optString("id", ""),
                    o.optString("title", ""),
                    o.optString("blurb", ""),
                    o.optString("url", ""),
                    o.optString("fileName", ""),
                    o.optLong("bytes", 0),
                    o.optString("sizeText", ""),
                    o.optString("fit", ""),
                    o.optBoolean("recommended", false)));
            }
        } catch (Exception e) {
            diag("chooser parse failed: " + e);
        }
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

        loadModels();

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = 32;
        root.setPadding(pad, pad, pad, pad);

        status = new TextView(this);
        status.setTextSize(15);
        root.addView(status);

        dlBtn = new Button(this);
        dlBtn.setText("Download model (2.7 GB)");
        root.addView(dlBtn);

        chooseBtn = new Button(this);
        chooseBtn.setText("Choose a model");
        chooseBtn.setVisibility(View.GONE);
        chooseBtn.setOnClickListener(v -> showChooser());
        root.addView(chooseBtn);

        chooser = buildChooser();
        chooser.setVisibility(View.GONE);
        root.addView(chooser);

        Button shareBtn = new Button(this);
        shareBtn.setText("Share debug log");
        shareBtn.setOnClickListener(v -> {
            String body = "Last step: " + readFile(stepFile()) + "\n\n" + readFile(diagFile());
            android.content.Intent send = new android.content.Intent(android.content.Intent.ACTION_SEND);
            send.setType("text/plain");
            send.putExtra(android.content.Intent.EXTRA_SUBJECT, "Phone Agent debug log");
            send.putExtra(android.content.Intent.EXTRA_TEXT, body);
            startActivity(android.content.Intent.createChooser(send, "Send debug log"));
        });
        root.addView(shareBtn);

        Button checkUpdateBtn = new Button(this);
        checkUpdateBtn.setText("Check for updates");
        checkUpdateBtn.setOnClickListener(v -> {
            setStatus("Checking for updates...");
            runUpdateCheck();
        });
        root.addView(checkUpdateBtn);

        pulseBtn = new Button(this);
        pulseBtn.setOnClickListener(v -> {
            boolean on = !Core.nativePulseIsOn();
            Core.nativePulseSetOn(on);
            pulseBtn.setText("Auto pulse: " + (on ? "ON" : "OFF"));
            diag("pulse switch set to " + on);
            if (on) Core.nativePulse("pulse_on");
        });
        pulseBtn.setText("Auto pulse: " + (Core.nativePulseIsOn() ? "ON" : "OFF"));
        root.addView(pulseBtn);

        installUpdateBtn = new Button(this);
        installUpdateBtn.setText("Install update");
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
        root.addView(progress);

        scroller = new ScrollView(this);
        transcript = new TextView(this);
        transcript.setTextSize(16);
        scroller.addView(transcript);
        root.addView(scroller, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        input = new EditText(this);
        input.setHint("Say something");
        row.addView(input, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        sendBtn = new Button(this);
        sendBtn.setText("Send");
        sendBtn.setEnabled(false);
        row.addView(sendBtn);
        root.addView(row);

        setContentView(root);

        resolveSelection();
        File model = modelFile();
        File part = selected != null
            ? new File(getFilesDir(), selected.fileName + ".part") : null;
        if (lastStep.startsWith("CRASH")) {
            setStatus("Heads up: last run crashed. " + lastStep + ". The Share debug log button sends me the details.");
        }
        if (selected != null && model.exists() && model.length() == selected.bytes) {
            dlBtn.setVisibility(View.GONE);
            setStatus("Model on phone (" + selected.title + "). Loading it...");
            loadStarted = true;
            loadModel();
        } else if (part != null && part.exists() && part.length() > 0) {
            dlBtn.setText("Resume download");
            setStatus("Part of the " + selected.title + " model is already here (" + (part.length() / 1_000_000)
                + " MB). Resuming where it left off.");
            startDownload();
        } else {
            dlBtn.setVisibility(View.GONE);
            selected = null;
            setStatus("Welcome. What model would you like to use? You can change this later.");
            showChooser();
        }

        if (android.os.Build.VERSION.SDK_INT >= 33
            && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
                != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 1);
        }

        dlBtn.setOnClickListener(v -> startDownload());
        sendBtn.setOnClickListener(v -> sendMessage());

        diag("auto update check on start");
        runUpdateCheck();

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

    // First-run chooser: plain tier cards, the size stated before
    // anything downloads, and a skip door at the bottom. The menu
    // reads the phone first: it names the device and its memory,
    // marks the biggest model that fits well as Recommended, and
    // disables models this phone cannot run. The fit verdicts and
    // the recommended flag come from the Rust core; the strings
    // below are only the display labels for those verdicts.
    private long totalRamBytes() {
        android.app.ActivityManager am =
            (android.app.ActivityManager) getSystemService(ACTIVITY_SERVICE);
        android.app.ActivityManager.MemoryInfo mi = new android.app.ActivityManager.MemoryInfo();
        am.getMemoryInfo(mi);
        return mi.totalMem;
    }

    private LinearLayout buildChooser() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);

        long ram = totalRamBytes();
        double ramGb = ram / 1_000_000_000.0;
        TextView header = new TextView(this);
        header.setTextSize(15);
        header.setText("This phone: " + android.os.Build.MODEL + ", "
            + String.format(Locale.US, "%.0f", ramGb) + " GB memory."
            + " The picks below are sized for it.");
        header.setPadding(0, 8, 0, 12);
        box.addView(header);
        diag("chooser: device " + android.os.Build.MODEL + ", ram bytes=" + ram);

        for (ModelEntry e : models) {
            Button card = new Button(this);
            String fit;
            boolean enabled = true;
            if ("comfort".equals(e.fit)) {
                fit = "Fits this phone well";
            } else if ("tight".equals(e.fit)) {
                fit = "Tight on this phone, may run slow";
            } else {
                fit = "Too big for this phone";
                enabled = false;
            }
            String title = e.title + (e.recommended ? "  (Recommended)" : "");
            card.setText(title + "\n" + e.blurb + "\n" + e.sizeText + "  -  " + fit);
            card.setEnabled(enabled);
            if (enabled) card.setOnClickListener(v -> confirmPick(e));
            box.addView(card);
        }
        TextView skip = new TextView(this);
        skip.setText("Don't want to download a model? Use the app without one for now.");
        skip.setPaintFlags(skip.getPaintFlags() | android.graphics.Paint.UNDERLINE_TEXT_FLAG);
        skip.setPadding(0, 24, 0, 8);
        skip.setOnClickListener(v -> {
            chooser.setVisibility(View.GONE);
            chooseBtn.setVisibility(View.VISIBLE);
            setStatus("No model loaded. Everything else still works. Tap Choose a model whenever you are ready.");
            diag("first run: skipped model download");
        });
        box.addView(skip);
        return box;
    }

    private void showChooser() {
        chooser.setVisibility(View.VISIBLE);
        chooseBtn.setVisibility(View.GONE);
    }

    private void confirmPick(ModelEntry e) {
        new android.app.AlertDialog.Builder(this)
            .setTitle("Download model?")
            .setMessage("This will download the model to your device. It is " + e.sizeText + " in size.")
            .setPositiveButton("Continue with download", (d, w) -> {
                selected = e;
                getPreferences(MODE_PRIVATE).edit().putString("model_file", e.fileName).apply();
                chooser.setVisibility(View.GONE);
                dlBtn.setVisibility(View.VISIBLE);
                dlBtn.setText("Download " + e.title + " (" + e.sizeText + ")");
                diag("first run: picked " + e.id);
                startDownload();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void setStatus(String s) {
        runOnUiThread(() -> status.setText(s));
    }

    private void append(String s) {
        runOnUiThread(() -> {
            transcript.append(s);
            scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
        });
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
                runOnUiThread(() -> sendBtn.setEnabled(ok));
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
    // never reaches the transcript: pieces arriving from the
    // bridge are already think-filtered by the Rust core.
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
        transcript.setText(replyBase + visible.toString());
        scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
    }

    private void sendMessage() {
        if (!modelReady || busy) return;
        String text = input.getText().toString().trim();
        if (text.isEmpty()) return;
        input.setText("");
        busy = true;
        sendBtn.setEnabled(false);
        replyBase = transcript.getText().toString()
            + "\n\nYou: " + text + "\nPhone: ";
        transcript.setText(replyBase);
        scroller.post(() -> scroller.fullScroll(View.FOCUS_DOWN));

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
                if (!ok) transcript.append("\n[generation failed]");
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

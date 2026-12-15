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

import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * Phase 1 quick build: download the model inside the app, load it,
 * hold a streaming chat on the phone itself. Nothing leaves the
 * device after the one download.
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
    private ModelCatalog.Entry selected;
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
    // phone. The Share button sends it wherever David picks. The
    // native bridge keeps last-step.txt current, including a CRASH
    // note if the engine itself dies.
    private File diagFile() { return new File(getFilesDir(), "diag.log"); }
    private File stepFile() { return new File(getFilesDir(), "last-step.txt"); }

    private void diag(String msg) {
        try {
            String ts = new SimpleDateFormat("HH:mm:ss", Locale.US).format(new Date());
            String line = ts + " " + msg + "\n";
            try (FileOutputStream fos = new FileOutputStream(diagFile(), true)) {
                fos.write(line.getBytes(StandardCharsets.UTF_8));
            }
        } catch (Exception ignored) {}
    }

    private String readFile(File f) {
        try {
            return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
        } catch (Exception e) {
            return "";
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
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
            boolean on = !Telemetry.isOn(this);
            Telemetry.setOn(this, on);
            pulseBtn.setText("Auto pulse: " + (on ? "ON" : "OFF"));
            diag("pulse switch set to " + on);
            if (on) Telemetry.send(this, "pulse_on");
        });
        pulseBtn.setText("Auto pulse: " + (Telemetry.isOn(this) ? "ON" : "OFF"));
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

        Telemetry.send(this, "app_start");
        startHeartbeat();
    }

    // A thin alive-pulse on a named interval while the app is open.
    // Telemetry.send is a no-op while the switch is off.
    private boolean heartbeatStarted = false;
    private void startHeartbeat() {
        if (heartbeatStarted) return;
        heartbeatStarted = true;
        status.postDelayed(new Runnable() {
            @Override public void run() {
                Telemetry.send(MainActivity.this, "pulse");
                status.postDelayed(this, AppConfig.HEARTBEAT_MS);
            }
        }, AppConfig.HEARTBEAT_MS);
    }

    private File modelFile() {
        return new File(getFilesDir(),
            selected != null ? selected.fileName : ModelRef.FILE_NAME);
    }

    // Pick the model to use from what is already on the phone: the
    // saved choice first, then any complete download (biggest
    // first), then any partial download to resume.
    private void resolveSelection() {
        String saved = getPreferences(MODE_PRIVATE).getString("model_file", null);
        if (saved != null) {
            ModelCatalog.Entry e = ModelCatalog.byFileName(saved);
            if (e != null) {
                File f = new File(getFilesDir(), e.fileName);
                File p = new File(getFilesDir(), e.fileName + ".part");
                if ((f.exists() && f.length() == e.bytes) || (p.exists() && p.length() > 0)) {
                    selected = e;
                    return;
                }
            }
        }
        for (int i = ModelCatalog.ALL.length - 1; i >= 0; i--) {
            ModelCatalog.Entry e = ModelCatalog.ALL[i];
            File f = new File(getFilesDir(), e.fileName);
            if (f.exists() && f.length() == e.bytes) { selected = e; return; }
        }
        for (ModelCatalog.Entry e : ModelCatalog.ALL) {
            File p = new File(getFilesDir(), e.fileName + ".part");
            if (p.exists() && p.length() > 0) { selected = e; return; }
        }
        selected = null;
    }

    // First-run chooser: plain tier cards, the size stated before
    // anything downloads, and a skip door at the bottom. The menu
    // reads the phone first: it names the device and its memory,
    // marks the biggest model that fits well as Recommended, and
    // disables models this phone cannot run.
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
            + String.format(java.util.Locale.US, "%.0f", ramGb) + " GB memory."
            + " The picks below are sized for it.");
        header.setPadding(0, 8, 0, 12);
        box.addView(header);
        diag("chooser: device " + android.os.Build.MODEL + ", ram bytes=" + ram);

        // The recommended pick is the biggest model that fits well.
        ModelCatalog.Entry recommended = null;
        for (ModelCatalog.Entry e : ModelCatalog.ALL) {
            if (e.bytes <= ram * AppConfig.FIT_COMFORT) recommended = e;
        }

        for (ModelCatalog.Entry e : ModelCatalog.ALL) {
            Button card = new Button(this);
            String fit;
            boolean enabled = true;
            if (e.bytes <= ram * AppConfig.FIT_COMFORT) {
                fit = "Fits this phone well";
            } else if (e.bytes <= ram * AppConfig.FIT_TIGHT) {
                fit = "Tight on this phone, may run slow";
            } else {
                fit = "Too big for this phone";
                enabled = false;
            }
            String title = e.title + (e == recommended ? "  (Recommended)" : "");
            card.setText(title + "\n" + e.blurb + "\n" + e.sizeText() + "  -  " + fit);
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

    private void confirmPick(ModelCatalog.Entry e) {
        new android.app.AlertDialog.Builder(this)
            .setTitle("Download model?")
            .setMessage("This will download the model to your device. It is " + e.sizeText() + " in size.")
            .setPositiveButton("Continue with download", (d, w) -> {
                selected = e;
                getPreferences(MODE_PRIVATE).edit().putString("model_file", e.fileName).apply();
                chooser.setVisibility(View.GONE);
                dlBtn.setVisibility(View.VISIBLE);
                dlBtn.setText("Download " + e.title + " (" + e.sizeText() + ")");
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
        String fn = selected != null ? selected.fileName : ModelRef.FILE_NAME;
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
                Telemetry.send(this, ok ? "load_ok" : "load_error");
                setStatus(ok ? "Ready. The brain is on this phone now. Say hello."
                             : "Model failed to load.");
                runOnUiThread(() -> sendBtn.setEnabled(ok));
            } catch (Throwable t) {
                diag("load ERROR: " + t);
                Telemetry.send(this, "load_error");
                setStatus("Load error: " + t.getMessage());
            }
        }).start();
    }

    // The thinking animation: animated dots in the status line
    // while the model is inside its think block (or has not
    // produced any visible answer yet). The think text itself
    // never reaches the transcript.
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

        ThinkFilter filter = new ThinkFilter();
        StringBuilder visible = new StringBuilder();
        java.util.concurrent.atomic.AtomicBoolean firstVisible = new java.util.concurrent.atomic.AtomicBoolean(false);
        bridge.setTokenListener(piece -> {
            String add = filter.feed(piece);
            if (!add.isEmpty()) {
                visible.append(add);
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
                text.getBytes(StandardCharsets.UTF_8), AppConfig.MAX_TOKENS);
            String tail = filter.flush();
            if (!tail.isEmpty()) visible.append(tail);
            diag("generate result ok=" + ok + ", thought=" + filter.everThought());
            Telemetry.send(this, ok ? "generate_ok" : "generate_error");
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

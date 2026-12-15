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

        File model = modelFile();
        File part = new File(getFilesDir(), ModelRef.FILE_NAME + ".part");
        if (lastStep.startsWith("CRASH")) {
            setStatus("Heads up: last run crashed. " + lastStep + ". The Share debug log button sends me the details.");
        }
        if (model.exists() && model.length() > 1_000_000_000L) {
            dlBtn.setVisibility(View.GONE);
            setStatus("Model on phone. Loading it...");
            loadStarted = true;
            loadModel();
        } else if (part.exists() && part.length() > 0) {
            dlBtn.setText("Resume download");
            setStatus("Part of the model is already here (" + (part.length() / 1_000_000)
                + " MB). Resuming where it left off.");
            startDownload();
        } else {
            setStatus("No model yet. Download it once, then everything runs on this phone.");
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
    }

    private File modelFile() {
        return new File(getFilesDir(), ModelRef.FILE_NAME);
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
        diag("download requested, part bytes="
            + (new File(getFilesDir(), ModelRef.FILE_NAME + ".part").exists()
                ? new File(getFilesDir(), ModelRef.FILE_NAME + ".part").length() : 0));
        dlBtn.setEnabled(false);
        progress.setVisibility(View.VISIBLE);
        android.content.Intent svc = new android.content.Intent(this, DownloadService.class);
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
                setStatus(ok ? "Ready. The brain is on this phone now. Say hello."
                             : "Model failed to load.");
                runOnUiThread(() -> sendBtn.setEnabled(ok));
            } catch (Throwable t) {
                diag("load ERROR: " + t);
                setStatus("Load error: " + t.getMessage());
            }
        }).start();
    }

    private void sendMessage() {
        if (!modelReady || busy) return;
        String text = input.getText().toString().trim();
        if (text.isEmpty()) return;
        input.setText("");
        busy = true;
        sendBtn.setEnabled(false);
        append("\n\nYou: " + text + "\nPhone: ");
        bridge.setTokenListener(piece -> append(piece));
        new Thread(() -> {
            diag("generate start, chars=" + text.length());
            boolean ok = bridge.nativeGenerate(text, 512);
            diag("generate result ok=" + ok);
            if (!ok) append("\n[generation failed]");
            busy = false;
            runOnUiThread(() -> sendBtn.setEnabled(true));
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

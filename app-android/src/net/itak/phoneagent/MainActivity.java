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
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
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
    private static final String MODEL_URL =
        "https://huggingface.co/tpnlabs/Qwen3.5-4B-SOMPOA-heresy-v2-TPN-GGUF/resolve/main/Qwen3.5-4B-SOMPOA-heresy-v2-Q4_K_M.gguf";
    private static final String MODEL_NAME = "model-q4_k_m.gguf";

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
        if (lastStep.startsWith("CRASH")) {
            setStatus("Heads up: last run crashed. " + lastStep + ". The Share debug log button sends me the details.");
        }
        if (model.exists() && model.length() > 1_000_000_000L) {
            dlBtn.setVisibility(View.GONE);
            setStatus("Model on phone. Loading it...");
            loadModel();
        } else {
            setStatus("No model yet. Download it once, then everything runs on this phone.");
        }

        dlBtn.setOnClickListener(v -> downloadModel());
        sendBtn.setOnClickListener(v -> sendMessage());
    }

    private File modelFile() {
        return new File(getFilesDir(), MODEL_NAME);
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

    private void downloadModel() {
        diag("download start");
        dlBtn.setEnabled(false);
        progress.setVisibility(View.VISIBLE);
        new Thread(() -> {
            File out = modelFile();
            File tmp = new File(getFilesDir(), MODEL_NAME + ".part");
            try {
                String url = MODEL_URL;
                HttpURLConnection conn = null;
                for (int hop = 0; hop < 6; hop++) {
                    conn = (HttpURLConnection) new URL(url).openConnection();
                    conn.setInstanceFollowRedirects(false);
                    conn.setConnectTimeout(30000);
                    conn.setReadTimeout(60000);
                    int code = conn.getResponseCode();
                    if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                        url = conn.getHeaderField("Location");
                        conn.disconnect();
                        continue;
                    }
                    break;
                }
                long total = conn.getContentLengthLong();
                try (InputStream in = conn.getInputStream();
                     FileOutputStream fos = new FileOutputStream(tmp)) {
                    byte[] buf = new byte[1 << 16];
                    long done = 0;
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        fos.write(buf, 0, n);
                        done += n;
                        if (total > 0) {
                            final int p = (int) (done * 1000 / total);
                            final long mb = done / 1_000_000;
                            runOnUiThread(() -> {
                                progress.setProgress(p);
                                status.setText("Downloading: " + mb + " MB");
                            });
                        }
                    }
                }
                if (!tmp.renameTo(out)) throw new Exception("rename failed");
                diag("download done, bytes=" + out.length());
                runOnUiThread(() -> {
                    progress.setVisibility(View.GONE);
                    dlBtn.setVisibility(View.GONE);
                    setStatus("Download done. Loading the model...");
                });
                loadModel();
            } catch (Exception e) {
                diag("download FAILED: " + e);
                setStatus("Download failed: " + e.getMessage());
                runOnUiThread(() -> {
                    dlBtn.setEnabled(true);
                    progress.setVisibility(View.GONE);
                });
            }
        }).start();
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

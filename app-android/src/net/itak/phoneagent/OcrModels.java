package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * The documents module's OCR models (core/27-documents):
 * two ONNX files, the CRAFT text detector and the
 * English recognizer, that live as plain files in the
 * app's ocr-models folder, never inside the APK.
 *
 * David's rule for models the harness needs: they
 * download themselves in the background after install,
 * with no switch and no user action. App calls
 * ensureAsync at startup, and the knowledge import
 * calls it again when a document first needs OCR and
 * the files are not here yet (the quiet retry). A
 * download counts as done only when the file's SHA-256
 * matches the pin in the settings, read through
 * Core.nativeDocumentsConfigJson; a file that fails
 * the check is deleted, never trusted.
 *
 * The transfer mirrors the model download values in
 * core/01-config (download_max_attempts,
 * download_retry_sleep_ms, connect and read timeouts,
 * download_buffer_bytes), the same way DownloadService
 * mirrors them for its link imports.
 */
public final class OcrModels {
    private OcrModels() {}

    /** The folder under the app files dir that holds
     *  the two model files. */
    public static final String DIR_NAME = "ocr-models";

    // Transfer settings, mirroring the model download
    // values in core/01-config.
    private static final int MAX_ATTEMPTS = 30;
    private static final long RETRY_SLEEP_MS = 5_000L;
    private static final int CONNECT_TIMEOUT_MS = 30_000;
    private static final int READ_TIMEOUT_MS = 60_000;
    private static final int BUFFER_BYTES = 1 << 16;

    private static final AtomicBoolean RUNNING =
        new AtomicBoolean(false);

    /** The models folder, created when missing. */
    public static File dir(Context ctx) {
        File dir = new File(ctx.getFilesDir(), DIR_NAME);
        if (!dir.exists()) dir.mkdirs();
        return dir;
    }

    /** The documents config from the Rust core, or
     *  null when it cannot be read or documents are
     *  turned off. */
    private static JSONObject config() {
        try {
            String json = Core.nativeDocumentsConfigJson();
            if (json == null || json.isEmpty()) return null;
            JSONObject cfg = new JSONObject(json);
            if (!cfg.optBoolean("enabled", false)) return null;
            return cfg;
        } catch (Throwable t) {
            return null;
        }
    }

    /** True when both model files are in place. A
     *  fast existence check for callers deciding what
     *  to pass the extract and OCR wires; the hash
     *  proof happens inside ensure. */
    public static boolean isReady(Context ctx) {
        JSONObject cfg = config();
        if (cfg == null) return false;
        File dir = dir(ctx);
        File detector = new File(dir, cfg.optString("detectorFile", ""));
        File recognizer = new File(dir, cfg.optString("recognizerFile", ""));
        return detector.isFile() && detector.length() > 0
            && recognizer.isFile() && recognizer.length() > 0;
    }

    /** The models folder's absolute path when ready,
     *  else null. This is the string the extract and
     *  OCR wires take. */
    public static String readyDirPath(Context ctx) {
        return isReady(ctx) ? dir(ctx).getAbsolutePath() : null;
    }

    /**
     * Make sure the models are on the phone, on a
     * background thread, once at a time. Called at app
     * start and again when a document first needs OCR.
     * Every outcome is a diag line; nothing here ever
     * blocks or prompts the user.
     */
    public static void ensureAsync(final Context ctx) {
        if (!RUNNING.compareAndSet(false, true)) return;
        final Context app = ctx.getApplicationContext();
        Thread t = new Thread(() -> {
            try {
                ensure(app);
            } catch (Throwable ignored) {
                // Provisioning never takes the app down;
                // the next need retries quietly.
            } finally {
                RUNNING.set(false);
            }
        }, "ocr-models");
        t.setDaemon(true);
        t.start();
    }

    /** The synchronous provisioning pass. */
    private static void ensure(Context ctx) {
        JSONObject cfg = config();
        if (cfg == null) return;
        File dir = dir(ctx);
        boolean detectorOk = ensureOne(dir,
            cfg.optString("detectorUrl", ""),
            cfg.optString("detectorFile", ""),
            cfg.optString("detectorSha256", ""));
        boolean recognizerOk = ensureOne(dir,
            cfg.optString("recognizerUrl", ""),
            cfg.optString("recognizerFile", ""),
            cfg.optString("recognizerSha256", ""));
        if (detectorOk && recognizerOk) {
            Core.nativeDiag("documents: OCR models in place");
        } else {
            Core.nativeDiag("documents: OCR models not ready yet"
                + " (detector " + (detectorOk ? "ok" : "missing")
                + ", recognizer " + (recognizerOk ? "ok" : "missing")
                + "); will retry when a document needs them");
        }
    }

    /** One model file: present and hash true, or
     *  downloaded, hash checked, and renamed into
     *  place. */
    private static boolean ensureOne(File dir, String url,
                                     String fileName, String sha256) {
        if (url.isEmpty() || fileName.isEmpty() || sha256.isEmpty()) {
            return false;
        }
        File dest = new File(dir, fileName);
        if (dest.isFile() && sha256Of(dest).equalsIgnoreCase(sha256)) {
            return true;
        }
        File part = new File(dir, fileName + ".part");
        for (int attempt = 1; attempt <= MAX_ATTEMPTS; attempt++) {
            try {
                download(url, part);
                String got = sha256Of(part);
                if (got.equalsIgnoreCase(sha256)) {
                    if (dest.exists()) dest.delete();
                    if (part.renameTo(dest)) {
                        Core.nativeDiag("documents: OCR model downloaded"
                            + " and verified: " + fileName);
                        return true;
                    }
                } else {
                    Core.nativeDiag("documents: OCR model download failed"
                        + " its hash check, deleting it: " + fileName);
                    part.delete();
                }
            } catch (Exception e) {
                Core.nativeDiag("documents: OCR model download dropped ("
                    + e.getClass().getSimpleName() + "), resuming: "
                    + fileName);
            }
            if (attempt < MAX_ATTEMPTS) {
                try {
                    Thread.sleep(RETRY_SLEEP_MS);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    return false;
                }
            }
        }
        return false;
    }

    /** One full transfer of a URL into a file. */
    private static void download(String urlText, File part)
            throws Exception {
        HttpURLConnection conn = null;
        try {
            conn = (HttpURLConnection) new URL(urlText).openConnection();
            conn.setConnectTimeout(CONNECT_TIMEOUT_MS);
            conn.setReadTimeout(READ_TIMEOUT_MS);
            int code = conn.getResponseCode();
            if (code != HttpURLConnection.HTTP_OK) {
                throw new Exception("HTTP " + code);
            }
            try (InputStream in = conn.getInputStream();
                 FileOutputStream out = new FileOutputStream(part, false)) {
                byte[] buf = new byte[BUFFER_BYTES];
                int n;
                while ((n = in.read(buf)) >= 0) {
                    out.write(buf, 0, n);
                }
            }
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    /** A file's SHA-256 as lowercase hex, or an empty
     *  string when it cannot be read. */
    private static String sha256Of(File f) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            try (InputStream in = new FileInputStream(f)) {
                byte[] buf = new byte[BUFFER_BYTES];
                int n;
                while ((n = in.read(buf)) >= 0) {
                    md.update(buf, 0, n);
                }
            }
            byte[] digest = md.digest();
            StringBuilder sb = new StringBuilder(digest.length * 2);
            for (byte b : digest) sb.append(String.format("%02x", b));
            return sb.toString();
        } catch (Exception e) {
            return "";
        }
    }
}

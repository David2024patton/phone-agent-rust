package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONObject;

import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.RandomAccessFile;
import java.net.HttpURLConnection;
import java.net.URL;

/**
 * Self-update from the public releases feed. The app reads a small
 * version.json from David2024patton/phone-agent-releases, compares
 * version codes, downloads the new APK with the same resume logic
 * as the model download, and hands it to the system installer.
 * Android always asks the user to confirm the install; no app can
 * skip that without device-owner rights.
 */
public class Updater {
    public static final String FEED_URL =
        "https://raw.githubusercontent.com/David2024patton/phone-agent-releases/main/version.json";

    public interface Callback {
        void onStatus(String msg);
        void onUpdateReady(File apk, String versionName);
        void onUpToDate();
    }

    private final Activity activity;
    private final Callback cb;
    private final Handler ui = new Handler(Looper.getMainLooper());

    public Updater(Activity activity, Callback cb) {
        this.activity = activity;
        this.cb = cb;
    }

    private void status(String msg) { ui.post(() -> cb.onStatus(msg)); }

    public void check() {
        new Thread(() -> {
            try {
                String body = fetchText(FEED_URL);
                JSONObject j = new JSONObject(body);
                long latest = j.getLong("versionCode");
                long mine = activity.getPackageManager()
                    .getPackageInfo(activity.getPackageName(), 0).getLongVersionCode();
                if (latest > mine) {
                    String name = j.optString("versionName", "");
                    String apkUrl = j.getString("apkUrl");
                    long bytes = j.optLong("bytes", 0);
                    status("Update " + name + " found. Downloading it in the background.");
                    File apk = downloadApk(apkUrl, bytes);
                    ui.post(() -> cb.onUpdateReady(apk, name));
                } else {
                    ui.post(cb::onUpToDate);
                }
            } catch (Exception e) {
                status("Update check failed: " + e.getMessage());
            }
        }).start();
    }

    private String fetchText(String urlStr) throws Exception {
        String url = urlStr;
        for (int hop = 0; hop < 6; hop++) {
            HttpURLConnection conn = (HttpURLConnection) new URL(url).openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(20000);
            conn.setReadTimeout(30000);
            int code = conn.getResponseCode();
            if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                url = conn.getHeaderField("Location");
                conn.disconnect();
                continue;
            }
            if (code != 200) throw new Exception("HTTP " + code);
            try (InputStream in = conn.getInputStream()) {
                java.io.ByteArrayOutputStream bos = new java.io.ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0) bos.write(buf, 0, n);
                return bos.toString("UTF-8");
            }
        }
        throw new Exception("too many redirects");
    }

    private File downloadApk(String apkUrl, long expected) throws Exception {
        File dir = new File(activity.getFilesDir(), "updates");
        if (!dir.exists()) dir.mkdirs();
        File part = new File(dir, "update.apk.part");
        File out = new File(dir, "update.apk");
        for (int attempt = 1; attempt <= 30; attempt++) {
            long have = part.exists() ? part.length() : 0;
            if (expected > 0 && have >= expected) break;
            try {
                if (downloadOnce(apkUrl, part, have, expected)) break;
            } catch (Exception e) {
                if (attempt == 30) throw e;
                Thread.sleep(4000);
            }
        }
        if (expected > 0 && (!part.exists() || part.length() != expected)) {
            throw new Exception("update download incomplete");
        }
        if (out.exists()) out.delete();
        if (!part.renameTo(out)) throw new Exception("rename failed");
        return out;
    }

    private boolean downloadOnce(String apkUrl, File part, long have, long expected) throws Exception {
        String url = apkUrl;
        HttpURLConnection conn = null;
        for (int hop = 0; hop < 6; hop++) {
            conn = (HttpURLConnection) new URL(url).openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(30000);
            conn.setReadTimeout(60000);
            if (have > 0) conn.setRequestProperty("Range", "bytes=" + have + "-");
            int code = conn.getResponseCode();
            if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                url = conn.getHeaderField("Location");
                conn.disconnect();
                continue;
            }
            break;
        }
        int code = conn.getResponseCode();
        boolean append;
        if (code == 206) append = have > 0;
        else if (code == 200) { append = false; have = 0; }
        else throw new Exception("HTTP " + code);
        long total = expected > 0 ? expected : have + Math.max(0, conn.getContentLengthLong());
        long done = have;
        long last = 0;
        try (InputStream in = conn.getInputStream();
             RandomAccessFile raf = new RandomAccessFile(part, "rw")) {
            raf.seek(append ? have : 0);
            if (!append) raf.setLength(0);
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) {
                raf.write(buf, 0, n);
                done += n;
                long now = System.currentTimeMillis();
                if (now - last > 1000) {
                    last = now;
                    final long d = done, t = total;
                    status("Downloading update: " + (d / 1_000_000) + " of " + (t / 1_000_000) + " MB");
                }
            }
        }
        return expected > 0 ? done >= expected : true;
    }

    /** Hands the APK to the system installer. The user taps Install. */
    public void install(File apk) {
        try {
            PackageInstaller pi = activity.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(activity.getPackageName());
            int sessionId = pi.createSession(params);
            try (PackageInstaller.Session session = pi.openSession(sessionId)) {
                try (OutputStream os = session.openWrite("update", 0, apk.length());
                     InputStream in = new java.io.FileInputStream(apk)) {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
                    session.fsync(os);
                }
                Intent intent = new Intent(activity, UpdateReceiver.class);
                android.app.PendingIntent pending = android.app.PendingIntent.getBroadcast(
                    activity, sessionId, intent,
                    android.app.PendingIntent.FLAG_UPDATE_CURRENT
                        | android.app.PendingIntent.FLAG_MUTABLE);
                session.commit(pending.getIntentSender());
            }
        } catch (Exception e) {
            status("Install failed to start: " + e.getMessage());
        }
    }
}

package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Build;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

import org.json.JSONObject;

/** Thin automatic debug pulses to our own collector.
 *
 *  A pulse is small on purpose: the event name, the app version,
 *  the device, the native step marker, and the tail of the on-device
 *  diag log. Never chat content, never anything personal. If the
 *  collector is unreachable the pulse waits in a capped on-device
 *  queue and rides along with the next successful send
 *  (store and forward). The whole thing sits behind the pulse_on
 *  settings switch. */
public final class Telemetry {
    private static final ExecutorService IO = Executors.newSingleThreadExecutor();
    private static final String PREFS = "telemetry";

    private Telemetry() {}

    public static boolean isOn(Context ctx) {
        return prefs(ctx).getBoolean("pulse_on", true);
    }

    public static void setOn(Context ctx, boolean on) {
        prefs(ctx).edit().putBoolean("pulse_on", on).apply();
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    public static String installId(Context ctx) {
        String id = prefs(ctx).getString("install_id", null);
        if (id == null) {
            id = UUID.randomUUID().toString();
            prefs(ctx).edit().putString("install_id", id).apply();
        }
        return id;
    }

    /** Queue one event and try to flush the queue. Safe to call
     *  from any thread; a no-op when the switch is off. */
    public static void send(Context ctx, String event) {
        if (!isOn(ctx)) return;
        final Context app = ctx.getApplicationContext();
        IO.execute(() -> {
            try {
                JSONObject p = new JSONObject();
                p.put("id", installId(app));
                p.put("ts", System.currentTimeMillis());
                p.put("event", event);
                try {
                    p.put("app", app.getPackageManager()
                        .getPackageInfo(app.getPackageName(), 0).versionName);
                } catch (Exception ignored) {}
                p.put("device", Build.MODEL);
                p.put("android", Build.VERSION.RELEASE);
                p.put("step", readText(new File(app.getFilesDir(), "last-step.txt"), 300));
                p.put("diag", tail(new File(app.getFilesDir(), "diag.log"),
                    AppConfig.DIAG_TAIL_LINES, AppConfig.DIAG_TAIL_CHARS));
                appendQueue(app, p.toString());
                flush(app);
            } catch (Exception ignored) {}
        });
    }

    private static File queueFile(Context ctx) {
        return new File(ctx.getFilesDir(), "pulse-queue.txt");
    }

    private static synchronized void appendQueue(Context ctx, String line) throws Exception {
        List<String> lines = readQueue(ctx);
        lines.add(line);
        while (lines.size() > AppConfig.QUEUE_CAP) lines.remove(0);
        writeQueue(ctx, lines);
    }

    private static List<String> readQueue(Context ctx) throws Exception {
        List<String> lines = new ArrayList<>();
        File f = queueFile(ctx);
        if (!f.exists()) return lines;
        try (BufferedReader r = new BufferedReader(new InputStreamReader(
                new FileInputStream(f), StandardCharsets.UTF_8))) {
            String l;
            while ((l = r.readLine()) != null) if (!l.isEmpty()) lines.add(l);
        }
        return lines;
    }

    private static void writeQueue(Context ctx, List<String> lines) throws Exception {
        try (FileOutputStream fos = new FileOutputStream(queueFile(ctx))) {
            for (String l : lines) fos.write((l + "\n").getBytes(StandardCharsets.UTF_8));
        }
    }

    private static synchronized void flush(Context ctx) {
        List<String> lines;
        try { lines = readQueue(ctx); } catch (Exception e) { return; }
        int sent = 0;
        for (String line : lines) {
            if (post(line)) sent++;
            else break;
        }
        if (sent > 0) {
            try { writeQueue(ctx, new ArrayList<>(lines.subList(sent, lines.size()))); }
            catch (Exception ignored) {}
        }
    }

    private static boolean post(String body) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(AppConfig.PULSE_URL).openConnection();
            c.setRequestMethod("POST");
            c.setConnectTimeout(5000);
            c.setReadTimeout(5000);
            c.setDoOutput(true);
            c.setRequestProperty("Content-Type", "application/json");
            c.setRequestProperty("X-Pulse-Key", AppConfig.PULSE_KEY);
            byte[] b = body.getBytes(StandardCharsets.UTF_8);
            c.setFixedLengthStreamingMode(b.length);
            try (OutputStream os = c.getOutputStream()) { os.write(b); }
            return c.getResponseCode() == 200;
        } catch (Exception e) {
            return false;
        } finally {
            if (c != null) c.disconnect();
        }
    }

    private static String readText(File f, int cap) {
        try {
            byte[] b = java.nio.file.Files.readAllBytes(f.toPath());
            String s = new String(b, StandardCharsets.UTF_8).trim();
            return s.length() > cap ? s.substring(s.length() - cap) : s;
        } catch (Exception e) {
            return "";
        }
    }

    private static String tail(File f, int maxLines, int maxChars) {
        try {
            List<String> lines = new ArrayList<>();
            try (BufferedReader r = new BufferedReader(new InputStreamReader(
                    new FileInputStream(f), StandardCharsets.UTF_8))) {
                String l;
                while ((l = r.readLine()) != null) lines.add(l);
            }
            int from = Math.max(0, lines.size() - maxLines);
            StringBuilder sb = new StringBuilder();
            for (int i = from; i < lines.size(); i++) {
                if (sb.length() > 0) sb.append('\n');
                sb.append(lines.get(i));
            }
            String s = sb.toString();
            return s.length() > maxChars ? s.substring(s.length() - maxChars) : s;
        } catch (Exception e) {
            return "";
        }
    }
}

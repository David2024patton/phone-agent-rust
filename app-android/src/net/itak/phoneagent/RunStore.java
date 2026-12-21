package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * The run store: one JSON file at filesDir/runs.json holding
 * every agent run record (newest first), the set of thread ids
 * that are Code threads, and the last context assembly JSON per
 * thread (the Context sheet reads it through lastAssemblyJson).
 * Writes are atomic: the whole document goes to a temp file and
 * is renamed over the store, the pattern the other on-disk
 * stores in this app use. Every failure logs through the diag
 * channel in plain words and reads as an empty result, never an
 * exception to a caller.
 *
 * One record's shape:
 * {runId, threadId, code, state, mode, startedMs, endedMs,
 *  stepsUsed, plan: [{title, proof}], toolEvents: [{name,
 *  arguments, result}], groups: [{name, count}], verification,
 *  report, thought, durationMs, compaction: {atMs, foldedCount,
 *  attempts, outcome, note} or absent, failClass, failMessage}
 * States: running, waiting_approval, paused, done, failed,
 * stopped, interrupted.
 */
public final class RunStore {
    private RunStore() {}

    public static final String FILE_NAME = "runs.json";
    public static final String TEMP_FILE_NAME = "runs.json.tmp";

    public static final String STATE_RUNNING = "running";
    public static final String STATE_WAITING = "waiting_approval";
    public static final String STATE_PAUSED = "paused";
    public static final String STATE_DONE = "done";
    public static final String STATE_FAILED = "failed";
    public static final String STATE_STOPPED = "stopped";
    public static final String STATE_INTERRUPTED = "interrupted";

    /** In-memory assembly cache, mirrored to disk beside the
     *  records so a restored thread still has its assembly. */
    private static final Map<String, String> ASSEMBLY_MEM =
        new HashMap<String, String>();
    private static long idCounter = 0;

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    private static File storeFile(Context ctx) {
        return new File(ctx.getFilesDir(), FILE_NAME);
    }

    private static synchronized JSONObject readAll(Context ctx) {
        try {
            File f = storeFile(ctx);
            if (!f.isFile()) return new JSONObject();
            FileInputStream in = new FileInputStream(f);
            try {
                java.io.ByteArrayOutputStream buf =
                    new java.io.ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int n;
                while ((n = in.read(chunk)) != -1) buf.write(chunk, 0, n);
                String text = new String(buf.toByteArray(),
                    StandardCharsets.UTF_8).trim();
                if (text.isEmpty()) return new JSONObject();
                return new JSONObject(text);
            } finally {
                in.close();
            }
        } catch (Exception e) {
            diag("run store: read failed ("
                + e.getClass().getSimpleName() + "), treating as empty");
            return new JSONObject();
        }
    }

    private static synchronized void writeAll(Context ctx, JSONObject root) {
        try {
            File tmp = new File(ctx.getFilesDir(), TEMP_FILE_NAME);
            FileOutputStream out = new FileOutputStream(tmp);
            try {
                out.write(root.toString().getBytes(StandardCharsets.UTF_8));
            } finally {
                out.close();
            }
            File dest = storeFile(ctx);
            if (!tmp.renameTo(dest)) {
                // Rename over an existing file can fail on some
                // filesystems; fall back to replace-by-delete.
                if (dest.exists() && !dest.delete()) {
                    diag("run store: could not replace runs.json");
                    return;
                }
                if (!tmp.renameTo(dest)) {
                    diag("run store: rename into place failed");
                }
            }
        } catch (Exception e) {
            diag("run store: write failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    private static JSONArray recordsOf(JSONObject root) {
        JSONArray arr = root.optJSONArray("records");
        return arr == null ? new JSONArray() : arr;
    }

    /** Creates a running record for one thread and returns its id. */
    public static synchronized String create(Context ctx, String threadId,
                                             boolean code, String mode) {
        JSONObject root = readAll(ctx);
        JSONArray records = recordsOf(root);
        long now = System.currentTimeMillis();
        String id = "r" + now + "-" + (++idCounter);
        try {
            JSONObject rec = new JSONObject();
            rec.put("runId", id);
            rec.put("threadId", threadId == null ? "" : threadId);
            rec.put("code", code);
            rec.put("state", STATE_RUNNING);
            rec.put("mode", mode == null ? "act" : mode);
            rec.put("startedMs", now);
            rec.put("endedMs", 0);
            rec.put("stepsUsed", 0);
            rec.put("plan", new JSONArray());
            rec.put("toolEvents", new JSONArray());
            rec.put("groups", new JSONArray());
            rec.put("verification", "");
            rec.put("report", "");
            rec.put("thought", false);
            rec.put("durationMs", 0);
            JSONArray next = new JSONArray();
            next.put(rec);
            for (int i = 0; i < records.length(); i++) next.put(records.get(i));
            root.put("records", next);
            writeAll(ctx, root);
            return id;
        } catch (Exception e) {
            diag("run store: create failed (" + e.getClass().getSimpleName() + ")");
            return id;
        }
    }

    /** Whole-record replace by run id; an unknown id is appended. */
    public static synchronized void update(Context ctx, JSONObject record) {
        if (record == null) return;
        String id = record.optString("runId", "");
        if (id.isEmpty()) {
            diag("run store: update refused, record has no runId");
            return;
        }
        JSONObject root = readAll(ctx);
        JSONArray records = recordsOf(root);
        JSONArray next = new JSONArray();
        boolean replaced = false;
        try {
            for (int i = 0; i < records.length(); i++) {
                JSONObject old = records.optJSONObject(i);
                if (old != null && id.equals(old.optString("runId", ""))) {
                    next.put(record);
                    replaced = true;
                } else if (old != null) {
                    next.put(old);
                }
            }
            if (!replaced) {
                JSONArray withNew = new JSONArray();
                withNew.put(record);
                for (int i = 0; i < next.length(); i++) withNew.put(next.get(i));
                next = withNew;
            }
            root.put("records", next);
            writeAll(ctx, root);
        } catch (Exception e) {
            diag("run store: update failed (" + e.getClass().getSimpleName() + ")");
        }
    }

    /** The record with this run id, or null. */
    public static JSONObject byId(Context ctx, String runId) {
        if (runId == null) return null;
        JSONArray records = recordsOf(readAll(ctx));
        for (int i = 0; i < records.length(); i++) {
            JSONObject r = records.optJSONObject(i);
            if (r != null && runId.equals(r.optString("runId", ""))) return r;
        }
        return null;
    }

    /** The newest record for one thread, or null when it has none. */
    public static JSONObject forThread(Context ctx, String threadId) {
        if (threadId == null || threadId.isEmpty()) return null;
        JSONArray records = recordsOf(readAll(ctx));
        for (int i = 0; i < records.length(); i++) {
            JSONObject r = records.optJSONObject(i);
            if (r != null && threadId.equals(r.optString("threadId", ""))) return r;
        }
        return null;
    }

    /** The newest record per thread, keyed by thread id. */
    public static Map<String, JSONObject> latestForThreads(Context ctx) {
        Map<String, JSONObject> out = new LinkedHashMap<String, JSONObject>();
        JSONArray records = recordsOf(readAll(ctx));
        for (int i = 0; i < records.length(); i++) {
            JSONObject r = records.optJSONObject(i);
            if (r == null) continue;
            String tid = r.optString("threadId", "");
            if (!tid.isEmpty() && !out.containsKey(tid)) out.put(tid, r);
        }
        return out;
    }

    public static boolean isCodeThread(Context ctx, String threadId) {
        if (threadId == null || threadId.isEmpty()) return false;
        try {
            JSONArray ids = readAll(ctx).optJSONArray("codeThreads");
            if (ids == null) return false;
            for (int i = 0; i < ids.length(); i++) {
                if (threadId.equals(ids.optString(i, ""))) return true;
            }
        } catch (Exception e) {
            diag("run store: code thread read failed");
        }
        return false;
    }

    public static void markCodeThread(Context ctx, String threadId) {
        if (threadId == null || threadId.isEmpty()) return;
        if (isCodeThread(ctx, threadId)) return;
        JSONObject root = readAll(ctx);
        try {
            JSONArray ids = root.optJSONArray("codeThreads");
            if (ids == null) ids = new JSONArray();
            ids.put(threadId);
            root.put("codeThreads", ids);
            writeAll(ctx, root);
        } catch (Exception e) {
            diag("run store: mark code thread failed");
        }
    }

    /** The last assembly JSON stored for a thread, or "" when none. */
    public static String lastAssemblyJson(Context ctx, String threadId) {
        if (threadId == null || threadId.isEmpty()) return "";
        synchronized (ASSEMBLY_MEM) {
            String hit = ASSEMBLY_MEM.get(threadId);
            if (hit != null) return hit;
        }
        try {
            JSONObject map = readAll(ctx).optJSONObject("assemblies");
            if (map != null) {
                String v = map.optString(threadId, "");
                if (!v.isEmpty()) {
                    synchronized (ASSEMBLY_MEM) { ASSEMBLY_MEM.put(threadId, v); }
                }
                return v;
            }
        } catch (Exception e) {
            diag("run store: assembly read failed");
        }
        return "";
    }

    public static void putAssemblyJson(Context ctx, String threadId, String json) {
        if (threadId == null || threadId.isEmpty() || json == null) return;
        synchronized (ASSEMBLY_MEM) { ASSEMBLY_MEM.put(threadId, json); }
        JSONObject root = readAll(ctx);
        try {
            JSONObject map = root.optJSONObject("assemblies");
            if (map == null) map = new JSONObject();
            map.put(threadId, json);
            root.put("assemblies", map);
            writeAll(ctx, root);
        } catch (Exception e) {
            diag("run store: assembly write failed");
        }
    }

    /**
     * Any record left in a live state by a dead process becomes
     * interrupted, with its end time set. Called from App.onCreate.
     */
    public static synchronized void sweepInterrupted(Context ctx) {
        JSONObject root = readAll(ctx);
        JSONArray records = recordsOf(root);
        long now = System.currentTimeMillis();
        int swept = 0;
        try {
            for (int i = 0; i < records.length(); i++) {
                JSONObject r = records.optJSONObject(i);
                if (r == null) continue;
                String s = r.optString("state", "");
                if (STATE_RUNNING.equals(s) || STATE_WAITING.equals(s)
                        || STATE_PAUSED.equals(s)) {
                    r.put("state", STATE_INTERRUPTED);
                    r.put("endedMs", now);
                    long started = r.optLong("startedMs", 0);
                    if (started > 0) r.put("durationMs", now - started);
                    swept++;
                }
            }
            if (swept > 0) {
                root.put("records", records);
                writeAll(ctx, root);
                diag("run store: swept " + swept + " interrupted run(s)");
            }
        } catch (Exception e) {
            diag("run store: sweep failed (" + e.getClass().getSimpleName() + ")");
        }
    }

    /** A fresh record object for a run id already created here. */
    public static JSONObject freshRecord(String runId, String threadId,
                                         boolean code, String mode,
                                         long startedMs) {
        JSONObject rec = new JSONObject();
        try {
            rec.put("runId", runId);
            rec.put("threadId", threadId == null ? "" : threadId);
            rec.put("code", code);
            rec.put("state", STATE_RUNNING);
            rec.put("mode", mode == null ? "act" : mode);
            rec.put("startedMs", startedMs);
            rec.put("endedMs", 0);
            rec.put("stepsUsed", 0);
            rec.put("plan", new JSONArray());
            rec.put("toolEvents", new JSONArray());
            rec.put("groups", new JSONArray());
            rec.put("verification", "");
            rec.put("report", "");
            rec.put("thought", false);
            rec.put("durationMs", 0);
        } catch (Exception ignored) {}
        return rec;
    }
}

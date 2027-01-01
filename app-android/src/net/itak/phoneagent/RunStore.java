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
 *  attempts, outcome, note} or absent, failClass, failMessage,
 *  currentStep, stepStartedMs, heartbeatMs, lastStep,
 *  interruptedNote, childrenNote, compactionNoProgressCount,
 *  children: [runId], resumedFromRun or absent,
 *  parentRun or absent, usageRows: [{input, cached,
 *  cache_write, reported, cache_read_cost?, input_cost?}]
 *  or absent (0.36.145: one row per model request that
 *  reported a usage split; the reply's cache pill reads
 *  them)}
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
            rec.put("currentStep", 0);
            rec.put("stepStartedMs", 0);
            rec.put("heartbeatMs", now);
            rec.put("lastStep", 0);
            rec.put("interruptedNote", "");
            rec.put("compactionNoProgressCount", 0);
            rec.put("children", new JSONArray());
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

    /** Every record in the store, newest first, as the
     *  records array of the store document. The morning
     *  brief (Phase 21 step 2) reads its run facts and its
     *  waiting approvals from this; it is a read only, the
     *  brief never writes a run record. */
    public static JSONArray allRecords(Context ctx) {
        return recordsOf(readAll(ctx));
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
        setCodeThread(ctx, threadId, true);
    }

    /** Set or clear a thread's Code mode (0.36.131: the
     *  per-conversation mode switch writes through this
     *  one path, so a thread's mode can move both ways).
     *  One write of the codeThreads array: the id is
     *  present exactly when the thread is a Code thread.
     *  A call that would change nothing writes nothing. */
    public static void setCodeThread(Context ctx, String threadId,
                                     boolean code) {
        if (threadId == null || threadId.isEmpty()) return;
        if (isCodeThread(ctx, threadId) == code) return;
        JSONObject root = readAll(ctx);
        try {
            JSONArray ids = root.optJSONArray("codeThreads");
            JSONArray next = new JSONArray();
            if (ids != null) {
                for (int i = 0; i < ids.length(); i++) {
                    String id = ids.optString(i, "");
                    if (!threadId.equals(id)) next.put(id);
                }
            }
            if (code) next.put(threadId);
            root.put("codeThreads", next);
            writeAll(ctx, root);
        } catch (Exception e) {
            diag("run store: set code thread failed");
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

    /** The newest interrupted record for one thread, skipping
     *  the given run id (a run just created on that thread),
     *  or null when the thread has no interrupted record. The
     *  resume link in AgentRunner.start reads this. */
    public static JSONObject latestInterruptedForThread(Context ctx,
            String threadId, String excludeRunId) {
        if (threadId == null || threadId.isEmpty()) return null;
        JSONArray records = recordsOf(readAll(ctx));
        for (int i = 0; i < records.length(); i++) {
            JSONObject r = records.optJSONObject(i);
            if (r == null) continue;
            if (!threadId.equals(r.optString("threadId", ""))) continue;
            if (!STATE_INTERRUPTED.equals(r.optString("state", ""))) continue;
            if (excludeRunId != null
                    && excludeRunId.equals(r.optString("runId", ""))) continue;
            return r;
        }
        return null;
    }

    /**
     * Any record left in a live state by a dead process becomes
     * interrupted, with its end time set and its last step
     * named. Called from App.onCreate.
     *
     * Paused records are NOT swept: a paused run is parked on
     * purpose by its owner, not abandoned, and its checkpoint
     * resume offer still applies when the thread is reopened.
     * Sweeping it would mark a deliberate park as a death.
     *
     * Second pass: a parent whose listed child was swept to
     * interrupted without a report gets a childrenNote naming
     * that, so the vanished child is surfaced on the parent's
     * own record, not only on the child's.
     */
    public static synchronized void sweepInterrupted(Context ctx) {
        JSONObject root = readAll(ctx);
        JSONArray records = recordsOf(root);
        long now = System.currentTimeMillis();
        int swept = 0;
        boolean changed = false;
        try {
            for (int i = 0; i < records.length(); i++) {
                JSONObject r = records.optJSONObject(i);
                if (r == null) continue;
                String s = r.optString("state", "");
                if (STATE_RUNNING.equals(s) || STATE_WAITING.equals(s)) {
                    int step = r.optInt("currentStep", 0);
                    if (step > 0) r.put("lastStep", step);
                    r.put("interruptedNote", step > 0
                        ? "The app stopped during step " + step + "."
                        : "The app stopped while this run was active.");
                    r.put("state", STATE_INTERRUPTED);
                    r.put("endedMs", now);
                    long started = r.optLong("startedMs", 0);
                    if (started > 0) r.put("durationMs", now - started);
                    swept++;
                    changed = true;
                }
            }
            // Second pass: surface a reportless interrupted
            // child on each parent that lists it.
            Map<String, JSONObject> byRunId =
                new HashMap<String, JSONObject>();
            for (int i = 0; i < records.length(); i++) {
                JSONObject r = records.optJSONObject(i);
                if (r != null) byRunId.put(r.optString("runId", ""), r);
            }
            for (int i = 0; i < records.length(); i++) {
                JSONObject parent = records.optJSONObject(i);
                if (parent == null) continue;
                JSONArray children = parent.optJSONArray("children");
                if (children == null || children.length() == 0) continue;
                StringBuilder note = new StringBuilder();
                for (int j = 0; j < children.length(); j++) {
                    String childId = children.optString(j, "");
                    if (childId.isEmpty()) continue;
                    JSONObject child = byRunId.get(childId);
                    if (child == null) continue;
                    if (!STATE_INTERRUPTED.equals(
                            child.optString("state", ""))) continue;
                    if (!child.optString("report", "").isEmpty()) continue;
                    if (note.length() > 0) note.append(" ");
                    note.append("A child run, ").append(childId)
                        .append(", ended without a report.");
                }
                if (note.length() > 0
                        && !note.toString().equals(
                            parent.optString("childrenNote", ""))) {
                    parent.put("childrenNote", note.toString());
                    changed = true;
                }
            }
            if (changed) {
                root.put("records", records);
                writeAll(ctx, root);
            }
            if (swept > 0) {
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
            rec.put("currentStep", 0);
            rec.put("stepStartedMs", 0);
            rec.put("heartbeatMs", startedMs);
            rec.put("lastStep", 0);
            rec.put("interruptedNote", "");
            rec.put("compactionNoProgressCount", 0);
            rec.put("children", new JSONArray());
        } catch (Exception ignored) {}
        return rec;
    }
}

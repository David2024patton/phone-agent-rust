package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Thin Java face over the Rust saved-answers store, in the
 * same shape as ChatStore. All persistence logic (file layout,
 * validation, atomic writes, ordering) lives in the Rust core;
 * this class only builds record ids, parses the JSON the core
 * hands back into Record holders, serializes a record for
 * save, and makes sure a native failure logs through the diag
 * channel and reads as an empty or false result instead of
 * throwing.
 */
public final class SavedStore {

    private SavedStore() {}

    /** One saved answer. */
    public static final class Record {
        public String id;
        public String threadId;
        public String threadTitle;
        public String text;
        public long answeredMs;
        public long savedMs;
    }

    /**
     * The record id for one answer: the thread id and the
     * message timestamp joined by a dash. Saving the same
     * answer twice lands on the same id, so the Rust store
     * upserts one record instead of duplicating it.
     */
    public static String idFor(String threadId, long answeredMs) {
        return threadId + "-" + answeredMs;
    }

    /** Every saved answer, newest save first. */
    public static List<Record> list(Context ctx) {
        List<Record> out = new ArrayList<>();
        try {
            String json = Core.nativeListSaved();
            if (json == null || json.trim().isEmpty()) return out;
            JSONArray arr = new JSONArray(json.trim());
            for (int i = 0; i < arr.length(); i++) {
                out.add(parseRecord(arr.getJSONObject(i)));
            }
        } catch (Exception e) {
            Core.nativeDiag("saved: list failed: " + e);
        }
        return out;
    }

    /**
     * Save one answer out of a thread. The record is stamped
     * with the current time as savedMs and stored through the
     * Rust core. False when the core refused it, with the
     * reason logged.
     */
    public static boolean saveAnswer(
            Context ctx, String threadId, String threadTitle,
            String text, long answeredMs) {
        try {
            JSONObject o = new JSONObject();
            o.put("id", idFor(threadId, answeredMs));
            o.put("threadId", threadId == null ? "" : threadId);
            o.put("threadTitle", threadTitle == null ? "" : threadTitle);
            o.put("text", text == null ? "" : text);
            o.put("answeredMs", answeredMs);
            o.put("savedMs", System.currentTimeMillis());
            if (!Core.nativeSaveSaved(o.toString())) {
                Core.nativeDiag(
                    "saved: save failed for " + idFor(threadId, answeredMs));
                return false;
            }
            return true;
        } catch (Exception e) {
            Core.nativeDiag("saved: save failed: " + e);
            return false;
        }
    }

    /** Remove one saved answer. A failure only logs. */
    public static void remove(Context ctx, String id) {
        try {
            Core.nativeDeleteSaved(id);
        } catch (Exception e) {
            Core.nativeDiag("saved: delete failed for " + id + ": " + e);
        }
    }

    /** True when this answer is already saved. */
    public static boolean isSaved(Context ctx, String threadId, long answeredMs) {
        String id = idFor(threadId, answeredMs);
        for (Record r : list(ctx)) {
            if (id.equals(r.id)) return true;
        }
        return false;
    }

    /**
     * Saved answers whose text or thread title contains the
     * query, case-insensitive. An empty (or null) query
     * returns every record.
     */
    public static List<Record> search(Context ctx, String query) {
        List<Record> all = list(ctx);
        if (query == null || query.isEmpty()) return all;
        String needle = query.toLowerCase(Locale.ROOT);
        List<Record> out = new ArrayList<>();
        for (Record r : all) {
            String text = r.text == null ? "" : r.text.toLowerCase(Locale.ROOT);
            String title = r.threadTitle == null
                ? "" : r.threadTitle.toLowerCase(Locale.ROOT);
            if (text.contains(needle) || title.contains(needle)) out.add(r);
        }
        return out;
    }

    private static Record parseRecord(JSONObject o) {
        Record r = new Record();
        r.id = o.optString("id", "");
        r.threadId = o.optString("threadId", "");
        r.threadTitle = o.optString("threadTitle", "");
        r.text = o.optString("text", "");
        r.answeredMs = o.optLong("answeredMs", 0);
        r.savedMs = o.optLong("savedMs", 0);
        return r;
    }
}

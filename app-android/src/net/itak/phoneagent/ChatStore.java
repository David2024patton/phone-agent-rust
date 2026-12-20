package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Thin Java face over the Rust chat thread store. All
 * persistence logic (file layout, validation, atomic writes,
 * summary building) lives in the Rust core; this class only
 * parses the JSON the core hands back into ThreadData holders,
 * serializes a ThreadData for save, and makes sure a native
 * failure logs through the diag channel and reads as an empty
 * or null result instead of throwing.
 */
public final class ChatStore {
    public static final String DEFAULT_TITLE = "New chat";

    private ChatStore() {}

    /** One message in a thread. */
    public static final class Msg {
        public final String role;
        public final String text;
        public final long tsMs;

        public Msg(String role, String text, long tsMs) {
            this.role = role;
            this.text = text;
            this.tsMs = tsMs;
        }
    }

    /**
     * One thread. From list() the messages list is empty and
     * lastText / messageCount carry the summary; from load()
     * the messages list is filled in full.
     */
    public static final class ThreadData {
        public String id;
        public String title;
        public long createdMs;
        public long updatedMs;
        public String modelFile;
        public String lastText;
        public int messageCount;
        public boolean archived;
        public final List<Msg> messages = new ArrayList<>();
    }

    /** Summaries of every live (not archived) thread, newest first. */
    public static List<ThreadData> list(Context ctx) {
        return listFiltered(false);
    }

    /** Summaries of every archived thread, newest first. */
    public static List<ThreadData> listArchived(Context ctx) {
        return listFiltered(true);
    }

    private static List<ThreadData> listFiltered(boolean archived) {
        List<ThreadData> out = new ArrayList<>();
        try {
            String json = Core.nativeListThreads();
            if (json == null || json.trim().isEmpty()) return out;
            JSONArray arr = new JSONArray(json.trim());
            for (int i = 0; i < arr.length(); i++) {
                ThreadData t = parseSummary(arr.getJSONObject(i));
                if (t.archived == archived) out.add(t);
            }
        } catch (Exception e) {
            Core.nativeDiag("threads: list failed: " + e);
        }
        return out;
    }

    /**
     * Flip one thread's archived flag, end to end: the full
     * record is loaded so its messages survive, the flag is set,
     * and the record is saved back through the Rust store, whose
     * summary then carries the flag. False when the thread is
     * missing, with the reason logged.
     */
    public static boolean setArchived(Context ctx, String id, boolean archived) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setArchived found no thread " + id);
            return false;
        }
        full.archived = archived;
        save(ctx, full);
        return true;
    }

    /** The full thread with its messages, or null when missing. */
    public static ThreadData load(Context ctx, String id) {
        try {
            String json = Core.nativeLoadThread(id);
            if (json == null || json.trim().isEmpty()) return null;
            JSONObject o = new JSONObject(json.trim());
            ThreadData t = parseSummary(o);
            JSONArray msgs = o.optJSONArray("messages");
            if (msgs != null) {
                for (int i = 0; i < msgs.length(); i++) {
                    JSONObject m = msgs.getJSONObject(i);
                    t.messages.add(new Msg(
                        m.optString("role", ""),
                        m.optString("text", ""),
                        m.optLong("tsMs", 0)));
                }
            }
            t.messageCount = t.messages.size();
            t.lastText = t.messages.isEmpty()
                ? "" : t.messages.get(t.messages.size() - 1).text;
            return t;
        } catch (Exception e) {
            Core.nativeDiag("threads: load failed for " + id + ": " + e);
            return null;
        }
    }

    /** Serialize and store one thread through the Rust core. */
    public static void save(Context ctx, ThreadData t) {
        try {
            JSONObject o = new JSONObject();
            o.put("id", t.id == null ? "" : t.id);
            o.put("title", t.title == null ? "" : t.title);
            o.put("createdMs", t.createdMs);
            o.put("updatedMs", t.updatedMs);
            o.put("modelFile", t.modelFile == null ? "" : t.modelFile);
            o.put("archived", t.archived);
            JSONArray msgs = new JSONArray();
            for (Msg m : t.messages) {
                JSONObject mo = new JSONObject();
                mo.put("role", m.role == null ? "" : m.role);
                mo.put("text", m.text == null ? "" : m.text);
                mo.put("tsMs", m.tsMs);
                msgs.put(mo);
            }
            o.put("messages", msgs);
            if (!Core.nativeSaveThread(o.toString())) {
                Core.nativeDiag("threads: save failed for " + t.id);
            }
        } catch (Exception e) {
            Core.nativeDiag("threads: save failed for " + t.id + ": " + e);
        }
    }

    /** Remove one thread. A failure only logs. */
    public static void delete(Context ctx, String id) {
        try {
            Core.nativeDeleteThread(id);
        } catch (Exception e) {
            Core.nativeDiag("threads: delete failed for " + id + ": " + e);
        }
    }

    /**
     * A fresh, unsaved thread for the given model file. The
     * caller saves it when the first message lands.
     */
    public static ThreadData create(String modelFile) {
        long now = System.currentTimeMillis();
        ThreadData t = new ThreadData();
        t.id = "t" + now;
        t.title = DEFAULT_TITLE;
        t.createdMs = now;
        t.updatedMs = now;
        t.modelFile = modelFile == null ? "" : modelFile;
        t.lastText = "";
        t.messageCount = 0;
        return t;
    }

    /**
     * A thread title from the first user text: trimmed, internal
     * whitespace collapsed to single spaces, cut at 48 chars
     * with a trailing ellipsis when longer. Empty input gives
     * the default title.
     */
    public static String titleFor(String firstUserText) {
        if (firstUserText == null) return DEFAULT_TITLE;
        String cleaned = firstUserText.trim().replaceAll("\\s+", " ");
        if (cleaned.isEmpty()) return DEFAULT_TITLE;
        if (cleaned.length() > 48) {
            return cleaned.substring(0, 48) + "\u2026";
        }
        return cleaned;
    }

    private static ThreadData parseSummary(JSONObject o) {
        ThreadData t = new ThreadData();
        t.id = o.optString("id", "");
        t.title = o.optString("title", "");
        t.createdMs = o.optLong("createdMs", 0);
        t.updatedMs = o.optLong("updatedMs", 0);
        t.modelFile = o.optString("modelFile", "");
        t.archived = o.optBoolean("archived", false);
        t.lastText = o.optString("lastText", "");
        t.messageCount = o.optInt("messageCount", 0);
        return t;
    }
}

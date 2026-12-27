package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Thin Java face over the Rust answer-versions store
 * (KG3, 0.36.65), in the same shape as SavedStore. All
 * persistence logic (file layout, validation, atomic
 * writes, ordering, the cap prune) lives in the Rust
 * core; this class only builds record ids, parses the
 * JSON the core hands back into Version holders,
 * serializes a record for save, reads the KG3 named
 * settings through the core's config JSON, and makes
 * sure a native failure logs through the diag channel
 * and reads as an empty or false result instead of
 * throwing.
 *
 * A turn's group key is the timestamp of the user
 * message that asked the question: it ties every
 * version of that turn's answer together and to
 * nothing else. Each version carries the stamp line
 * captured when that version was produced (the
 * 0.36.61 ServedStamp law), so a version produced by
 * a different model keeps its own stamp in the
 * switcher; this class never invents a stamp, and a
 * version archived from an unstamped reply keeps an
 * empty one.
 */
public final class AnswerVersions {

    private AnswerVersions() {}

    /** One stored version of one turn's answer. */
    public static final class Version {
        public String id;
        public String threadId;
        public long groupKey;
        public String text;
        /** The producing model's stamp line, captured when
         *  this version was produced; empty when the reply
         *  carried no stamp. */
        public String stamp;
        public long answeredMs;
        public boolean current;
    }

    /** The KG3 named settings, read from the core. */
    public static final class Config {
        public boolean enabled = true;
        public long maxPerTurn = 10;
        public String regenerateLabel = "Regenerate";
        public String retryModelLabel = "Retry with another model";
        public String countFormat = "Version %1$d of %2$d";
        public String previousLabel = "Previous version";
        public String nextLabel = "Next version";
    }

    private static Config cachedConfig;

    /**
     * The record id for one version: the thread id and
     * the answer's own timestamp joined by a dash, the
     * SavedStore shape. Storing the same answer twice
     * lands on the same id, so the core upserts one
     * record instead of duplicating it.
     */
    public static String idFor(String threadId, long answeredMs) {
        return threadId + "-" + answeredMs;
    }

    /** The KG3 settings through the core's config JSON,
     *  cached for the process; defaults ride along when
     *  the read fails, and the failure is logged. */
    public static Config config(Context ctx) {
        if (cachedConfig != null) return cachedConfig;
        Config c = new Config();
        try {
            String json = Core.nativeAnswerVersionsConfigJson();
            if (json != null && !json.trim().isEmpty()) {
                JSONObject o = new JSONObject(json.trim());
                c.enabled = o.optBoolean("enabled", true);
                c.maxPerTurn = o.optLong("maxPerTurn", 10);
                c.regenerateLabel = o.optString(
                    "regenerateLabel", c.regenerateLabel);
                c.retryModelLabel = o.optString(
                    "retryModelLabel", c.retryModelLabel);
                c.countFormat = o.optString("countFormat", c.countFormat);
                c.previousLabel = o.optString(
                    "previousLabel", c.previousLabel);
                c.nextLabel = o.optString("nextLabel", c.nextLabel);
            }
        } catch (Exception e) {
            Core.nativeDiag("versions: config read failed: " + e);
        }
        cachedConfig = c;
        return c;
    }

    /**
     * One turn's versions, oldest first, the current one
     * included and flagged. Empty when the turn has no
     * stored versions.
     */
    public static List<Version> list(
            Context ctx, String threadId, long groupKey) {
        List<Version> out = new ArrayList<>();
        if (threadId == null || threadId.isEmpty()) return out;
        try {
            String json = Core.nativeListAnswerVersions(threadId, groupKey);
            if (json == null || json.trim().isEmpty()) return out;
            JSONArray arr = new JSONArray(json.trim());
            for (int i = 0; i < arr.length(); i++) {
                out.add(parseVersion(arr.getJSONObject(i)));
            }
        } catch (Exception e) {
            Core.nativeDiag("versions: list failed: " + e);
        }
        return out;
    }

    /** The version the thread currently holds for one
     *  turn, or null when no version is flagged current. */
    public static Version current(
            Context ctx, String threadId, long groupKey) {
        for (Version v : list(ctx, threadId, groupKey)) {
            if (v.current) return v;
        }
        return null;
    }

    /**
     * Record the answer a turn just produced as its
     * group's current version, with the stamp captured
     * for that turn. Called when a reply settles, so the
     * store always knows which version the thread holds
     * and what its true stamp is, across restarts.
     */
    public static boolean setCurrent(
            Context ctx, String threadId, long groupKey,
            String text, String stamp, long answeredMs) {
        try {
            JSONObject o = recordJson(
                threadId, groupKey, text, stamp, answeredMs, true);
            if (!Core.nativeSaveAnswerVersion(o.toString())) {
                Core.nativeDiag("versions: set current failed for "
                    + idFor(threadId, answeredMs));
                return false;
            }
            Core.nativePulse("answer_version_current");
            return true;
        } catch (Exception e) {
            Core.nativeDiag("versions: set current failed: " + e);
            return false;
        }
    }

    /**
     * Archive the answer a regenerate is about to
     * replace: it leaves the thread but stays reachable
     * through the switcher, with its own stamp. The core
     * prunes the group to the named cap. False when the
     * core refused the record, with the reason logged;
     * the caller must not drop the answer from the
     * thread when this returns false.
     */
    public static boolean archive(
            Context ctx, String threadId, long groupKey,
            String text, String stamp, long answeredMs) {
        try {
            JSONObject o = recordJson(
                threadId, groupKey, text, stamp, answeredMs, false);
            if (!Core.nativeArchiveAnswerVersion(o.toString())) {
                Core.nativeDiag("versions: archive failed for "
                    + idFor(threadId, answeredMs));
                return false;
            }
            Core.nativePulse("answer_version_archived");
            return true;
        } catch (Exception e) {
            Core.nativeDiag("versions: archive failed: " + e);
            return false;
        }
    }

    /**
     * Mark one stored version as its group's current
     * (the switcher picked it, so the thread now holds
     * it). False when the record is gone.
     */
    public static boolean markCurrent(Context ctx, String versionId) {
        try {
            boolean ok = Core.nativeSetCurrentAnswerVersion(versionId);
            if (ok) Core.nativePulse("answer_version_switched");
            return ok;
        } catch (Exception e) {
            Core.nativeDiag("versions: set current failed: " + e);
            return false;
        }
    }

    /** Drop every version record of a thread (the thread
     *  itself was deleted). A failure only logs. */
    public static void deleteThread(Context ctx, String threadId) {
        try {
            Core.nativeDeleteAnswerVersions(threadId);
        } catch (Exception e) {
            Core.nativeDiag(
                "versions: delete failed for " + threadId + ": " + e);
        }
    }

    private static JSONObject recordJson(
            String threadId, long groupKey, String text,
            String stamp, long answeredMs, boolean current)
            throws Exception {
        JSONObject o = new JSONObject();
        o.put("id", idFor(threadId, answeredMs));
        o.put("threadId", threadId == null ? "" : threadId);
        o.put("groupKey", groupKey);
        o.put("text", text == null ? "" : text);
        o.put("stamp", stamp == null ? "" : stamp);
        o.put("answeredMs", answeredMs);
        o.put("current", current);
        return o;
    }

    private static Version parseVersion(JSONObject o) {
        Version v = new Version();
        v.id = o.optString("id", "");
        v.threadId = o.optString("threadId", "");
        v.groupKey = o.optLong("groupKey", 0);
        v.text = o.optString("text", "");
        v.stamp = o.optString("stamp", "");
        v.answeredMs = o.optLong("answeredMs", 0);
        v.current = o.optBoolean("current", false);
        return v;
    }
}

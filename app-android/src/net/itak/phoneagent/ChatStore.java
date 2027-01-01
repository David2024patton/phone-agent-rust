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

    /**
     * The stored role of a mode switch divider, written
     * into threads by 0.36.131's in-conversation mode
     * switching. That switching was removed in 0.36.136
     * (David's order: two different screens again), so no
     * new divider is ever written. Dividers already
     * stored in a thread stay in its file, untouched,
     * and every reader treats the role as a non-message:
     * both history builders skip it, so it never reaches
     * a model, and the conversation renderer skips it,
     * so it never shows. The word itself is part of the
     * stored record now and cannot be renamed without
     * orphaning the entries already on phones.
     */
    public static final String ROLE_MODE_SWITCH = "mode_switch";

    /** True when a stored message role is a 0.36.131
     *  mode switch divider. Null and every ordinary role
     *  are not. */
    public static boolean isModeSwitchDivider(String role) {
        return ROLE_MODE_SWITCH.equals(role);
    }

    private ChatStore() {}

    /** One message in a thread. */
    public static final class Msg {
        public final String role;
        public final String text;
        public final long tsMs;
        /**
         * The speaker of this message in a crew thread
         * (Phase 22 Step 3): "david" for David's own
         * messages, the speaking Pro's id for a Pro's
         * reply, or "" in a solo thread, where the field
         * is not written at all.
         */
        public final String speaker;
        /**
         * The attachments this message carried, as the thread
         * media JSON ([{"kind","name","bytes","path"}] in the
         * MediaItems shape). Empty for a plain text message.
         * The files persist in the chat-media folder, so a
         * resend of this message carries the same media again.
         */
        public final String mediaJson;
        /**
         * The pull-in event fields (Phase 22 addendum
         * two, landing join): a crew thread note message
         * (role "system") may carry the event kind under
         * {@code kind}, the second Pro under
         * {@code targetId}, and the reason under
         * {@code reason}; the actor rides {@link #speaker}.
         * They round-trip untouched so a save through
         * this face never strips the pull-in record out
         * of a crew thread. Empty on ordinary messages,
         * where the fields are not written at all.
         */
        public final String eventKind;
        public final String eventTarget;
        public final String eventReason;
        /**
         * The per-reply model stamp (ServedStamp): the line
         * naming the model that actually produced this reply,
         * recorded by the run layer at the moment the reply
         * was appended. Empty on user messages, on harness
         * failure notes no model produced, and on every
         * message stored before 0.36.61; an empty stamp
         * renders no model line, never a borrowed one.
         */
        public final String modelLine;

        /**
         * The reply's own turn facts (0.36.144), recorded by
         * the run layer at the moment the reply was
         * appended: the usage the serving door reported
         * (prompt, completion, its own total, and the
         * cached, cache-write, and reasoning splits), the
         * door's context window, the measured duration,
         * and whether the serving door was a remote one.
         * Every count is -1 and the window 0 when the door
         * reported nothing for it, so the details sheet can
         * show the real numbers where they exist and keep
         * the honest estimate wording where they do not.
         * The fields are written only when they carry a
         * reported value, exactly like modelLine, and the
         * thread store round-trips them untouched.
         */
        public final long usageIn;
        public final long usageOut;
        public final long usageTotal;
        public final long usageCached;
        public final long usageCacheWrite;
        public final long usageReasoning;
        public final long contextTokens;
        public final long durationMs;
        public final boolean remoteDoor;

        public Msg(String role, String text, long tsMs) {
            this(role, text, tsMs, "", "");
        }

        public Msg(String role, String text, long tsMs, String mediaJson) {
            this(role, text, tsMs, mediaJson, "");
        }

        public Msg(String role, String text, long tsMs, String mediaJson,
                   String speaker) {
            this(role, text, tsMs, mediaJson, speaker, "", "", "", "");
        }

        public Msg(String role, String text, long tsMs, String mediaJson,
                   String speaker, String modelLine) {
            this(role, text, tsMs, mediaJson, speaker, "", "", "",
                modelLine);
        }

        public Msg(String role, String text, long tsMs, String mediaJson,
                   String speaker, String eventKind, String eventTarget,
                   String eventReason) {
            this(role, text, tsMs, mediaJson, speaker, eventKind,
                eventTarget, eventReason, "");
        }

        public Msg(String role, String text, long tsMs, String mediaJson,
                   String speaker, String eventKind, String eventTarget,
                   String eventReason, String modelLine) {
            this(role, text, tsMs, mediaJson, speaker, eventKind,
                eventTarget, eventReason, modelLine, -1, -1, -1, -1,
                -1, -1, 0, -1, false);
        }

        /** The full form, with the reply's turn facts
         *  (0.36.144): usage counts, the door's context
         *  window, the measured duration, and the remote
         *  flag. Every older constructor leaves them at
         *  their unreported defaults. */
        public Msg(String role, String text, long tsMs, String mediaJson,
                   String speaker, String eventKind, String eventTarget,
                   String eventReason, String modelLine,
                   long usageIn, long usageOut, long usageTotal,
                   long usageCached, long usageCacheWrite,
                   long usageReasoning, long contextTokens,
                   long durationMs, boolean remoteDoor) {
            this.role = role;
            this.text = text;
            this.tsMs = tsMs;
            this.mediaJson = mediaJson == null ? "" : mediaJson;
            this.speaker = speaker == null ? "" : speaker;
            this.eventKind = eventKind == null ? "" : eventKind;
            this.eventTarget = eventTarget == null ? "" : eventTarget;
            this.eventReason = eventReason == null ? "" : eventReason;
            this.modelLine = modelLine == null ? "" : modelLine;
            this.usageIn = usageIn;
            this.usageOut = usageOut;
            this.usageTotal = usageTotal;
            this.usageCached = usageCached;
            this.usageCacheWrite = usageCacheWrite;
            this.usageReasoning = usageReasoning;
            this.contextTokens = contextTokens;
            this.durationMs = durationMs;
            this.remoteDoor = remoteDoor;
        }

        public boolean hasMedia() {
            return !mediaJson.isEmpty() && !"[]".equals(mediaJson);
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
        public boolean pinned;
        public String projectId = "";
        public String folderId = "";
        public String providerId;
        public String modelId;
        public String systemPrompt;
        /** The per-thread NG10 thinking level word, or ""
         *  when this chat carries no pick of its own and
         *  follows the Pal seed or the global level. */
        public String thinkingLevel = "";
        /** The per-thread chosen custom level names as a
         *  JSON object string (NG10 storage for the R5
         *  custom editor; empty until R5 writes it). */
        public String thinkingCustomLevels = "";
        public String palSnapshot = "";
        /** The thread kind (Phase 22 Step 3): "crew" for a
         *  crew thread, anything else (including the empty
         *  default a pre-crew thread loads with) is a plain
         *  chat. */
        public String kind = "";
        /** The crew this thread belongs to when kind is
         *  "crew"; empty otherwise. */
        public String crewId = "";
        public String pins = "";
        /** The per-thread search depth word (NG18), or ""
         *  when this chat carries no pick of its own and
         *  follows the global chat_search_depth setting. */
        public String searchDepth = "";
        /** The per-thread image frequency word (NG18):
         *  "never", "sometimes", or "always", or "" when
         *  this chat carries no pick of its own. An empty
         *  pick is the DEFAULT word: it inherits the
         *  global chat_image_frequency setting. */
        public String imageFrequency = "";
        public String summaryOverride = "";
        /** KG5 fork provenance: the parent thread id this
         *  thread was forked from, or "" when not a fork. */
        public String forkedFrom = "";
        /** KG5: the message index in the parent the fork
         *  carried up to, or -1 when not a fork. */
        public long forkedFromIndex = -1;
        public long contextAfterMs = 0;
        /** NG15 task budget limits for this chat, set in
         *  the Context sheet's Limits tab. Zero means
         *  unlimited for each field, so a chat saved before
         *  budgets existed loads with budgets off. The cost
         *  limit is carried from birth; part 1 enforces the
         *  token and minute limits, cost enforcement is
         *  part 2. */
        public long taskLimitTokens = 0;
        public double taskLimitCostUsd = 0.0;
        public long taskLimitMinutes = 0;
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

    /**
     * Flip one thread's pinned flag, end to end like
     * setArchived: load the full record, set, save back. False
     * when the thread is missing, with the reason logged.
     */
    public static boolean setPinned(Context ctx, String id, boolean on) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setPinned found no thread " + id);
            return false;
        }
        full.pinned = on;
        save(ctx, full);
        return true;
    }

    /** KG2: assign one thread to a project and folder (empty clears). */
    public static boolean setProject(Context ctx, String id, String projectId, String folderId) {
        ThreadData full = load(ctx, id);
        if (full == null) { Core.nativeDiag("projects: assign found no thread " + id); return false; }
        full.projectId = projectId == null ? "" : projectId;
        full.folderId = folderId == null ? "" : folderId;
        save(ctx, full); return true;
    }

    /**
     * Rename one thread, end to end like setArchived. An empty
     * or all-whitespace title is refused: the refusal is logged
     * in plain words and false comes back, so a chat can never
     * end up with a blank name in the list.
     */
    public static boolean rename(Context ctx, String id, String title) {
        if (title == null || title.trim().isEmpty()) {
            Core.nativeDiag("threads: rename refused an empty title for " + id);
            return false;
        }
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: rename found no thread " + id);
            return false;
        }
        full.title = title;
        save(ctx, full);
        return true;
    }

    /**
     * Set one thread's model override, end to end like
     * setArchived. Both ids empty clears the override, so the
     * thread falls back to the app default model.
     */
    public static boolean setModelScope(
            Context ctx, String id, String providerId, String modelId) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setModelScope found no thread " + id);
            return false;
        }
        full.providerId = providerId == null ? "" : providerId;
        full.modelId = modelId == null ? "" : modelId;
        save(ctx, full);
        return true;
    }

    /**
     * Set one thread's NG10 thinking level word, end to end
     * like setArchived. An empty word clears the pick, so
     * the thread follows the Pal seed or the global level
     * again.
     */
    public static boolean setThinking(Context ctx, String id,
                                      String level) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setThinking found no thread " + id);
            return false;
        }
        full.thinkingLevel = level == null ? "" : level;
        save(ctx, full);
        return true;
    }

    /**
     * Set one thread's search depth word (NG18), end to
     * end like setThinking. An empty word clears the
     * pick, so the thread follows the global
     * chat_search_depth setting again.
     */
    public static boolean setSearchDepth(Context ctx, String id,
                                         String depth) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setSearchDepth found no thread " + id);
            return false;
        }
        full.searchDepth = depth == null ? "" : depth;
        save(ctx, full);
        return true;
    }

    /**
     * Set one thread's image frequency word (NG18), end
     * to end like setThinking. An empty word clears the
     * pick: the chat is back to DEFAULT, inheriting the
     * global chat_image_frequency setting.
     */
    public static boolean setImageFrequency(Context ctx, String id,
                                            String frequency) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag(
                "threads: setImageFrequency found no thread " + id);
            return false;
        }
        full.imageFrequency = frequency == null ? "" : frequency;
        save(ctx, full);
        return true;
    }

    /**
     * Set one thread's chosen custom thinking level for one
     * config key (NG10 R5), end to end like setThinking: the
     * pick merges into the thread's thinkingCustomLevels
     * JSON object ({key: name}); the config itself lives
     * only in the core's global store.
     */
    public static boolean setCustomLevel(Context ctx, String id,
                                         String key, String name) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setCustomLevel found no thread " + id);
            return false;
        }
        org.json.JSONObject map;
        try {
            String raw = full.thinkingCustomLevels == null
                ? "" : full.thinkingCustomLevels;
            map = raw.isEmpty() ? new org.json.JSONObject()
                : new org.json.JSONObject(raw);
        } catch (Exception e) {
            map = new org.json.JSONObject();
        }
        try {
            map.put(key, name == null ? "" : name);
        } catch (Exception ignored) {}
        full.thinkingCustomLevels = map.toString();
        save(ctx, full);
        return true;
    }

    /**
     * Set one thread's system prompt, end to end like
     * setArchived. An empty prompt clears it.
     */
    public static boolean setSystemPrompt(Context ctx, String id, String prompt) {
        ThreadData full = load(ctx, id);
        if (full == null) {
            Core.nativeDiag("threads: setSystemPrompt found no thread " + id);
            return false;
        }
        full.systemPrompt = prompt == null ? "" : prompt;
        save(ctx, full);
        return true;
    }

    /** Parse one full thread record (the load shape). */
    public static ThreadData parseFull(JSONObject o) throws Exception {
        ThreadData t = parseSummary(o);
        t.systemPrompt = o.optString("systemPrompt", "");
        t.thinkingLevel = o.optString("thinkingLevel", "");
        t.thinkingCustomLevels =
            o.optString("thinkingCustomLevels", "");
        t.palSnapshot = o.optString("palSnapshot", "");
        t.kind = o.optString("kind", "");
        t.crewId = o.optString("crewId", "");
        t.pins = o.optString("pins", "");
        t.searchDepth = o.optString("searchDepth", "");
        t.imageFrequency = o.optString("imageFrequency", "");
        t.summaryOverride = o.optString("summaryOverride", "");
        t.forkedFrom = o.optString("forkedFrom", "");
        t.forkedFromIndex = o.optLong("forkedFromIndex", -1);
        t.contextAfterMs = o.optLong("contextAfterMs", 0);
        t.taskLimitTokens = o.optLong("taskLimitTokens", 0);
        t.taskLimitCostUsd = o.optDouble("taskLimitCostUsd", 0.0);
        t.taskLimitMinutes = o.optLong("taskLimitMinutes", 0);
        JSONArray msgs = o.optJSONArray("messages");
        if (msgs != null) {
            for (int i = 0; i < msgs.length(); i++) {
                JSONObject m = msgs.getJSONObject(i);
                JSONArray media = m.optJSONArray("media");
                t.messages.add(new Msg(
                    m.optString("role", ""),
                    m.optString("text", ""),
                    m.optLong("tsMs", 0),
                    media == null ? "" : media.toString(),
                    m.optString("speaker", ""),
                    m.optString("kind", ""),
                    m.optString("targetId", ""),
                    m.optString("reason", ""),
                    m.optString("modelLine", ""),
                    m.optLong("usageIn", -1),
                    m.optLong("usageOut", -1),
                    m.optLong("usageTotal", -1),
                    m.optLong("usageCached", -1),
                    m.optLong("usageCacheWrite", -1),
                    m.optLong("usageReasoning", -1),
                    m.optLong("contextTokens", 0),
                    m.optLong("durationMs", -1),
                    m.optBoolean("remoteDoor", false)));
            }
        }
        t.messageCount = t.messages.size();
        t.lastText = t.messages.isEmpty()
            ? "" : t.messages.get(t.messages.size() - 1).text;
        return t;
    }

    /** The full thread with its messages, or null when missing. */
    public static ThreadData load(Context ctx, String id) {
        try {
            String json = Core.nativeLoadThread(id);
            if (json == null || json.trim().isEmpty()) return null;
            return parseFull(new JSONObject(json.trim()));
        } catch (Exception e) {
            Core.nativeDiag("threads: load failed for " + id + ": " + e);
            return null;
        }
    }

    /** Serialize one thread to its stored JSON shape. */
    public static String toJson(ThreadData t) throws Exception {
        JSONObject o = new JSONObject();
        o.put("id", t.id == null ? "" : t.id);
        o.put("title", t.title == null ? "" : t.title);
        o.put("createdMs", t.createdMs);
        o.put("updatedMs", t.updatedMs);
        o.put("modelFile", t.modelFile == null ? "" : t.modelFile);
        o.put("archived", t.archived);
        o.put("pinned", t.pinned);
        o.put("providerId", t.providerId == null ? "" : t.providerId);
        o.put("projectId", t.projectId == null ? "" : t.projectId);
        o.put("folderId", t.folderId == null ? "" : t.folderId);
        o.put("modelId", t.modelId == null ? "" : t.modelId);
        o.put("systemPrompt", t.systemPrompt == null ? "" : t.systemPrompt);
        o.put("thinkingLevel",
            t.thinkingLevel == null ? "" : t.thinkingLevel);
        o.put("thinkingCustomLevels",
            t.thinkingCustomLevels == null
                ? "" : t.thinkingCustomLevels);
        o.put("palSnapshot", t.palSnapshot == null ? "" : t.palSnapshot);
        if (t.kind != null && !t.kind.isEmpty()) {
            o.put("kind", t.kind);
        }
        if (t.crewId != null && !t.crewId.isEmpty()) {
            o.put("crewId", t.crewId);
        }
        o.put("pins", t.pins == null ? "" : t.pins);
        o.put("searchDepth", t.searchDepth == null ? "" : t.searchDepth);
        o.put("imageFrequency",
            t.imageFrequency == null ? "" : t.imageFrequency);
        o.put("summaryOverride",
            t.summaryOverride == null ? "" : t.summaryOverride);
        o.put("forkedFrom", t.forkedFrom == null ? "" : t.forkedFrom);
        o.put("forkedFromIndex", t.forkedFromIndex);
        o.put("contextAfterMs", t.contextAfterMs);
        o.put("taskLimitTokens", t.taskLimitTokens);
        o.put("taskLimitCostUsd", t.taskLimitCostUsd);
        o.put("taskLimitMinutes", t.taskLimitMinutes);
        JSONArray msgs = new JSONArray();
        for (Msg m : t.messages) {
            JSONObject mo = new JSONObject();
            mo.put("role", m.role == null ? "" : m.role);
            mo.put("text", m.text == null ? "" : m.text);
            mo.put("tsMs", m.tsMs);
            if (m.speaker != null && !m.speaker.isEmpty()) {
                mo.put("speaker", m.speaker);
            }
            if (m.eventKind != null && !m.eventKind.isEmpty()) {
                mo.put("kind", m.eventKind);
                mo.put("targetId",
                    m.eventTarget == null ? "" : m.eventTarget);
                mo.put("reason",
                    m.eventReason == null ? "" : m.eventReason);
            }
            if (m.modelLine != null && !m.modelLine.isEmpty()) {
                mo.put("modelLine", m.modelLine);
            }
            // The turn facts (0.36.144), written only when
            // they carry a reported value, like modelLine.
            if (m.usageIn >= 0) mo.put("usageIn", m.usageIn);
            if (m.usageOut >= 0) mo.put("usageOut", m.usageOut);
            if (m.usageTotal >= 0) {
                mo.put("usageTotal", m.usageTotal);
            }
            if (m.usageCached >= 0) {
                mo.put("usageCached", m.usageCached);
            }
            if (m.usageCacheWrite >= 0) {
                mo.put("usageCacheWrite", m.usageCacheWrite);
            }
            if (m.usageReasoning >= 0) {
                mo.put("usageReasoning", m.usageReasoning);
            }
            if (m.contextTokens > 0) {
                mo.put("contextTokens", m.contextTokens);
            }
            if (m.durationMs >= 0) {
                mo.put("durationMs", m.durationMs);
            }
            if (m.remoteDoor) mo.put("remoteDoor", true);
            if (m.hasMedia()) {
                mo.put("media", new JSONArray(m.mediaJson));
            }
            msgs.put(mo);
        }
        o.put("messages", msgs);
        return o.toString();
    }

    /** Serialize and store one thread through the Rust core. */
    public static void save(Context ctx, ThreadData t) {
        try {
            if (!Core.nativeSaveThread(toJson(t))) {
                Core.nativeDiag("threads: save failed for " + t.id);
            }
        } catch (Exception e) {
            Core.nativeDiag("threads: save failed for " + t.id + ": " + e);
        }
    }

    /** Remove one thread. A failure only logs. The
     *  thread's answer versions (KG3) go with it, so a
     *  deleted chat leaves no orphaned versions behind. */
    public static void delete(Context ctx, String id) {
        try {
            Core.nativeDeleteThread(id);
        } catch (Exception e) {
            Core.nativeDiag("threads: delete failed for " + id + ": " + e);
        }
        AnswerVersions.deleteThread(ctx, id);
    }

    /**
     * Fork a thread at one assistant message into a new
     * session (KG5): the Rust fork module copies the parent
     * record with the history up to and including the message
     * at targetIndex, under a fresh id and the fork title.
     * The parent is never written. Returns the new thread id,
     * or null when the fork was refused (the reason is in the
     * diag log).
     */
    public static String fork(Context ctx, String parentId,
                              int targetIndex) {
        try {
            long now = System.currentTimeMillis();
            String newId = "t" + now + "f" + targetIndex;
            String created = Core.nativeForkThread(
                parentId, targetIndex, newId, now);
            if (created == null || created.trim().isEmpty()) {
                Core.nativeDiag("thread_fork: fork refused for "
                    + parentId + " at " + targetIndex);
                return null;
            }
            return created;
        } catch (Exception e) {
            Core.nativeDiag("thread_fork: fork failed for "
                + parentId + ": " + e);
            return null;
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
        t.providerId = "";
        t.modelId = "";
        t.systemPrompt = "";
        t.lastText = "";
        t.messageCount = 0;
        return t;
    }

    /**
     * A fresh, unsaved crew thread for one crew (Phase 22
     * Step 3): kind "crew", the crew id stamped, and the
     * crew name as the title. The caller saves it when the
     * first message lands.
     */
    public static ThreadData createCrew(String crewId, String crewName,
                                        String modelFile) {
        ThreadData t = create(modelFile);
        t.kind = "crew";
        t.crewId = crewId == null ? "" : crewId;
        t.title = crewName == null || crewName.isEmpty()
            ? DEFAULT_TITLE : crewName;
        return t;
    }

    /** True when this thread is a crew thread. */
    public static boolean isCrew(ThreadData t) {
        return t != null && "crew".equals(t.kind)
            && t.crewId != null && !t.crewId.isEmpty();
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
        t.pinned = o.optBoolean("pinned", false);
        t.providerId = o.optString("providerId", "");
        t.projectId = o.optString("projectId", "");
        t.folderId = o.optString("folderId", "");
        t.modelId = o.optString("modelId", "");
        t.kind = o.optString("kind", "");
        t.crewId = o.optString("crewId", "");
        t.lastText = o.optString("lastText", "");
        t.messageCount = o.optInt("messageCount", 0);
        t.searchDepth = o.optString("searchDepth", "");
        t.imageFrequency = o.optString("imageFrequency", "");
        t.forkedFrom = o.optString("forkedFrom", "");
        t.forkedFromIndex = o.optLong("forkedFromIndex", -1);
        return t;
    }

    /**
     * The KG4 edit preparation: the core rule's verdict over
     * one thread, with the message_edit_* settings labels the
     * sheet and confirm dialog read.
     */
    public static final class EditPrep {
        public boolean ok;
        public String refusal = "";
        public ThreadData truncated;
        public String mediaJson = "";
        public int dropped;
        public boolean enabled;
        public String label = "Edit";
        public String sheetTitle = "Edit message";
        public String resendLabel = "Edit and resend";
        public String confirmTitle = "Edit this message?";
        public String confirmText = "";
        public String emptyRefusal = "Write a message first.";
    }

    /**
     * Ask the core to validate and prepare an edit of the
     * user message at index in t, resent with newText. On
     * ok, prep.truncated is the thread record with that
     * message and everything after it removed and the
     * compaction state cleared; the caller saves it and
     * resends. Nothing is saved here.
     */
    public static EditPrep prepareEdit(ThreadData t, int index,
                                       String newText) {
        EditPrep prep = new EditPrep();
        try {
            String json = Core.nativePrepareMessageEdit(
                toJson(t), index, newText == null ? "" : newText);
            if (json == null || json.trim().isEmpty()) {
                prep.refusal = "bad_thread";
                return prep;
            }
            JSONObject o = new JSONObject(json.trim());
            prep.enabled = o.optBoolean("enabled", false);
            prep.label = o.optString("label", prep.label);
            prep.sheetTitle = o.optString("sheetTitle", prep.sheetTitle);
            prep.resendLabel = o.optString("resendLabel", prep.resendLabel);
            prep.confirmTitle =
                o.optString("confirmTitle", prep.confirmTitle);
            prep.confirmText = o.optString("confirmText", "");
            prep.emptyRefusal =
                o.optString("emptyRefusal", prep.emptyRefusal);
            prep.ok = o.optBoolean("ok", false);
            if (!prep.ok) {
                prep.refusal = o.optString("refusal", "bad_thread");
                return prep;
            }
            prep.mediaJson = o.optString("mediaJson", "");
            prep.dropped = o.optInt("dropped", 0);
            prep.truncated = parseFull(
                new JSONObject(o.optString("threadJson", "{}")));
        } catch (Exception e) {
            Core.nativeDiag("threads: prepareEdit failed: " + e);
            prep.ok = false;
            prep.refusal = "bad_thread";
        }
        return prep;
    }
}


package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/**
 * The UI settings surface: permission rung, voice auto-send,
 * favourite and recent model files, the home mode, plan mode,
 * and the dual planning switch with its two model picks.
 * Everything
 * lives in one SharedPreferences file, every key and default is a
 * named constant here, and no other file touches the raw store.
 */
public final class UiSettings {
    private UiSettings() {}

    public static final String PREFS_FILE = "ui_settings";

    // Permission rungs, least to most trusted.
    public static final int RUNG_CONFIRM_EVERYTHING = 0;
    public static final int RUNG_CONFIRM_RISKY = 1;
    public static final int RUNG_FULL_AUTO = 2;
    public static final int RUNG_FULL_ACCESS = 3;

    public static final String[] RUNG_NAMES = {
        "Confirm everything",
        "Confirm risky actions",
        "Full auto",
        "Full access",
    };

    public static final String[] RUNG_BLURBS = {
        "Ask before each tool action, including reads.",
        "Read freely. Ask before edits and commands.",
        "Run automatically with workspace and command safeguards.",
        "Run without approvals, workspace limits or command safeguards.",
    };

    // Home modes.
    public static final int MODE_CHAT = 0;
    public static final int MODE_CODE = 1;

    // Keys.
    public static final String KEY_RUNG = "rung";
    public static final String KEY_AUTO_SEND = "auto_send";
    public static final String KEY_FAVS = "favourites";
    public static final String KEY_RECENTS = "recents";
    public static final String KEY_HOME_MODE = "home_mode";
    public static final String KEY_THINKING_ONLY = "picker_thinking_only";
    public static final String KEY_THINKING_ENABLED = "thinking_enabled";
    public static final String KEY_THINKING_THREAD_PREFIX =
        "thinking_thread_";
    public static final String KEY_LAST_OPENED_THREAD = "last_opened_thread";
    public static final String KEY_LAST_THREAD_CHAT = "last_thread_chat";
    public static final String KEY_LAST_THREAD_CODE = "last_thread_code";
    public static final String KEY_WORKSPACE_NAME = "workspace_name";
    public static final String KEY_PLAN_MODE = "plan_mode";
    public static final String KEY_DUAL_PLANNING = "dual_planning";
    public static final String KEY_PLANNING_PROVIDER = "planning_provider";
    public static final String KEY_PLANNING_MODEL = "planning_model";
    public static final String KEY_EXECUTION_PROVIDER = "execution_provider";
    public static final String KEY_EXECUTION_MODEL = "execution_model";
    public static final String KEY_ONBOARDING_DONE = "onboarding_done";
    public static final String KEY_MODEL_SEEN = "model_seen";

    /** The one workspace this build knows, until a workspace store lands. */
    public static final String DEFAULT_WORKSPACE_NAME = "App workspace";

    public static final int RECENTS_CAP = 10;

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    public static int rung(Context ctx) {
        return prefs(ctx).getInt(KEY_RUNG, RUNG_CONFIRM_RISKY);
    }

    public static void setRung(Context ctx, int rung) {
        prefs(ctx).edit().putInt(KEY_RUNG, rung).apply();
    }

    // ---- The approvals seam (Phase 7) -------------------------
    // The Rust core owns the approvals settings; the rung in
    // the prefs above is only a local mirror the run begin JSON
    // reads. Every read of the real settings goes through
    // Core.nativeApprovalsJson, every write through
    // Core.nativeSaveApprovalsJson (a partial JSON object: only
    // the fields it names change), and refreshRungFromCore
    // keeps the mirror honest so the two never disagree.

    /** The approvals settings JSON from the core, or null when
     *  the core cannot be read or does not answer. */
    public static JSONObject approvalsJson() {
        try {
            String json = Core.nativeApprovalsJson();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("approvals: settings read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /** Saves a partial approvals settings object through the
     *  core. True only when the core says the save landed. */
    public static boolean saveApprovals(JSONObject partial) {
        if (partial == null) return false;
        try {
            return Core.nativeSaveApprovalsJson(partial.toString());
        } catch (Throwable t) {
            Core.nativeDiag("approvals: settings save failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    /** Refreshes the local rung mirror from the core, so the
     *  rung the UI shows and the rung a run begins with are the
     *  rung the core holds. A failed read leaves the mirror as
     *  it stands rather than inventing a rung. */
    public static void refreshRungFromCore(Context ctx) {
        JSONObject approvals = approvalsJson();
        if (approvals == null || !approvals.has("rung")) return;
        int rung = approvals.optInt("rung", rung(ctx));
        if (rung >= 0 && rung < RUNG_NAMES.length) setRung(ctx, rung);
    }

    /** Saves a new rung through the core and, only when the
     *  core accepts it, mirrors it locally. */
    public static boolean saveRung(Context ctx, int rung) {
        JSONObject partial = new JSONObject();
        try {
            partial.put("rung", rung);
        } catch (Exception e) {
            return false;
        }
        if (!saveApprovals(partial)) return false;
        setRung(ctx, rung);
        return true;
    }

    /** The model picker's Thinking only filter, kept across opens. */
    public static boolean thinkingOnly(Context ctx) {
        return prefs(ctx).getBoolean(KEY_THINKING_ONLY, false);
    }

    public static void setThinkingOnly(Context ctx, boolean on) {
        prefs(ctx).edit().putBoolean(KEY_THINKING_ONLY, on).apply();
    }

    // ---- Thinking level (NG10, 0.36.17) ---------------------
    // The thinking control is a ladder level name now, not
    // the 0.36.4 boolean. The global pick is stored here as
    // a level word under KEY_THINKING_LEVEL; the per-thread
    // pick lives on the thread record in ChatStore beside
    // the model selection. The old boolean and the old
    // per-thread "on"/"off" pref strings migrate on first
    // read: the boolean true becomes the migration level
    // (the core's thinking_default_level setting, "high"),
    // false becomes "off", a per-thread "on" becomes the
    // migration level, and "off" stays "off"; the old keys
    // are deleted as they migrate, so no install changes
    // behavior on upgrade.

    public static final String KEY_THINKING_LEVEL = "thinking_level";

    /** The level word a pre-NG10 "on" migrates to: the
     *  core's thinking_default_level setting, read through
     *  the provider config JSON, with the setting's own
     *  default as the fallback when the core cannot be
     *  read. */
    public static String thinkingMigrationLevel(Context ctx) {
        return ProviderPresets.configString(
            ProviderPresets.CONFIG_THINKING_DEFAULT_LEVEL, "high");
    }

    /**
     * The global stored thinking level word, or "" when no
     * pick has ever been stored (a fresh install: the core
     * resolves its thinking_default_level setting at
     * resolve time). Reading migrates the pre-NG10 boolean
     * the first time it is seen.
     */
    public static String thinkingLevel(Context ctx) {
        SharedPreferences p = prefs(ctx);
        if (p.contains(KEY_THINKING_LEVEL)) {
            String v = p.getString(KEY_THINKING_LEVEL, "");
            return v == null ? "" : v;
        }
        if (p.contains(KEY_THINKING_ENABLED)) {
            boolean was = p.getBoolean(KEY_THINKING_ENABLED, true);
            String migrated = was ? thinkingMigrationLevel(ctx) : "off";
            p.edit()
                .putString(KEY_THINKING_LEVEL, migrated)
                .remove(KEY_THINKING_ENABLED)
                .apply();
            Core.nativeDiag("thinking: migrated the global "
                + (was ? "on" : "off") + " setting to level "
                + migrated);
            return migrated;
        }
        return "";
    }

    /** Stores the global thinking level word. */
    public static void setThinkingLevel(Context ctx, String level) {
        prefs(ctx).edit()
            .putString(KEY_THINKING_LEVEL,
                level == null ? "" : level)
            .apply();
    }

    // ---- Custom thinking levels (NG10 R5, 0.36.25) --------
    // The global chosen custom level per config key, as one
    // JSON object ({key: name}) under
    // KEY_THINKING_CUSTOM_LEVELS. The configs themselves
    // live only in the core's global store; this map, the
    // per-thread map on the thread record, and a Pal
    // snapshot's map are the three selection layers
    // ThinkingSupport merges, in that order.

    public static final String KEY_THINKING_CUSTOM_LEVELS =
        "thinking_custom_levels";

    /** The global custom level map as a JSON object string,
     *  or "" when no global custom pick has been stored. */
    public static String thinkingCustomLevels(Context ctx) {
        String v = prefs(ctx).getString(
            KEY_THINKING_CUSTOM_LEVELS, "");
        return v == null ? "" : v;
    }

    /** Stores one global custom level pick under its
     *  config key. A bad stored map is replaced, never
     *  merged into garbage. */
    public static void setThinkingCustomLevel(Context ctx,
                                              String key,
                                              String name) {
        if (key == null || key.isEmpty()) return;
        org.json.JSONObject map;
        try {
            String raw = thinkingCustomLevels(ctx);
            map = raw.isEmpty() ? new org.json.JSONObject()
                : new org.json.JSONObject(raw);
        } catch (Exception e) {
            map = new org.json.JSONObject();
        }
        try {
            map.put(key, name == null ? "" : name);
        } catch (Exception ignored) {}
        prefs(ctx).edit()
            .putString(KEY_THINKING_CUSTOM_LEVELS, map.toString())
            .apply();
    }

    /** The pre-NG10 per-thread pref value ("on" or "off"),
     *  or null when the thread never carried one. Read by
     *  the NG10 migration only. */
    public static String legacyThreadThinking(Context ctx,
                                              String threadId) {
        if (threadId == null || threadId.isEmpty()) return null;
        return prefs(ctx).getString(
            KEY_THINKING_THREAD_PREFIX + threadId, null);
    }

    /** Deletes a migrated pre-NG10 per-thread pref. */
    public static void clearLegacyThreadThinking(Context ctx,
                                                 String threadId) {
        if (threadId == null || threadId.isEmpty()) return;
        prefs(ctx).edit()
            .remove(KEY_THINKING_THREAD_PREFIX + threadId)
            .apply();
    }

    /** Plan mode for Code runs: the agent plans before it acts. */
    public static boolean planMode(Context ctx) {
        return prefs(ctx).getBoolean(KEY_PLAN_MODE, false);
    }

    public static void setPlanMode(Context ctx, boolean on) {
        prefs(ctx).edit().putBoolean(KEY_PLAN_MODE, on).apply();
    }

    /** Dual planning: planning and execution phases may run on
     *  different models, per the picks below. */
    public static boolean dualPlanning(Context ctx) {
        return prefs(ctx).getBoolean(KEY_DUAL_PLANNING, false);
    }

    public static void setDualPlanning(Context ctx, boolean on) {
        prefs(ctx).edit().putBoolean(KEY_DUAL_PLANNING, on).apply();
    }

    // The dual planning picks, each a (providerId, modelId) pair
    // in the form ModelScope defines: a ProviderStore record id
    // plus a model id inside it for a remote pick, or
    // ModelScope.LOCAL_PROVIDER_ID plus a file name for an
    // on-device pick. Both empty means unset, and that phase
    // falls back to the chat's own model.

    public static String planningProvider(Context ctx) {
        String id = prefs(ctx).getString(KEY_PLANNING_PROVIDER, "");
        return id == null ? "" : id;
    }

    public static String planningModel(Context ctx) {
        String id = prefs(ctx).getString(KEY_PLANNING_MODEL, "");
        return id == null ? "" : id;
    }

    public static void setPlanningPick(Context ctx, String providerId,
                                       String modelId) {
        prefs(ctx).edit()
            .putString(KEY_PLANNING_PROVIDER,
                providerId == null ? "" : providerId)
            .putString(KEY_PLANNING_MODEL,
                modelId == null ? "" : modelId)
            .apply();
    }

    public static String executionProvider(Context ctx) {
        String id = prefs(ctx).getString(KEY_EXECUTION_PROVIDER, "");
        return id == null ? "" : id;
    }

    public static String executionModel(Context ctx) {
        String id = prefs(ctx).getString(KEY_EXECUTION_MODEL, "");
        return id == null ? "" : id;
    }

    public static void setExecutionPick(Context ctx, String providerId,
                                        String modelId) {
        prefs(ctx).edit()
            .putString(KEY_EXECUTION_PROVIDER,
                providerId == null ? "" : providerId)
            .putString(KEY_EXECUTION_MODEL,
                modelId == null ? "" : modelId)
            .apply();
    }

    public static boolean autoSend(Context ctx) {
        return prefs(ctx).getBoolean(KEY_AUTO_SEND, false);
    }

    public static void setAutoSend(Context ctx, boolean on) {
        prefs(ctx).edit().putBoolean(KEY_AUTO_SEND, on).apply();
    }

    /** Defensive copy: callers may sort or filter it freely. */
    public static Set<String> favourites(Context ctx) {
        Set<String> stored = prefs(ctx).getStringSet(KEY_FAVS, null);
        Set<String> out = new LinkedHashSet<>();
        if (stored != null) out.addAll(stored);
        return out;
    }

    public static boolean isFavourite(Context ctx, String fileName) {
        return favourites(ctx).contains(fileName);
    }

    /** Flips the favourite state and returns the new state. */
    public static boolean toggleFavourite(Context ctx, String fileName) {
        Set<String> favs = favourites(ctx);
        boolean now;
        if (favs.contains(fileName)) {
            favs.remove(fileName);
            now = false;
        } else {
            favs.add(fileName);
            now = true;
        }
        prefs(ctx).edit().putStringSet(KEY_FAVS, favs).apply();
        return now;
    }

    /** Most recent first. Stored as one newline-joined string. */
    public static List<String> recents(Context ctx) {
        List<String> out = new ArrayList<>();
        String raw = prefs(ctx).getString(KEY_RECENTS, "");
        if (raw != null && !raw.isEmpty()) {
            for (String name : raw.split("\n")) {
                if (!name.isEmpty() && !out.contains(name)) out.add(name);
            }
        }
        return out;
    }

    public static void pushRecent(Context ctx, String fileName) {
        if (fileName == null || fileName.isEmpty()) return;
        List<String> list = recents(ctx);
        list.remove(fileName);
        list.add(0, fileName);
        while (list.size() > RECENTS_CAP) list.remove(list.size() - 1);
        StringBuilder sb = new StringBuilder();
        for (String name : list) {
            if (sb.length() > 0) sb.append('\n');
            sb.append(name);
        }
        prefs(ctx).edit().putString(KEY_RECENTS, sb.toString()).apply();
    }

    public static int homeMode(Context ctx) {
        return prefs(ctx).getInt(KEY_HOME_MODE, MODE_CHAT);
    }

    public static void setHomeMode(Context ctx, int mode) {
        prefs(ctx).edit().putInt(KEY_HOME_MODE, mode).apply();
    }

    /** The thread last opened from home, or "" when none was. */
    public static String lastOpenedThread(Context ctx) {
        String id = prefs(ctx).getString(KEY_LAST_OPENED_THREAD, "");
        return id == null ? "" : id;
    }

    public static void setLastOpenedThread(Context ctx, String id) {
        prefs(ctx).edit()
            .putString(KEY_LAST_OPENED_THREAD, id == null ? "" : id).apply();
    }

    // ---- Per-room remembered conversations (0.36.135) -----
    // The two rooms (Assistant and Code) each remember the
    // conversation last open in them, on this same prefs
    // road, beside the one global last-opened record the
    // cold start reopen (0.36.114) reads. Before this
    // release the global record was the only one, so the
    // last conversation opened anywhere overwrote the
    // other's room, and no room return could honor "the
    // conversation I was in, in this room". Writers record
    // a thread under the room its own mode names at the
    // moment of the write; ReopenLast's room road reads
    // one room's record back on a room entry. Ids only,
    // never titles or content, like the global record.

    /** The conversation the named room remembers, or ""
     *  when that room has never held one. */
    public static String lastThreadForRoom(Context ctx, boolean codeRoom) {
        String id = prefs(ctx).getString(
            codeRoom ? KEY_LAST_THREAD_CODE : KEY_LAST_THREAD_CHAT, "");
        return id == null ? "" : id;
    }

    public static void setLastThreadForRoom(Context ctx, boolean codeRoom,
                                            String id) {
        prefs(ctx).edit()
            .putString(codeRoom ? KEY_LAST_THREAD_CODE
                                : KEY_LAST_THREAD_CHAT,
                id == null ? "" : id).apply();
    }

    /** Forget a thread in one named room, when that room
     *  remembers it: the stale-record bookkeeping, so a
     *  room never restores a conversation that no longer
     *  belongs to it (a record written before 0.36.136
     *  by the removed mode flip, or one naming a thread
     *  whose stored mode disagrees). The other room's
     *  record is untouched; it may hold the same thread
     *  on purpose. */
    public static void clearRoomThread(Context ctx, boolean codeRoom,
                                       String id) {
        if (id == null || id.isEmpty()) return;
        if (id.equals(lastThreadForRoom(ctx, codeRoom))) {
            setLastThreadForRoom(ctx, codeRoom, "");
        }
    }

    /** Forget a thread in both rooms: the delete
     *  bookkeeping, so no room restores a conversation
     *  that no longer exists. (The restore also checks
     *  existence itself; this only keeps the records
     *  honest.) The global record is left alone; the
     *  cold start decision checks existence itself. */
    public static void clearRoomThreadEverywhere(Context ctx, String id) {
        clearRoomThread(ctx, false, id);
        clearRoomThread(ctx, true, id);
    }

    // ---- The onboarding marks (0.36.16) -----------------------
    // Two durable facts the launch gate reads, written once and
    // never cleared by anything but a data wipe. The done mark
    // is written when the first-run onboarding flow finishes,
    // by completion or by the user leaving it, so a user who
    // skipped setup is not offered onboarding again on every
    // cold start (ledger NG38). The model seen mark is written
    // the first time a model file on disk matches the bundled
    // catalog, so a later release that changes a catalog byte
    // count cannot un-mark a user who already has their model
    // (ledger NG39). Before these marks existed the gate
    // inferred both facts fresh on every launch, and the
    // inference is what failed.

    /** True once first-run onboarding has finished or been left. */
    public static boolean onboardingDone(Context ctx) {
        return prefs(ctx).getBoolean(KEY_ONBOARDING_DONE, false);
    }

    public static void setOnboardingDone(Context ctx) {
        prefs(ctx).edit().putBoolean(KEY_ONBOARDING_DONE, true).apply();
    }

    /** True once a model file on disk has matched the catalog. */
    public static boolean modelSeen(Context ctx) {
        return prefs(ctx).getBoolean(KEY_MODEL_SEEN, false);
    }

    public static void setModelSeen(Context ctx) {
        prefs(ctx).edit().putBoolean(KEY_MODEL_SEEN, true).apply();
    }

    /** The primary workspace name, shown on the home surface and in Tools. */
    public static String workspaceName(Context ctx) {
        String name = prefs(ctx).getString(KEY_WORKSPACE_NAME, DEFAULT_WORKSPACE_NAME);
        return name == null || name.isEmpty() ? DEFAULT_WORKSPACE_NAME : name;
    }

    public static void setWorkspaceName(Context ctx, String name) {
        prefs(ctx).edit()
            .putString(KEY_WORKSPACE_NAME, name == null ? "" : name).apply();
    }
}

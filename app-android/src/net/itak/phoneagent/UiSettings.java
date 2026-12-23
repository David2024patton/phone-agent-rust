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

    // ---- Thinking on/off (0.36.4) ------------------------------
    // The thinking control lives in the model picker now, and
    // it scopes the way the picker scopes: a global value for
    // all chats, plus an optional per-thread override written
    // only by a This chat toggle in the picker. The override
    // is stored as the string "on" or "off" under a key naming
    // the thread; no key means the thread follows the global
    // value. Default is on, the state the old header pill and
    // QuickMenu row always displayed.

    /** The global thinking value: on unless turned off. */
    public static boolean thinkingEnabled(Context ctx) {
        return prefs(ctx).getBoolean(KEY_THINKING_ENABLED, true);
    }

    public static void setThinkingEnabled(Context ctx, boolean on) {
        prefs(ctx).edit().putBoolean(KEY_THINKING_ENABLED, on).apply();
    }

    /** True when the thread carries its own thinking override. */
    public static boolean hasThinkingOverride(Context ctx,
                                              String threadId) {
        if (threadId == null || threadId.isEmpty()) return false;
        return prefs(ctx).contains(KEY_THINKING_THREAD_PREFIX + threadId);
    }

    /** Writes the thread's thinking override ("on" / "off"). */
    public static void setThinkingForThread(Context ctx, String threadId,
                                            boolean on) {
        if (threadId == null || threadId.isEmpty()) return;
        prefs(ctx).edit()
            .putString(KEY_THINKING_THREAD_PREFIX + threadId,
                on ? "on" : "off")
            .apply();
    }

    /**
     * The effective thinking value for a chat: the thread's
     * override when one is stored, else the global value. A
     * null or empty thread id names no chat, so the global
     * value answers.
     */
    public static boolean thinkingEnabled(Context ctx, String threadId) {
        if (threadId != null && !threadId.isEmpty()) {
            String v = prefs(ctx).getString(
                KEY_THINKING_THREAD_PREFIX + threadId, null);
            if ("on".equals(v)) return true;
            if ("off".equals(v)) return false;
        }
        return thinkingEnabled(ctx);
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

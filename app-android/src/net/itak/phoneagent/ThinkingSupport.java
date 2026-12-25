package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The NG10 thinking ladder's shell side: the effective
 * stored level for a chat, and the one resolve call both
 * the model picker and the request path use. All spec and
 * resolution logic lives in the Rust core behind
 * Core.nativeProviderThinkingJson; this class only decides
 * WHICH stored level word goes in (Pal seed, per-thread
 * pick, legacy migration, global pick) and shapes the
 * live-entry JSON from a ModelEntry's reported facts.
 *
 * The stored pick is never rewritten by resolution: a
 * level the current model cannot express stays stored
 * and the core clamps it at resolve time, per model, per
 * attempt.
 */
public final class ThinkingSupport {
    private ThinkingSupport() {}

    /** The ladder words a Pal snapshot or a stored pick may
     *  carry (the core's full set, minus "custom", which is
     *  a storage mode and not a level). */
    private static final String[] LADDER_WORDS = {
        "off", "minimal", "low", "medium", "high", "xhigh",
        "max", "ultra",
    };

    /** True when the word is a ladder level word. */
    public static boolean isLadderWord(String word) {
        if (word == null) return false;
        for (String w : LADDER_WORDS) {
            if (w.equals(word)) return true;
        }
        return false;
    }

    /**
     * The level a thread's Pal snapshot seeds, or "" when
     * the thread carries no Pal or the Pal's thinking word
     * is not a ladder level ("custom" and an absent word
     * seed nothing: the chat keeps its own resolution,
     * exactly the pre-NG10 keep behavior).
     */
    public static String palSeededLevel(ChatStore.ThreadData thread) {
        if (thread == null || thread.palSnapshot == null
                || thread.palSnapshot.isEmpty()) {
            return "";
        }
        try {
            JSONObject snap = new JSONObject(thread.palSnapshot);
            String word = snap.optString("thinking", "");
            return isLadderWord(word) ? word : "";
        } catch (Exception e) {
            return "";
        }
    }

    /**
     * The effective stored level word for one chat: the
     * Pal-seeded level where the thread carries one, else
     * the thread's own pick, else the migrated pre-NG10
     * per-thread pref, else the global pick (which itself
     * migrates the pre-NG10 boolean on read). "" means no
     * stored pick anywhere: the core resolves its
     * thinking_default_level setting.
     *
     * The legacy per-thread migration writes the migrated
     * word onto the thread record (and the caller's
     * in-memory copy of it) and deletes the pref, so it
     * happens once per thread.
     */
    public static String effectiveLevel(Context ctx,
                                        ChatStore.ThreadData thread) {
        String seeded = palSeededLevel(thread);
        if (!seeded.isEmpty()) return seeded;
        if (thread != null) {
            if (thread.thinkingLevel != null
                    && !thread.thinkingLevel.isEmpty()) {
                return thread.thinkingLevel;
            }
            String legacy = UiSettings.legacyThreadThinking(
                ctx, thread.id);
            if (legacy != null) {
                String migrated = "on".equals(legacy)
                    ? UiSettings.thinkingMigrationLevel(ctx)
                    : "off";
                ChatStore.setThinking(ctx, thread.id, migrated);
                // The caller's own copy of the thread must
                // carry the migrated word too: the chat
                // screen saves its in-memory record when a
                // reply lands, and a stale empty field
                // there would overwrite the migrated pick
                // (and the pref is already gone, so the
                // pick would be lost). The picker's own
                // writes update both copies the same way.
                thread.thinkingLevel = migrated;
                UiSettings.clearLegacyThreadThinking(ctx, thread.id);
                Core.nativeDiag("thinking: migrated thread "
                    + thread.id + "'s " + legacy
                    + " setting to level " + migrated);
                return migrated;
            }
        }
        return UiSettings.thinkingLevel(ctx);
    }

    /** One JSON object ({key: name}) merged into another:
     *  returns base with overlay's entries written over it.
     *  A bad body on either side reads as an empty object. */
    private static JSONObject mergeMaps(String base, String overlay) {
        JSONObject out = new JSONObject();
        try {
            if (base != null && !base.isEmpty()) {
                JSONObject b = new JSONObject(base);
                java.util.Iterator<String> keys = b.keys();
                while (keys.hasNext()) {
                    String k = keys.next();
                    out.put(k, b.optString(k, ""));
                }
            }
        } catch (Exception ignored) {}
        try {
            if (overlay != null && !overlay.isEmpty()) {
                JSONObject o = new JSONObject(overlay);
                java.util.Iterator<String> keys = o.keys();
                while (keys.hasNext()) {
                    String k = keys.next();
                    out.put(k, o.optString(k, ""));
                }
            }
        } catch (Exception ignored) {}
        return out;
    }

    /** A map JSON string with one key set to one name. */
    public static String mergeCustomLevel(String mapJson, String key,
                                          String name) {
        JSONObject out = mergeMaps(mapJson, null);
        try {
            out.put(key, name == null ? "" : name);
        } catch (Exception ignored) {}
        return out.toString();
    }

    /**
     * The effective chosen custom levels for one chat as
     * one JSON object ({key: name}): the global map,
     * overlaid by the thread's own map, overlaid by the
     * Pal snapshot's "thinkingCustom" map, the same
     * precedence the stored level itself follows (Pal,
     * thread, global). The core reads the entry for the
     * key of the door and model being resolved; every
     * other entry rides along unread.
     */
    public static String effectiveCustomLevelsJson(
            Context ctx, ChatStore.ThreadData thread) {
        JSONObject out = mergeMaps(
            UiSettings.thinkingCustomLevels(ctx), null);
        if (thread != null) {
            out = mergeMaps(out.toString(),
                thread.thinkingCustomLevels);
            if (thread.palSnapshot != null
                    && !thread.palSnapshot.isEmpty()) {
                try {
                    JSONObject snap =
                        new JSONObject(thread.palSnapshot);
                    JSONObject custom =
                        snap.optJSONObject("thinkingCustom");
                    if (custom != null) {
                        out = mergeMaps(out.toString(),
                            custom.toString());
                    }
                } catch (Exception ignored) {}
            }
        }
        return out.toString();
    }

    /**
     * The live-entry JSON for one model entry, in the shape
     * the core's resolve reads: the door-reported reasoning
     * flag, effort vocabulary, and default effort. A custom
     * entry contributes its stored tri-state flag in the
     * same slot, as the original's ModelEntry does. "" when
     * the entry carries no live facts at all.
     */
    public static String liveJson(ModelEntry entry) {
        if (entry == null) return "";
        try {
            JSONObject o = new JSONObject();
            Boolean reasoning = entry.custom
                ? entry.reasoning : entry.reportedReasoning;
            if (reasoning != null) o.put("reasoning", reasoning);
            if (entry.reasoningEfforts != null) {
                JSONArray efforts = new JSONArray();
                for (String w : entry.reasoningEfforts) {
                    efforts.put(w);
                }
                o.put("efforts", efforts);
            }
            if (entry.defaultReasoningEffort != null
                    && !entry.defaultReasoningEffort.isEmpty()) {
                o.put("defaultEffort", entry.defaultReasoningEffort);
            }
            return o.length() == 0 ? "" : o.toString();
        } catch (Exception e) {
            return "";
        }
    }

    /**
     * Resolves one stored level for one door and model
     * through the core: the offered levels, the resolved
     * level, the label and detail lines for the picker, and
     * the native patch plus output cap for the request
     * path. Null when the core cannot be reached, in which
     * case callers fall back to no patch and their own cap
     * rather than inventing a resolution.
     */
    public static JSONObject resolve(Context ctx, String baseUrl,
                                     String modelId, String wireToken,
                                     String storedLevel,
                                     ModelEntry entry, int maxTokens,
                                     boolean local, String providerId,
                                     String customLevelsJson) {
        try {
            String json = Core.nativeProviderThinkingJson(
                baseUrl == null ? "" : baseUrl,
                modelId == null ? "" : modelId,
                wireToken == null ? "chat" : wireToken,
                storedLevel == null ? "" : storedLevel,
                liveJson(entry), maxTokens, local,
                providerId == null ? "" : providerId,
                customLevelsJson == null ? "" : customLevelsJson);
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("thinking: resolve failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /** The native patch object of a resolution as a JSON
     *  string for the body builders, or "" when the
     *  resolution carries no patch. */
    public static String patchJson(JSONObject resolved) {
        if (resolved == null) return "";
        JSONObject patch = resolved.optJSONObject("patch");
        return patch == null ? "" : patch.toString();
    }

    /** The output cap of a resolution, or the caller's own
     *  cap when there is no resolution. */
    public static int capTokens(JSONObject resolved, int fallback) {
        if (resolved == null) return fallback;
        int cap = resolved.optInt("maxOutputTokens", fallback);
        return cap > 0 ? cap : fallback;
    }

    /** The evaluated custom mapping patch of a resolution
     *  as a JSON string for the body builders, or "" on the
     *  native path (no custom config in play). */
    public static String mappingPatchJson(JSONObject resolved) {
        if (resolved == null) return "";
        JSONObject patch = resolved.optJSONObject("mappingPatch");
        return patch == null ? "" : patch.toString();
    }

    /** The request-time mapping refusal text of a
     *  resolution, or "" when the send may proceed. A
     *  non-empty text fails the send: the mapping in play
     *  did not validate or evaluate, and the original
     *  never falls back silently. */
    public static String errorText(JSONObject resolved) {
        if (resolved == null) return "";
        return resolved.optString("error", "");
    }
}

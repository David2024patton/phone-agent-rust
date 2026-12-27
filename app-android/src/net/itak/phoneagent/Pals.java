package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * Thin Java face over the Rust Pals core (pa-pals). A Pal is a
 * brain choice, a system prompt, a tool set, and an approval
 * strictness, saved as named config. All logic (built-in Pal
 * data, validation, the effective strictness rule, the store
 * file) lives in the Rust core; this class only parses the
 * state JSON the core hands back into Pal holders, rebuilds
 * that JSON for a save, and makes sure a native failure logs
 * through the diag channel and reads as an empty result
 * instead of throwing.
 *
 * The state JSON shape is fixed by the core:
 * {"builtins":[Pal],"user":[Pal],"activeId":"..."}, where a
 * Pal is {"id","name","providerId","modelId","systemPrompt",
 * "toolSet","strictness"} plus the core-computed
 * "effectiveStrictness" and, since the parity batch, the
 * full profile fields: "avatar", "description", "persona",
 * "examples", "thinkingHabits",
 * "thinking", "thinkingCustom" (an object of string to string),
 * "capabilities", "memoryMode", "sharedHistory", "starters",
 * "knowledge" (a list of {"id","name","text"}), "skills"
 * (a list of {"name","content"}), and "updatedAt" (epoch
 * millis). Every field round-trips through readList and
 * toJson; unknown or missing fields fall back to the
 * defaults on the Pal holder. Saving persists only the user
 * Pals and the active id; built-ins always come from the
 * core.
 *
 * Brain identity is the per-chat override identity ModelScope
 * defines: providerId + modelId name a pick exactly the way
 * the model picker names one (a ProviderStore record id plus
 * the model id inside it for a remote pick, ModelScope's
 * local provider id plus the file name for an on-device pick).
 * Both empty on a Pal means the global default brain.
 *
 * Strictness this phase is stored data plus the computed
 * effective value the core reports: it is shown, and it has no
 * loosening effect at all until Phase 7. Tool sets are real
 * since Phase 6: the stored string ("none", "all", or a
 * comma-separated list of family ids) resolves through
 * {@link #resolveToolSet} against the families that exist in
 * this build.
 */
public final class Pals {
    private Pals() {}

    /** Tool set value naming no tool families. */
    public static final String TOOL_SET_NONE = "none";

    /** Tool set value naming every family that exists. The
     *  editor never writes it; it stays hand-writable. */
    public static final String TOOL_SET_ALL = "all";

    /** Id prefix for a user Pal created on this phone. */
    public static final String USER_ID_PREFIX = "u";

    /** The most user Pals the library holds at once. Adding
     *  a new one past this is refused; replacing one that is
     *  already stored is always allowed. */
    public static final int MAX_USER_PALS = 24;

    /** The avatar keys a Pal may carry, in chooser order. */
    public static final String[] AVATARS = {
        "spark", "study", "write", "research", "idea", "travel",
    };

    /** The default avatar key for a Pal that names none. */
    public static final String DEFAULT_AVATAR = "spark";

    /** The thinking level words a Pal may carry: the full
     *  NG10 ladder, plus "custom". */
    public static final String[] THINKING_LEVELS = {
        "off", "minimal", "low", "medium", "high", "xhigh",
        "max", "ultra", "custom",
    };

    /** The capability words a Pal may carry, in row order. */
    public static final String[] CAPABILITIES = {
        "web", "images", "github",
    };

    /** The memory mode words a Pal may carry. */
    public static final String[] MEMORY_MODES = {
        "private", "shared", "off",
    };

    /** One knowledge file snapshot carried by a Pal: a name
     *  and the file text itself, copied in at edit time so
     *  later changes to the source cannot rewrite the Pal. */
    public static final class KnowledgeFile {
        public String id = "";
        public String name = "";
        public String text = "";

        public KnowledgeFile() {}

        public KnowledgeFile(String id, String name, String text) {
            this.id = id == null ? "" : id;
            this.name = name == null ? "" : name;
            this.text = text == null ? "" : text;
        }
    }

    /** One skill snapshot carried by a Pal: the skill name
     *  and its instruction text, copied in at pick time.
     *  Snapshots are instructions only; no script or file
     *  from the skill ever rides along. */
    public static final class SkillSnap {
        public String name = "";
        public String content = "";

        public SkillSnap() {}

        public SkillSnap(String name, String content) {
            this.name = name == null ? "" : name;
            this.content = content == null ? "" : content;
        }
    }

    /** Skill access mode: only the chosen library skills
     *  (the default, and an empty chosen set means
     *  snapshots only). */
    public static final String SKILL_ACCESS_CHOSEN = "chosen";
    /** Skill access mode: the whole live library. */
    public static final String SKILL_ACCESS_LIBRARY = "library";
    /** Source words a chosen skill ref may carry. */
    public static final String[] SKILL_SOURCES = {
        "built_in", "user", "project"};

    /** One library skill named in a Pro's chosen set,
     *  keyed by name plus source (Phase 22 addendum one). */
    public static final class SkillRef {
        public String name = "";
        public String source = "";

        public SkillRef() {}

        public SkillRef(String name, String source) {
            this.name = name == null ? "" : name;
            this.source = source == null ? "" : source;
        }
    }

    /** One Pal. Fields are public and mutable so the editor
     *  screen can fill a holder and save it back. */
    public static final class Pal {
        public String id = "";
        public String name = "";
        public String providerId = "";
        public String modelId = "";
        public String systemPrompt = "";
        public String toolSet = TOOL_SET_NONE;
        public int strictness = UiSettings.RUNG_CONFIRM_RISKY;
        /** The rung in force for this Pal under the ladder rung
         *  the state was loaded with, computed by the core. */
        public int effectiveStrictness = UiSettings.RUNG_CONFIRM_RISKY;
        /** True for a built-in Pal: not editable, not deletable. */
        public boolean builtin;
        /** Avatar key, one of {@link #AVATARS}. */
        public String avatar = DEFAULT_AVATAR;
        /** Short plain words line shown under the name. */
        public String description = "";
        /** Voice and personality text for this Pal. */
        public String persona = "";
        /** Worked examples that show this Pal what good
         *  work in its specialty looks like, at most 16,000
         *  characters (Phase 22 addendum three). */
        public String examples = "";
        /** How this Pal reasons, in plain words, at most
         *  2,000 characters (Phase 22 addendum three). Not
         *  the thinking level: the level sets how much the
         *  Pal thinks, this sets how. */
        public String thinkingHabits = "";
        /** Thinking level word, one of {@link #THINKING_LEVELS}. */
        public String thinking = "off";
        /** The custom thinking map, name to chosen level
         *  NAME (the NG10 name-to-name shape). It is stored
         *  even when the level word is not "custom", so
         *  switching levels never throws the map away. */
        public final Map<String, String> thinkingCustom =
            new LinkedHashMap<>();
        /** Capability words, a subset of {@link #CAPABILITIES}. */
        public final List<String> capabilities = defaultCapabilities();
        /** Memory mode word, one of {@link #MEMORY_MODES}. */
        public String memoryMode = "private";
        /** True when this Pal's chats may read history from
         *  chats that carry no Pal. */
        public boolean sharedHistory = false;
        /** Conversation starter lines, at most four. */
        public final List<String> starters = new ArrayList<>();
        /** Knowledge file snapshots, at most eight. */
        public final List<KnowledgeFile> knowledge = new ArrayList<>();
        /** Skill snapshots, at most six. */
        public final List<SkillSnap> skills = new ArrayList<>();
        /** Skill access mode (Phase 22 addendum one):
         *  "chosen" (the default) or "library". */
        public String skillAccessMode = SKILL_ACCESS_CHOSEN;
        /** The chosen library skills, name plus source.
         *  Empty by default, which means snapshots only. */
        public final List<SkillRef> skillAccessChosen =
            new ArrayList<>();
        /** When this Pal last changed, epoch millis. */
        public long updatedAt = 0L;

        /** True when this Pal names a brain of its own. Both
         *  fields empty means the global default brain. */
        public boolean hasBrain() {
            return providerId != null && !providerId.isEmpty();
        }
    }

    /** The capability set a fresh Pal starts with. */
    private static List<String> defaultCapabilities() {
        List<String> out = new ArrayList<>();
        out.add("web");
        out.add("images");
        return out;
    }

    /** The full Pals state: built-ins, user Pals, active id. */
    public static final class State {
        public final List<Pal> builtins = new ArrayList<>();
        public final List<Pal> user = new ArrayList<>();
        public String activeId = "";

        /** Every Pal, built-ins first, in display order. */
        public List<Pal> all() {
            List<Pal> out = new ArrayList<>(builtins);
            out.addAll(user);
            return out;
        }

        /** The Pal with this id, or null when none carries it. */
        public Pal find(String id) {
            if (id == null || id.isEmpty()) return null;
            for (Pal p : all()) {
                if (id.equals(p.id)) return p;
            }
            return null;
        }

        /** The active Pal, or null when none is active. */
        public Pal active() {
            return find(activeId);
        }
    }

    /**
     * The tool set resolver native. It is declared here, on
     * Pals, not on Core: the Rust export in pals_jni is named
     * for this class, and JNI resolves by class.
     */
    private static native String nativeResolveToolSet(String stored);

    /**
     * The agent seam natives, declared here for the same JNI
     * reason as the tool set resolver: the Rust exports in
     * pals_jni are named for this class. Each takes one Pal's
     * full JSON (the {@link #palToJson} shape) and answers
     * text; the wrappers below own the failure handling.
     */
    private static native String nativeAgentPromptBlock(String palJson);

    private static native String nativeAgentToolsJson(String palJson);

    private static native String nativeRunAgentTool(String palJson,
                                                    String toolName,
                                                    String argsJson);

    private static native String nativeDuplicatePalJson(String palJson,
                                                        String newId);

    /**
     * One Pal's full JSON text, built by the same code path
     * a persist uses, so a snapshot stamped on a thread or
     * handed to a native is exactly what a save would write.
     * An empty string on any failure, with the reason logged;
     * never throws.
     */
    public static String palToJson(Pal pal) {
        if (pal == null) {
            diag("pals: palToJson refused, no Pal given");
            return "";
        }
        try {
            return toJson(pal).toString();
        } catch (Exception e) {
            diag("pals: palToJson failed: " + e);
            return "";
        }
    }

    /**
     * A Pal holder from its full JSON text, the inverse of
     * {@link #palToJson}. The holder is always a user Pal.
     * Null when the text is not a Pal, with the reason logged;
     * never throws.
     */
    public static Pal palFromJson(String json) {
        if (json == null || json.trim().isEmpty()) {
            diag("pals: palFromJson refused, no JSON given");
            return null;
        }
        try {
            return parsePal(new JSONObject(json.trim()), false);
        } catch (Exception e) {
            diag("pals: palFromJson failed: " + e);
            return null;
        }
    }

    /**
     * The prompt block the core builds for this Pal: its name,
     * description, instructions, and persona, plus the
     * knowledge and skill lines when it carries any. An empty
     * string when the native call fails, with the reason
     * logged; never throws.
     */
    public static String agentPromptBlock(Pal pal) {
        if (pal == null) {
            diag("pals: prompt block refused, no Pal given");
            return "";
        }
        try {
            String out = nativeAgentPromptBlock(palToJson(pal));
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("pals: prompt block failed, degrading: " + t);
            return "";
        }
    }

    /**
     * The tool list JSON the core resolves for this Pal: its
     * tool set and capabilities turned into the tool names a
     * run with this Pal may use. An empty string when the
     * native call fails, with the reason logged; never throws.
     */
    public static String agentToolsJson(Pal pal) {
        if (pal == null) {
            diag("pals: tools refused, no Pal given");
            return "";
        }
        try {
            String out = nativeAgentToolsJson(palToJson(pal));
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("pals: tools resolve failed, degrading: " + t);
            return "";
        }
    }

    /**
     * Run one agent tool for this Pal through the core and
     * hand back its result text. An empty string when the
     * native call fails, with the reason logged; never throws.
     */
    public static String runAgentTool(Pal pal, String toolName,
                                      String argsJson) {
        if (pal == null) {
            diag("pals: tool run refused, no Pal given");
            return "";
        }
        try {
            String out = nativeRunAgentTool(palToJson(pal),
                orEmpty(toolName), orEmpty(argsJson));
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("pals: tool run failed, degrading: " + t);
            return "";
        }
    }

    /**
     * The prompt block for a Pal snapshot JSON, the thread
     * snapshot shape: the JSON goes to the core exactly as
     * stored on the thread, so nothing the snapshot carries
     * is lost by rebuilding a Pal holder first. An empty
     * string when the native call fails; never throws.
     */
    public static String agentPromptBlock(String palJson) {
        if (palJson == null || palJson.isEmpty()) return "";
        try {
            String out = nativeAgentPromptBlock(palJson);
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("pals: snapshot prompt block failed, degrading: " + t);
            return "";
        }
    }

    /**
     * The agent tools JSON for a Pal snapshot JSON, the
     * agentPromptBlock companion: empty when the snapshot's
     * Pal carries no agent tools or the call fails; never
     * throws.
     */
    public static String agentToolsJson(String palJson) {
        if (palJson == null || palJson.isEmpty()) return "";
        try {
            String out = nativeAgentToolsJson(palJson);
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("pals: snapshot tools resolve failed, degrading: " + t);
            return "";
        }
    }

    /**
     * Run one agent tool against a Pal snapshot JSON and
     * hand back its result text. An empty string when the
     * native call fails; never throws.
     */
    public static String runAgentTool(String palJson, String toolName,
                                      String argsJson) {
        if (palJson == null || palJson.isEmpty()) return "";
        try {
            String out = nativeRunAgentTool(palJson,
                orEmpty(toolName), orEmpty(argsJson));
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("pals: snapshot tool run failed, degrading: " + t);
            return "";
        }
    }

    /** A stored tool set string resolved by the core. */
    public static final class ToolSetResolution {
        /** Family ids that exist in this build, in order. */
        public final List<String> families = new ArrayList<>();
        /** Named ids that do not exist yet, in order. They
         *  stay in the saved value and do nothing. */
        public final List<String> unknown = new ArrayList<>();
        /** Every family that exists in this build: id to
         *  plain words display name, in display order. */
        public final Map<String, String> known =
            new LinkedHashMap<>();
    }

    /**
     * Resolve a stored tool set string through the core.
     * Never throws and never returns null: when the native
     * call fails, the result degrades to everything unknown
     * except "none" (no families, no known list, and the
     * named ids reported as unknown), so the editor can
     * still open and show the stored value honestly.
     */
    public static ToolSetResolution resolveToolSet(String stored) {
        String value = orEmpty(stored);
        try {
            String json = nativeResolveToolSet(value);
            if (json == null || json.trim().isEmpty()) {
                throw new IllegalStateException("empty reply");
            }
            JSONObject o = new JSONObject(json.trim());
            ToolSetResolution r = new ToolSetResolution();
            JSONArray fams = o.optJSONArray("families");
            if (fams != null) {
                for (int i = 0; i < fams.length(); i++) {
                    String id = fams.optString(i, "");
                    if (!id.isEmpty()) r.families.add(id);
                }
            }
            JSONArray unk = o.optJSONArray("unknown");
            if (unk != null) {
                for (int i = 0; i < unk.length(); i++) {
                    String id = unk.optString(i, "");
                    if (!id.isEmpty()) r.unknown.add(id);
                }
            }
            JSONArray known = o.optJSONArray("known");
            if (known != null) {
                for (int i = 0; i < known.length(); i++) {
                    JSONObject k = known.optJSONObject(i);
                    if (k == null) continue;
                    String id = k.optString("id", "");
                    if (!id.isEmpty()) {
                        r.known.put(id, k.optString("display", id));
                    }
                }
            }
            return r;
        } catch (Throwable t) {
            diag("pals: tool set resolve failed, degrading: " + t);
            ToolSetResolution r = new ToolSetResolution();
            String trimmed = value.trim();
            if (!trimmed.isEmpty() && !TOOL_SET_NONE.equals(trimmed)) {
                for (String part : trimmed.split(",")) {
                    String id = part.trim();
                    if (!id.isEmpty() && !r.unknown.contains(id)) {
                        r.unknown.add(id);
                    }
                }
            }
            return r;
        }
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }

    /**
     * The full Pals state, loaded through the core with the
     * ladder rung currently in force, so every Pal carries the
     * effective strictness for that rung. An empty state on any
     * failure, with the reason logged.
     */
    public static State load(Context ctx) {
        State st = new State();
        try {
            String json = Core.nativePalsData(UiSettings.rung(ctx));
            if (json == null || json.trim().isEmpty()) {
                diag("pals: the core returned no Pals state");
                return st;
            }
            JSONObject o = new JSONObject(json.trim());
            readList(o.optJSONArray("builtins"), true, st.builtins);
            readList(o.optJSONArray("user"), false, st.user);
            st.activeId = o.optString("activeId", "");
        } catch (Exception e) {
            diag("pals: state read failed: " + e);
            return new State();
        }
        return st;
    }

    private static void readList(JSONArray arr, boolean builtin,
                                 List<Pal> out) {
        if (arr == null) return;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            out.add(parsePal(o, builtin));
        }
    }

    /** One Pal holder from its JSON object, every field the
     *  contract names, with the holder defaults standing in
     *  for anything missing. */
    private static Pal parsePal(JSONObject o, boolean builtin) {
        Pal p = new Pal();
        p.id = o.optString("id", "");
        p.name = o.optString("name", "");
        p.providerId = o.optString("providerId", "");
        p.modelId = o.optString("modelId", "");
        p.systemPrompt = o.optString("systemPrompt", "");
        p.toolSet = o.optString("toolSet", TOOL_SET_NONE);
        p.strictness = o.optInt("strictness",
            UiSettings.RUNG_CONFIRM_RISKY);
        p.effectiveStrictness = o.optInt("effectiveStrictness",
            p.strictness);
        p.builtin = builtin;
        String avatar = o.optString("avatar", DEFAULT_AVATAR);
        p.avatar = avatar == null || avatar.isEmpty()
            ? DEFAULT_AVATAR : avatar;
        p.description = o.optString("description", "");
        p.persona = o.optString("persona", "");
        p.examples = o.optString("examples", "");
        p.thinkingHabits = o.optString("thinkingHabits", "");
        String thinking = o.optString("thinking", "off");
        p.thinking = thinking == null || thinking.isEmpty()
            ? "off" : thinking;
        readThinkingCustom(o.optJSONObject("thinkingCustom"), p);
        readCapabilities(o.optJSONArray("capabilities"), p);
        String memory = o.optString("memoryMode", "private");
        p.memoryMode = memory == null || memory.isEmpty()
            ? "private" : memory;
        p.sharedHistory = o.optBoolean("sharedHistory", false);
        readStringList(o.optJSONArray("starters"), p.starters);
        readKnowledge(o.optJSONArray("knowledge"), p);
        readSkills(o.optJSONArray("skills"), p);
        readSkillAccess(o.optJSONObject("skillAccess"), p);
        p.updatedAt = o.optLong("updatedAt", 0L);
        return p;
    }

    private static void readThinkingCustom(JSONObject map, Pal p) {
        p.thinkingCustom.clear();
        if (map == null) return;
        Iterator<String> keys = map.keys();
        while (keys.hasNext()) {
            String key = keys.next();
            if (key == null || key.isEmpty()) continue;
            // Name-to-name only: a stored NG2-era integer is
            // dropped here, matching the core's load (whose
            // store note reports the drop).
            String name = map.optString(key, null);
            if (name != null) p.thinkingCustom.put(key, name);
        }
    }

    /** Capabilities replace the defaults only when the stored
     *  array is present; a stored empty array means the Pal
     *  truly carries no capabilities. */
    private static void readCapabilities(JSONArray arr, Pal p) {
        if (arr == null) return;
        p.capabilities.clear();
        for (int i = 0; i < arr.length(); i++) {
            String cap = arr.optString(i, "");
            if (!cap.isEmpty() && !p.capabilities.contains(cap)) {
                p.capabilities.add(cap);
            }
        }
    }

    private static void readStringList(JSONArray arr, List<String> out) {
        out.clear();
        if (arr == null) return;
        for (int i = 0; i < arr.length(); i++) {
            out.add(arr.optString(i, ""));
        }
    }

    private static void readKnowledge(JSONArray arr, Pal p) {
        p.knowledge.clear();
        if (arr == null) return;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject k = arr.optJSONObject(i);
            if (k == null) continue;
            p.knowledge.add(new KnowledgeFile(
                k.optString("id", ""), k.optString("name", ""),
                k.optString("text", "")));
        }
    }

    /** Skill access replaces the default only when the
     *  stored object is present; a Pal written before the
     *  field existed loads with the default (chosen mode,
     *  empty set, snapshots only). */
    private static void readSkillAccess(JSONObject o, Pal p) {
        p.skillAccessChosen.clear();
        if (o == null) {
            p.skillAccessMode = SKILL_ACCESS_CHOSEN;
            return;
        }
        String mode = o.optString("mode", SKILL_ACCESS_CHOSEN);
        p.skillAccessMode = SKILL_ACCESS_LIBRARY.equals(mode)
            ? SKILL_ACCESS_LIBRARY : SKILL_ACCESS_CHOSEN;
        JSONArray chosen = o.optJSONArray("chosen");
        if (chosen == null) return;
        for (int i = 0; i < chosen.length(); i++) {
            JSONObject r = chosen.optJSONObject(i);
            if (r == null) continue;
            p.skillAccessChosen.add(new SkillRef(
                r.optString("name", ""), r.optString("source", "")));
        }
    }

    private static void readSkills(JSONArray arr, Pal p) {
        p.skills.clear();
        if (arr == null) return;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject s = arr.optJSONObject(i);
            if (s == null) continue;
            p.skills.add(new SkillSnap(
                s.optString("name", ""), s.optString("content", "")));
        }
    }

    /** The active Pal, or null when none is active. */
    public static Pal active(Context ctx) {
        return load(ctx).active();
    }

    /**
     * Persist a state through the core: only the user Pals and
     * the active id are sent, in the fixed state shape.
     * True when the core stored them.
     */
    private static boolean persist(Context ctx, State st) {
        try {
            JSONObject o = new JSONObject();
            JSONArray user = new JSONArray();
            for (Pal p : st.user) user.put(toJson(p));
            o.put("builtins", new JSONArray());
            o.put("user", user);
            o.put("activeId", orEmpty(st.activeId));
            boolean ok = Core.nativeSavePalsData(o.toString());
            if (!ok) diag("pals: the core refused a Pals save");
            return ok;
        } catch (Exception e) {
            diag("pals: save failed: " + e);
            return false;
        }
    }

    private static JSONObject toJson(Pal p) throws Exception {
        JSONObject o = new JSONObject();
        o.put("id", orEmpty(p.id));
        o.put("name", orEmpty(p.name));
        o.put("providerId", orEmpty(p.providerId));
        o.put("modelId", orEmpty(p.modelId));
        o.put("systemPrompt", orEmpty(p.systemPrompt));
        o.put("toolSet",
            p.toolSet == null || p.toolSet.isEmpty()
                ? TOOL_SET_NONE : p.toolSet);
        o.put("strictness", p.strictness);
        o.put("effectiveStrictness", p.effectiveStrictness);
        o.put("avatar",
            p.avatar == null || p.avatar.isEmpty()
                ? DEFAULT_AVATAR : p.avatar);
        o.put("description", orEmpty(p.description));
        o.put("persona", orEmpty(p.persona));
        o.put("examples", orEmpty(p.examples));
        o.put("thinkingHabits", orEmpty(p.thinkingHabits));
        o.put("thinking",
            p.thinking == null || p.thinking.isEmpty()
                ? "off" : p.thinking);
        JSONObject custom = new JSONObject();
        if (p.thinkingCustom != null) {
            for (Map.Entry<String, String> e
                    : p.thinkingCustom.entrySet()) {
                if (e.getKey() == null || e.getKey().isEmpty()) continue;
                custom.put(e.getKey(),
                    e.getValue() == null ? "" : e.getValue());
            }
        }
        o.put("thinkingCustom", custom);
        JSONArray caps = new JSONArray();
        if (p.capabilities != null) {
            for (String cap : p.capabilities) {
                if (cap != null && !cap.isEmpty()) caps.put(cap);
            }
        }
        o.put("capabilities", caps);
        o.put("memoryMode",
            p.memoryMode == null || p.memoryMode.isEmpty()
                ? "private" : p.memoryMode);
        o.put("sharedHistory", p.sharedHistory);
        JSONArray starters = new JSONArray();
        if (p.starters != null) {
            for (String s : p.starters) starters.put(orEmpty(s));
        }
        o.put("starters", starters);
        JSONArray knowledge = new JSONArray();
        if (p.knowledge != null) {
            for (KnowledgeFile k : p.knowledge) {
                if (k == null) continue;
                JSONObject ko = new JSONObject();
                ko.put("id", orEmpty(k.id));
                ko.put("name", orEmpty(k.name));
                ko.put("text", orEmpty(k.text));
                knowledge.put(ko);
            }
        }
        o.put("knowledge", knowledge);
        JSONArray skills = new JSONArray();
        if (p.skills != null) {
            for (SkillSnap s : p.skills) {
                if (s == null) continue;
                JSONObject so = new JSONObject();
                so.put("name", orEmpty(s.name));
                so.put("content", orEmpty(s.content));
                skills.put(so);
            }
        }
        o.put("skills", skills);
        JSONObject access = new JSONObject();
        access.put("mode",
            SKILL_ACCESS_LIBRARY.equals(p.skillAccessMode)
                ? SKILL_ACCESS_LIBRARY : SKILL_ACCESS_CHOSEN);
        JSONArray chosen = new JSONArray();
        if (p.skillAccessChosen != null) {
            for (SkillRef r : p.skillAccessChosen) {
                if (r == null) continue;
                JSONObject ro = new JSONObject();
                ro.put("name", orEmpty(r.name));
                ro.put("source", orEmpty(r.source));
                chosen.put(ro);
            }
        }
        access.put("chosen", chosen);
        o.put("skillAccess", access);
        o.put("updatedAt", p.updatedAt);
        return o;
    }

    /**
     * Make the Pal with this id the active Pal. The switch
     * applies to the NEXT new chat; a live chat is never
     * touched from here. An id that names no known Pal is
     * refused with a diagnostic. True when the switch landed.
     */
    public static boolean setActive(Context ctx, String id) {
        State st = load(ctx);
        if (st.find(id) == null) {
            diag("pals: setActive refused, no Pal has id " + id);
            return false;
        }
        st.activeId = id;
        return persist(ctx, st);
    }

    /**
     * Insert a user Pal, or replace the stored user Pal with
     * the same id. A Pal with no id gets a fresh one here.
     * Built-in Pals are never written through this path: a
     * holder flagged builtin is refused with a diagnostic.
     * True when the save landed.
     */
    public static boolean saveUserPal(Context ctx, Pal pal) {
        if (pal == null) {
            diag("pals: save refused, no Pal given");
            return false;
        }
        if (pal.builtin) {
            diag("pals: save refused, built-in Pals cannot be edited");
            return false;
        }
        State st = load(ctx);
        if (pal.id == null || pal.id.isEmpty()) {
            pal.id = USER_ID_PREFIX + UUID.randomUUID().toString();
        }
        boolean replaced = false;
        for (int i = 0; i < st.user.size(); i++) {
            if (pal.id.equals(st.user.get(i).id)) {
                st.user.set(i, pal);
                replaced = true;
                break;
            }
        }
        if (!replaced) {
            if (st.user.size() >= MAX_USER_PALS) {
                diag("pals: save refused, the library already "
                    + "holds " + MAX_USER_PALS + " user Pals");
                return false;
            }
            st.user.add(pal);
        }
        return persist(ctx, st);
    }

    /**
     * Remove the user Pal with this id. Deleting the active
     * Pal clears the active id, so no screen is left pointing
     * at a Pal that is gone. True when the save landed.
     */
    public static boolean deleteUserPal(Context ctx, String id) {
        State st = load(ctx);
        List<Pal> kept = new ArrayList<>();
        boolean removed = false;
        for (Pal p : st.user) {
            if (p.id != null && p.id.equals(id)) {
                removed = true;
            } else {
                kept.add(p);
            }
        }
        if (!removed) {
            diag("pals: delete found no user Pal with id " + id);
            return false;
        }
        st.user.clear();
        st.user.addAll(kept);
        if (id != null && id.equals(st.activeId)) st.activeId = "";
        return persist(ctx, st);
    }

    /**
     * Stamp the active Pal onto a fresh, unsaved thread holder:
     * its brain scope and its system prompt are set directly on
     * the holder, so the creator's first save carries them.
     * When the Pal brain is empty, the thread scope stays empty
     * (the global default brain). No active Pal leaves the
     * holder untouched. This method writes nothing and starts
     * nothing; it only fills fields on the holder it is given.
     */
    public static void applyActive(Context ctx,
                                   ChatStore.ThreadData t) {
        if (t == null) return;
        Pal pal = active(ctx);
        if (pal == null) return;
        applyPal(ctx, t, pal);
    }

    /**
     * Stamp one named Pal onto a fresh, unsaved thread holder,
     * the same shape {@link #applyActive} gives the active
     * Pal: its brain scope and its system prompt are set
     * directly on the holder, and the holder also carries the
     * Pal's full JSON as its snapshot, so later edits to the
     * Pal cannot rewrite a chat that already started with it.
     * When the Pal brain is empty, the thread scope stays
     * empty (the global default brain). This method writes
     * nothing and starts nothing; it only fills fields on the
     * holder it is given.
     */
    public static void applyPal(Context ctx,
                                ChatStore.ThreadData t, Pal pal) {
        if (t == null || pal == null) return;
        if (pal.hasBrain()) {
            t.providerId = pal.providerId;
            t.modelId = orEmpty(pal.modelId);
        }
        t.systemPrompt = orEmpty(pal.systemPrompt);
        t.palSnapshot = palToJson(pal);
    }

    /**
     * A copy of a Pal under a fresh user id, ready to open in
     * the editor as an unsaved draft. The core's duplicate
     * native answers when it can; when it cannot, a Java
     * fallback applies the same rule here: every field is
     * copied and the name gains a copy suffix, cut at 60
     * chars. The copy is a user Pal even when the source is
     * built in. Nothing is saved by this method.
     */
    public static Pal duplicate(Context ctx, Pal pal) {
        if (pal == null) {
            diag("pals: duplicate refused, no Pal given");
            return null;
        }
        String newId = USER_ID_PREFIX + UUID.randomUUID().toString();
        try {
            String json = nativeDuplicatePalJson(palToJson(pal), newId);
            if (json != null && !json.trim().isEmpty()) {
                Pal copy = parsePal(new JSONObject(json.trim()), false);
                copy.id = newId;
                copy.builtin = false;
                return copy;
            }
            diag("pals: duplicate native answered empty, "
                + "using the Java fallback");
        } catch (Throwable t) {
            diag("pals: duplicate native failed, using the "
                + "Java fallback: " + t);
        }
        Pal copy = new Pal();
        copy.id = newId;
        copy.builtin = false;
        String copyName = orEmpty(pal.name) + " (copy)";
        copy.name = copyName.length() > 60
            ? copyName.substring(0, 60) : copyName;
        copy.providerId = orEmpty(pal.providerId);
        copy.modelId = orEmpty(pal.modelId);
        copy.systemPrompt = orEmpty(pal.systemPrompt);
        copy.toolSet = pal.toolSet == null || pal.toolSet.isEmpty()
            ? TOOL_SET_NONE : pal.toolSet;
        copy.strictness = pal.strictness;
        copy.effectiveStrictness = pal.effectiveStrictness;
        copy.avatar = pal.avatar == null || pal.avatar.isEmpty()
            ? DEFAULT_AVATAR : pal.avatar;
        copy.description = orEmpty(pal.description);
        copy.persona = orEmpty(pal.persona);
        copy.examples = orEmpty(pal.examples);
        copy.thinkingHabits = orEmpty(pal.thinkingHabits);
        copy.thinking = pal.thinking == null || pal.thinking.isEmpty()
            ? "off" : pal.thinking;
        if (pal.thinkingCustom != null) {
            copy.thinkingCustom.putAll(pal.thinkingCustom);
        }
        copy.capabilities.clear();
        if (pal.capabilities != null) {
            copy.capabilities.addAll(pal.capabilities);
        }
        copy.memoryMode = pal.memoryMode == null
            || pal.memoryMode.isEmpty() ? "private" : pal.memoryMode;
        copy.sharedHistory = pal.sharedHistory;
        if (pal.starters != null) copy.starters.addAll(pal.starters);
        if (pal.knowledge != null) {
            for (KnowledgeFile k : pal.knowledge) {
                if (k == null) continue;
                copy.knowledge.add(new KnowledgeFile(
                    orEmpty(k.id), orEmpty(k.name), orEmpty(k.text)));
            }
        }
        if (pal.skills != null) {
            for (SkillSnap s : pal.skills) {
                if (s == null) continue;
                copy.skills.add(new SkillSnap(
                    orEmpty(s.name), orEmpty(s.content)));
            }
        }
        copy.updatedAt = pal.updatedAt;
        return copy;
    }

    /**
     * A plain words summary of a Pal's brain, for list rows and
     * the editor: the global default, an on-device model by its
     * catalog title, or a provider name plus its model id.
     */
    public static String brainSummary(Context ctx, Pal pal) {
        if (pal == null || !pal.hasBrain()) {
            return "Global default brain";
        }
        if (ModelScope.LOCAL_PROVIDER_ID.equals(pal.providerId)) {
            for (ModelEntry e : ModelCatalog.load(ctx)) {
                if (e != null && !e.isRemote()
                        && orEmpty(pal.modelId).equals(e.fileName)) {
                    return "On-device: " + e.title;
                }
            }
            return "On-device: " + orEmpty(pal.modelId);
        }
        ProviderStore.Record rec = ProviderStore.get(ctx, pal.providerId);
        if (rec == null) {
            return "Provider no longer set up: " + orEmpty(pal.modelId);
        }
        return rec.name + ": " + orEmpty(pal.modelId);
    }
}

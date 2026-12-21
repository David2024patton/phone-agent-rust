package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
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
 * "effectiveStrictness". Saving persists only the user Pals
 * and the active id; built-ins always come from the core.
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

        /** True when this Pal names a brain of its own. Both
         *  fields empty means the global default brain. */
        public boolean hasBrain() {
            return providerId != null && !providerId.isEmpty();
        }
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
            out.add(p);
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
        if (!replaced) st.user.add(pal);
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
        if (pal.hasBrain()) {
            t.providerId = pal.providerId;
            t.modelId = orEmpty(pal.modelId);
        }
        t.systemPrompt = orEmpty(pal.systemPrompt);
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

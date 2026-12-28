package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Model visibility (KG10): which models appear in the model
 * picker, per provider. The rule and the stored state live
 * in the Rust core (core/01-config model_visibility, the
 * port of the original's ModelVisibilityState): the stored
 * value is an allowlist, a provider with no entry shows its
 * whole catalog, and an entry holding an empty set hides
 * every model for that provider. This class is the shell
 * face over the Core wires: it reads the state JSON once,
 * answers includes() from the snapshot, and writes saves
 * back through the core, refreshing its snapshot from the
 * core's answer so the two never drift.
 *
 * This is a presentation preference only, exactly as in
 * the original ("They never change a chat's saved
 * selection"): hiding a model never clears or rewrites the
 * global active selection, a per chat override, a Pal pick,
 * or a planning pick. A hidden model that a selection
 * names stays selected and keeps working; it simply has
 * no row in the picker lists.
 */
public final class ModelVisibility {
    private ModelVisibility() {}

    /** One loaded snapshot of the core state plus labels. */
    public static final class State {
        public boolean enabled = true;
        public String title = "Manage models";
        public String subtitle = "Choose what appears in your chat picker.";
        public String note = "Existing chats keep their model. New catalog entries stay hidden after you customize a list.";
        public String saveLabel = "Save selection";
        public String searchLabel = "Search this provider";
        public String emptyLabel = "No matching models";
        public String localLabel = "On this phone";
        public String localProviderId = ModelScope.LOCAL_PROVIDER_ID;
        /** Provider id to the model ids shown for it. */
        public final Map<String, Set<String>> selected =
            new HashMap<String, Set<String>>();

        /** True when the model shows for the provider. */
        public boolean includes(String providerId, String modelId) {
            if (!enabled) return true;
            Set<String> set = selected.get(providerId);
            if (set == null) return true;
            return set.contains(modelId);
        }

        /** True when the provider carries a saved set. */
        public boolean isCustomized(String providerId) {
            return selected.containsKey(providerId);
        }

        /** The effective visible set against the available
         *  ids: the saved set when customized, otherwise
         *  every available id, in available order. */
        public List<String> selection(String providerId,
                                      List<String> available) {
            Set<String> set = selected.get(providerId);
            if (set == null) return new ArrayList<String>(available);
            List<String> out = new ArrayList<String>();
            for (String id : available) {
                if (set.contains(id)) out.add(id);
            }
            // Saved ids with no available row stay in the
            // saved set (a temporarily missing model is not
            // forgotten); they are appended so the editor
            // can still show and uncheck them by id.
            for (String id : set) {
                if (!out.contains(id)) out.add(id);
            }
            return out;
        }

        /** How many of the available ids show. */
        public int visibleCount(String providerId,
                                List<String> available) {
            int n = 0;
            for (String id : available) {
                if (includes(providerId, id)) n++;
            }
            return n;
        }
    }

    /** Loads a fresh snapshot from the core. A core that
     *  cannot be read answers the uncustomized state, so a
     *  read failure never hides a model. */
    public static State load(Context ctx) {
        State st = new State();
        try {
            String json = Core.nativeModelVisibilityJson();
            if (json == null || json.isEmpty()) return st;
            JSONObject o = new JSONObject(json);
            st.enabled = o.optBoolean("enabled", true);
            st.title = o.optString("title", st.title);
            st.subtitle = o.optString("subtitle", st.subtitle);
            st.note = o.optString("note", st.note);
            st.saveLabel = o.optString("save_label", st.saveLabel);
            st.searchLabel = o.optString("search_label", st.searchLabel);
            st.emptyLabel = o.optString("empty_label", st.emptyLabel);
            st.localLabel = o.optString("local_label", st.localLabel);
            st.localProviderId = o.optString("local_provider_id",
                st.localProviderId);
            JSONObject sel = o.optJSONObject("selected");
            if (sel != null) {
                JSONArray names = sel.names();
                if (names != null) {
                    for (int i = 0; i < names.length(); i++) {
                        String providerId = names.optString(i, "");
                        JSONArray arr = sel.optJSONArray(providerId);
                        Set<String> set = new LinkedHashSet<String>();
                        if (arr != null) {
                            for (int j = 0; j < arr.length(); j++) {
                                String id = arr.optString(j, "");
                                if (!id.isEmpty()) set.add(id);
                            }
                        }
                        if (!providerId.isEmpty()) {
                            st.selected.put(providerId, set);
                        }
                    }
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("model visibility: state read failed: "
                + t.getClass().getSimpleName());
            return new State();
        }
        return st;
    }

    /** Saves one provider's visible set through the core. */
    public static boolean save(Context ctx, String providerId,
                               Set<String> modelIds) {
        try {
            JSONArray arr = new JSONArray();
            for (String id : modelIds) arr.put(id);
            boolean ok = Core.nativeModelVisibilitySave(
                providerId, arr.toString());
            Core.nativeDiag("model visibility: save for provider "
                + (ok ? "landed" : "refused") + ", "
                + modelIds.size() + " visible");
            return ok;
        } catch (Throwable t) {
            Core.nativeDiag("model visibility: save failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    /** Drops one provider's customization through the core. */
    public static boolean remove(Context ctx, String providerId) {
        try {
            return Core.nativeModelVisibilityRemove(providerId);
        } catch (Throwable t) {
            Core.nativeDiag("model visibility: remove failed: "
                + t.getClass().getSimpleName());
            return false;
        }
    }

    /** Adds one model to a customized provider's visible
     *  set (the custom model add path); a no-op for an
     *  uncustomized provider, which already shows it. */
    public static void ensureVisible(Context ctx, String providerId,
                                     String modelId) {
        try {
            Core.nativeModelVisibilityEnsure(providerId, modelId);
        } catch (Throwable t) {
            Core.nativeDiag("model visibility: ensure failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** The visibility key for an entry: the provider record
     *  id and remote model id for a remote entry, the local
     *  provider word and the file name for an on-device one.
     *  The same pair ModelScope names for a pick. */
    public static String providerIdFor(ModelEntry e) {
        return ModelScope.providerIdFor(e);
    }

    public static String modelIdFor(ModelEntry e) {
        return ModelScope.modelIdFor(e);
    }
}

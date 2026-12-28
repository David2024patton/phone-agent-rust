package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * The providers the user has configured, persisted in app-private
 * SharedPreferences as one JSON array. A record says which preset
 * it came from, the display name, the base URL it talks to, its
 * default model, whether an API key is stored for it (the key
 * itself lives in KeyVault, never here), and whether it is
 * enabled. The active provider id and the active model selection
 * sit beside the array under their own keys. Every method is
 * static, takes the Context first, logs failures through the core
 * diagnostic channel in plain words, and never throws to callers.
 */
public final class ProviderStore {
    private ProviderStore() {}

    public static final String PREFS_FILE = "provider_store";

    public static final String KEY_PROVIDERS = "providers";
    public static final String KEY_ACTIVE_ID = "active_id";
    public static final String KEY_ACTIVE_MODEL = "active_model";
    public static final String KEY_ACTIVE_PINNED = "active_pinned";

    /** Prefix of the SharedPreferences key holding one provider's
     *  user-added custom models (NG11): the full key is this
     *  prefix plus the provider record id, and the value is a JSON
     *  array of {"id", "reasoning", "custom"} entries. */
    public static final String CUSTOM_MODELS_PREFIX = "custom_models_";

    /** SharedPreferences key holding the refreshed Harness catalog
     *  model ids (NG9), as a JSON array of model id strings. */
    public static final String KEY_HARNESS_CATALOG_IDS =
        "harness_catalog_ids";
    /** SharedPreferences key holding the source tag that came
     *  with the refreshed Harness catalog ids. */
    public static final String KEY_HARNESS_CATALOG_TAG =
        "harness_catalog_tag";
    /** Prefix of the SharedPreferences key holding one model's
     *  pinned wire name (NG9): the full key is this prefix plus
     *  the model id, and the value is the pin name. */
    public static final String WIRE_PIN_PREFIX = "wire_pin_";

    /** JSON field names for one record, on disk and on the wire. */
    public static final String FIELD_ID = "id";
    public static final String FIELD_PRESET_ID = "presetId";
    public static final String FIELD_NAME = "name";
    public static final String FIELD_BASE_URL = "baseUrl";
    public static final String FIELD_DEFAULT_MODEL = "defaultModel";
    public static final String FIELD_HAS_KEY = "hasKey";
    public static final String FIELD_ENABLED = "enabled";
    /** The request wire this provider speaks, as a pin name
     *  ("CHAT_COMPLETIONS", "ANTHROPIC", "OPENAI_RESPONSES",
     *  "GEMINI"); "" reads as the chat wire, which is what
     *  every record stored before NG10 R3 means. */
    public static final String FIELD_WIRE = "wire";

    /** Record ids are this prefix plus a random UUID. */
    public static final String ID_PREFIX = "p";

    /** One configured provider. Fields are public and mutable so
     *  the settings screens can edit a record and save it back. */
    public static final class Record {
        public String id;
        public String presetId;
        public String name;
        public String baseUrl;
        public String defaultModel;
        public boolean hasKey;
        public boolean enabled;
        /** The wire pin name this provider speaks (NG10 R3);
         *  "" means the chat wire. */
        public String wire;

        /** A fresh record for a preset the user just picked. The
         *  id is generated here; the record starts enabled, with
         *  no key and no default model until the caller sets them. */
        public Record(String presetId, String name, String baseUrl) {
            this.id = ID_PREFIX + UUID.randomUUID().toString();
            this.presetId = presetId == null ? "" : presetId;
            this.name = name == null ? "" : name;
            this.baseUrl = baseUrl == null ? "" : baseUrl;
            this.defaultModel = "";
            this.hasKey = false;
            this.enabled = true;
            this.wire = "";
        }

        private Record(String id, String presetId, String name,
                       String baseUrl, String defaultModel,
                       boolean hasKey, boolean enabled, String wire) {
            this.id = id;
            this.presetId = presetId;
            this.name = name;
            this.baseUrl = baseUrl;
            this.defaultModel = defaultModel;
            this.hasKey = hasKey;
            this.enabled = enabled;
            this.wire = wire == null ? "" : wire;
        }

        /** The wire pin name in force: the stored word, or
         *  the chat wire's pin name when the record predates
         *  wire typing or never picked one. */
        public String wirePin() {
            return wire == null || wire.isEmpty()
                ? "CHAT_COMPLETIONS" : wire;
        }
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static JSONObject toJson(Record r) throws Exception {
        JSONObject o = new JSONObject();
        o.put(FIELD_ID, r.id);
        o.put(FIELD_PRESET_ID, r.presetId);
        o.put(FIELD_NAME, r.name);
        o.put(FIELD_BASE_URL, r.baseUrl);
        o.put(FIELD_DEFAULT_MODEL, r.defaultModel);
        o.put(FIELD_HAS_KEY, r.hasKey);
        o.put(FIELD_ENABLED, r.enabled);
        o.put(FIELD_WIRE, r.wire == null ? "" : r.wire);
        return o;
    }

    private static Record fromJson(JSONObject o) {
        return new Record(
            o.optString(FIELD_ID, ""),
            o.optString(FIELD_PRESET_ID, ""),
            o.optString(FIELD_NAME, ""),
            o.optString(FIELD_BASE_URL, ""),
            o.optString(FIELD_DEFAULT_MODEL, ""),
            o.optBoolean(FIELD_HAS_KEY, false),
            o.optBoolean(FIELD_ENABLED, true),
            o.optString(FIELD_WIRE, ""));
    }

    private static boolean writeAll(Context ctx, List<Record> records) {
        try {
            JSONArray rows = new JSONArray();
            for (Record r : records) rows.put(toJson(r));
            prefs(ctx).edit()
                .putString(KEY_PROVIDERS, rows.toString())
                .apply();
            return true;
        } catch (Exception e) {
            diag("provider store: save failed ("
                + e.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** The display name the built-in provider carried before
     *  0.36.58 renamed it to Alpha83. A stored record still
     *  carrying this exact name under the built-in preset id
     *  is the old default, not a name the user picked. */
    private static final String PRE_0_36_58_HARNESS_NAME = "Harness";

    /** Every configured provider, in saved order. Empty on any
     *  read or parse failure, with a diagnostic line saying why. */
    public static List<Record> list(Context ctx) {
        List<Record> out = new ArrayList<Record>();
        try {
            String raw = prefs(ctx).getString(KEY_PROVIDERS, null);
            if (raw == null || raw.isEmpty()) return out;
            JSONArray rows = new JSONArray(raw);
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row != null) out.add(fromJson(row));
            }
        } catch (Exception e) {
            diag("provider store: list read failed ("
                + e.getClass().getSimpleName()
                + "), returning an empty list");
            return new ArrayList<Record>();
        }
        // 0.36.58 stored-value migration, in the 0.36.8 feed
        // URL shape: a built-in provider record still carrying
        // the old default display name is renamed to the
        // current catalog name on load and the rename is
        // written back, so upgraded installs show Alpha83
        // everywhere the stored name is rendered. Any other
        // name is left alone.
        boolean renamed = false;
        for (Record r : out) {
            if (HarnessStore.PRESET_ID.equals(r.presetId)
                && PRE_0_36_58_HARNESS_NAME.equals(r.name)) {
                r.name = ProviderCatalog.HARNESS_NAME;
                renamed = true;
            }
        }
        if (renamed) writeAll(ctx, out);
        return out;
    }

    /** The record with this id, or null when none carries it. */
    public static Record get(Context ctx, String id) {
        if (id == null) return null;
        for (Record r : list(ctx)) {
            if (id.equals(r.id)) return r;
        }
        return null;
    }

    /** Insert a record, or replace the stored one with the same id. */
    public static void save(Context ctx, Record record) {
        if (record == null || record.id == null) {
            diag("provider store: save refused, record or id missing");
            return;
        }
        List<Record> records = list(ctx);
        boolean replaced = false;
        for (int i = 0; i < records.size(); i++) {
            if (record.id.equals(records.get(i).id)) {
                records.set(i, record);
                replaced = true;
                break;
            }
        }
        if (!replaced) records.add(record);
        writeAll(ctx, records);
    }

    /** Remove the record with this id. When the removed record was
     *  the active one, the active selection is cleared too, so no
     *  screen is left pointing at a provider that is gone. */
    public static void delete(Context ctx, String id) {
        if (id == null) {
            diag("provider store: delete refused, id missing");
            return;
        }
        List<Record> records = list(ctx);
        List<Record> kept = new ArrayList<Record>();
        boolean removed = false;
        for (Record r : records) {
            if (id.equals(r.id)) {
                removed = true;
            } else {
                kept.add(r);
            }
        }
        if (removed) writeAll(ctx, kept);
        if (id.equals(activeId(ctx))) clearActive(ctx);
    }

    /** The active provider record id, or an empty string when no
     *  provider is active. */
    public static String activeId(Context ctx) {
        try {
            String v = prefs(ctx).getString(KEY_ACTIVE_ID, null);
            return v == null ? "" : v;
        } catch (Exception e) {
            diag("provider store: active id read failed ("
                + e.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /** The active model id, or an empty string when none is set. */
    public static String activeModel(Context ctx) {
        try {
            String v = prefs(ctx).getString(KEY_ACTIVE_MODEL, null);
            return v == null ? "" : v;
        } catch (Exception e) {
            diag("provider store: active model read failed ("
                + e.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /** Set the active provider and, with it, the active model.
     *  A plain set is not an explicit pick, so it clears the
     *  pinned flag: the router may route this selection. */
    public static void setActive(Context ctx, String id, String modelId) {
        try {
            prefs(ctx).edit()
                .putString(KEY_ACTIVE_ID, id == null ? "" : id)
                .putString(KEY_ACTIVE_MODEL, modelId == null ? "" : modelId)
                .putBoolean(KEY_ACTIVE_PINNED, false)
                .apply();
        } catch (Exception e) {
            diag("provider store: set active failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /** Set the active provider and model as an explicit pick.
     *  A pinned selection is one the user chose on purpose, so
     *  the router leaves it alone unless a turn forces a route. */
    public static void setActivePinned(Context ctx, String id,
                                       String modelId) {
        try {
            prefs(ctx).edit()
                .putString(KEY_ACTIVE_ID, id == null ? "" : id)
                .putString(KEY_ACTIVE_MODEL, modelId == null ? "" : modelId)
                .putBoolean(KEY_ACTIVE_PINNED, true)
                .apply();
        } catch (Exception e) {
            diag("provider store: set active pinned failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /** True when the active selection is an explicit, pinned pick. */
    public static boolean activePinned(Context ctx) {
        try {
            return prefs(ctx).getBoolean(KEY_ACTIVE_PINNED, false);
        } catch (Exception e) {
            diag("provider store: active pinned read failed ("
                + e.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** Clear the active provider and model selection. */
    public static void clearActive(Context ctx) {
        try {
            prefs(ctx).edit()
                .remove(KEY_ACTIVE_ID)
                .remove(KEY_ACTIVE_MODEL)
                .remove(KEY_ACTIVE_PINNED)
                .apply();
        } catch (Exception e) {
            diag("provider store: clear active failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    // Custom models (NG11)

    /** One user-added custom model. The reasoning flag is
     *  Boolean.TRUE when the user checked the reasoning box and
     *  null when the box was unchecked; false is never stored,
     *  so null here means the stored entry carried no flag. */
    public static final class CustomModel {
        public final String id;
        public final Boolean reasoning;

        public CustomModel(String id, Boolean reasoning) {
            this.id = id;
            this.reasoning = reasoning;
        }
    }

    /** The custom models stored for one provider, in stored
     *  order. Empty on any read or parse failure, with a
     *  diagnostic line saying why. */
    public static List<CustomModel> customModels(Context ctx,
                                                 String providerId) {
        List<CustomModel> out = new ArrayList<CustomModel>();
        if (ctx == null || providerId == null
                || providerId.trim().isEmpty()) {
            return out;
        }
        try {
            String raw = prefs(ctx).getString(
                CUSTOM_MODELS_PREFIX + providerId, null);
            if (raw == null || raw.isEmpty()) return out;
            JSONArray rows = new JSONArray(raw);
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                String id = row.optString("id", "");
                if (id.isEmpty()) continue;
                Boolean reasoning = null;
                if (row.has("reasoning") && !row.isNull("reasoning")) {
                    reasoning = Boolean.valueOf(
                        row.optBoolean("reasoning", false));
                }
                out.add(new CustomModel(id, reasoning));
            }
        } catch (Exception e) {
            diag("provider store: custom models read failed ("
                + e.getClass().getSimpleName()
                + "), returning an empty list");
            return new ArrayList<CustomModel>();
        }
        return out;
    }

    private static void writeCustomModels(Context ctx,
                                          String providerId,
                                          List<CustomModel> models) {
        try {
            if (models == null || models.isEmpty()) {
                prefs(ctx).edit()
                    .remove(CUSTOM_MODELS_PREFIX + providerId)
                    .apply();
                return;
            }
            JSONArray rows = new JSONArray();
            for (CustomModel m : models) {
                JSONObject row = new JSONObject();
                row.put("id", m.id);
                if (Boolean.TRUE.equals(m.reasoning)) {
                    row.put("reasoning", true);
                }
                row.put("custom", true);
                rows.put(row);
            }
            prefs(ctx).edit()
                .putString(CUSTOM_MODELS_PREFIX + providerId,
                    rows.toString())
                .apply();
        } catch (Exception e) {
            diag("provider store: custom models save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * Add one custom model for a provider, or replace the entry
     * that already carries the same id. The entry lands at the
     * front of the stored list either way. A null or blank
     * provider id, the local provider id, and a null or blank
     * model id are silently ignored. There is no count cap.
     */
    public static void addCustomModel(Context ctx, String providerId,
                                      String modelId,
                                      Boolean reasoning) {
        if (ctx == null || providerId == null
                || providerId.trim().isEmpty()) {
            return;
        }
        if (ModelScope.LOCAL_PROVIDER_ID.equals(providerId)) return;
        if (modelId == null || modelId.trim().isEmpty()) return;
        String id = modelId.trim();
        Boolean stored = Boolean.TRUE.equals(reasoning)
            ? Boolean.TRUE : null;
        List<CustomModel> kept = new ArrayList<CustomModel>();
        for (CustomModel m : customModels(ctx, providerId)) {
            if (!id.equals(m.id)) kept.add(m);
        }
        kept.add(0, new CustomModel(id, stored));
        writeCustomModels(ctx, providerId, kept);
    }

    /** Remove one custom model from a provider. When the list
     *  empties, the SharedPreferences key is removed entirely. */
    public static void removeCustomModel(Context ctx,
                                         String providerId,
                                         String modelId) {
        if (ctx == null || providerId == null
                || providerId.trim().isEmpty()) {
            return;
        }
        if (modelId == null || modelId.trim().isEmpty()) return;
        String id = modelId.trim();
        List<CustomModel> kept = new ArrayList<CustomModel>();
        for (CustomModel m : customModels(ctx, providerId)) {
            if (!id.equals(m.id)) kept.add(m);
        }
        writeCustomModels(ctx, providerId, kept);
    }

    // Harness persistence (NG9)

    /** The refreshed Harness catalog model ids, in stored order.
     *  Empty on any read or parse failure. */
    public static List<String> harnessCatalogIds(Context ctx) {
        List<String> out = new ArrayList<String>();
        if (ctx == null) return out;
        try {
            String raw = prefs(ctx).getString(
                KEY_HARNESS_CATALOG_IDS, null);
            if (raw == null || raw.isEmpty()) return out;
            JSONArray rows = new JSONArray(raw);
            for (int i = 0; i < rows.length(); i++) {
                String id = rows.optString(i, "");
                if (!id.isEmpty()) out.add(id);
            }
        } catch (Exception e) {
            diag("provider store: harness catalog ids read failed ("
                + e.getClass().getSimpleName()
                + "), returning an empty list");
            return new ArrayList<String>();
        }
        return out;
    }

    /** The source tag stored with the Harness catalog, or an
     *  empty string when none is set. */
    public static String harnessCatalogTag(Context ctx) {
        if (ctx == null) return "";
        try {
            String v = prefs(ctx).getString(
                KEY_HARNESS_CATALOG_TAG, null);
            return v == null ? "" : v;
        } catch (Exception e) {
            diag("provider store: harness catalog tag read failed ("
                + e.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /** Save the refreshed Harness catalog ids and their source
     *  tag together, so the pool the core builds always pairs
     *  one refresh's ids with that refresh's tag. */
    public static void saveHarnessCatalog(Context ctx,
                                          List<String> ids,
                                          String tag) {
        if (ctx == null) return;
        try {
            JSONArray rows = new JSONArray();
            if (ids != null) {
                for (String id : ids) {
                    if (id != null && !id.isEmpty()) rows.put(id);
                }
            }
            prefs(ctx).edit()
                .putString(KEY_HARNESS_CATALOG_IDS, rows.toString())
                .putString(KEY_HARNESS_CATALOG_TAG,
                    tag == null ? "" : tag)
                .apply();
        } catch (Exception e) {
            diag("provider store: harness catalog save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /** The pinned wire name for one model, or an empty string
     *  when no pin is stored for it. */
    public static String wirePin(Context ctx, String modelId) {
        if (ctx == null || modelId == null || modelId.isEmpty()) {
            return "";
        }
        try {
            String v = prefs(ctx).getString(
                WIRE_PIN_PREFIX + modelId, null);
            return v == null ? "" : v;
        } catch (Exception e) {
            diag("provider store: wire pin read failed ("
                + e.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /** Save the pinned wire name for one model. A null or blank
     *  pin name removes the stored pin instead. */
    public static void saveWirePin(Context ctx, String modelId,
                                   String pinName) {
        if (ctx == null || modelId == null || modelId.isEmpty()) {
            return;
        }
        try {
            if (pinName == null || pinName.trim().isEmpty()) {
                prefs(ctx).edit()
                    .remove(WIRE_PIN_PREFIX + modelId)
                    .apply();
            } else {
                prefs(ctx).edit()
                    .putString(WIRE_PIN_PREFIX + modelId, pinName)
                    .apply();
            }
        } catch (Exception e) {
            diag("provider store: wire pin save failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }
}

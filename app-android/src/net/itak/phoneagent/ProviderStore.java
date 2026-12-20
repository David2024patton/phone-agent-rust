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

    /** JSON field names for one record, on disk and on the wire. */
    public static final String FIELD_ID = "id";
    public static final String FIELD_PRESET_ID = "presetId";
    public static final String FIELD_NAME = "name";
    public static final String FIELD_BASE_URL = "baseUrl";
    public static final String FIELD_DEFAULT_MODEL = "defaultModel";
    public static final String FIELD_HAS_KEY = "hasKey";
    public static final String FIELD_ENABLED = "enabled";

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
        }

        private Record(String id, String presetId, String name,
                       String baseUrl, String defaultModel,
                       boolean hasKey, boolean enabled) {
            this.id = id;
            this.presetId = presetId;
            this.name = name;
            this.baseUrl = baseUrl;
            this.defaultModel = defaultModel;
            this.hasKey = hasKey;
            this.enabled = enabled;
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
            o.optBoolean(FIELD_ENABLED, true));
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
}

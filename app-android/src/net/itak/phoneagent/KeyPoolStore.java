package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * Multiple API keys per provider with rotation (KG8), built
 * to the original AndroidHarness shape (ProviderKeyPool and
 * RotatingKeyProvider in the original's llm package).
 *
 * A pool holds up to the configured number of named keys per
 * provider record, each with its own enabled switch, plus one
 * rotate switch for the pool. The metadata (key id, label,
 * enabled, rotate) lives in app-private SharedPreferences
 * under the provider record id; every key VALUE lives only
 * in KeyVault, under the record id for the legacy default key
 * and under recordId#keyId for every pooled key, wrapped by
 * the Android Keystore exactly like the single key before it.
 *
 * A provider saved before pools existed has no metadata: its
 * single KeyVault key reads here as a one-entry pool whose
 * entry id is "default", so nothing about an upgraded install
 * changes until the person adds a second key.
 *
 * Rotation itself is the core's call (pa-key-pool through
 * Core.nativeKeyPoolStartIndex and nativeKeyPoolCanRotate):
 * this class only stores the pool and hands the generate
 * road the enabled values in attempt order. Key values are
 * never logged, never put in a diagnostic line, and never
 * shown; the only display form is KeyVault.mask.
 */
public final class KeyPoolStore {
    private KeyPoolStore() {}

    public static final String PREFS_FILE = "provider_key_pools";

    /** The entry id of the legacy single key, whose value
     *  lives in KeyVault under the bare record id. */
    public static final String DEFAULT_ID = "default";

    /** Separator between record id and key id in a pooled
     *  key's KeyVault record name. */
    public static final String VAULT_SEPARATOR = "#";

    /** Prefix of a generated key id; the full id is this plus
     *  a random UUID, unique inside its pool. */
    public static final String ID_PREFIX = "k";

    /** One pool entry's metadata: id, label, enabled. The
     *  value is not here; it lives in KeyVault. */
    public static final class Entry {
        public final String id;
        public String label;
        public boolean enabled;

        Entry(String id, String label, boolean enabled) {
            this.id = id == null ? "" : id;
            this.label = label == null ? "" : label;
            this.enabled = enabled;
        }
    }

    /** One provider's pool metadata as loaded. */
    public static final class Pool {
        public final List<Entry> entries = new ArrayList<Entry>();
        public boolean rotate = true;
        /** True when metadata was actually stored; false when
         *  the pool was derived from a legacy single key (or
         *  is empty), so a first edit knows to materialize it. */
        public boolean stored = false;

        /** The enabled entries, in saved order. */
        public List<Entry> enabled() {
            List<Entry> out = new ArrayList<Entry>();
            for (Entry e : entries) {
                if (e.enabled) out.add(e);
            }
            return out;
        }
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE,
            Context.MODE_PRIVATE);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try {
            Core.nativePulse(event);
        } catch (Throwable ignored) {}
    }

    /** The KeyVault record name holding one entry's value. */
    public static String vaultRecord(String recordId, String keyId) {
        if (DEFAULT_ID.equals(keyId)) return recordId;
        return recordId + VAULT_SEPARATOR + keyId;
    }

    /** The stored pool for one provider record. A record with
     *  no stored metadata but a legacy KeyVault key reads as
     *  a one-entry default pool; a record with neither reads
     *  as an empty pool. Never throws. */
    public static Pool load(Context ctx, String recordId) {
        Pool pool = new Pool();
        if (ctx == null || recordId == null || recordId.isEmpty()) {
            return pool;
        }
        try {
            String raw = prefs(ctx).getString(recordId, null);
            if (raw != null && !raw.isEmpty()) {
                JSONObject o = new JSONObject(raw);
                pool.rotate = o.optBoolean("rotate", true);
                JSONArray rows = o.optJSONArray("keys");
                if (rows != null) {
                    for (int i = 0; i < rows.length(); i++) {
                        JSONObject row = rows.optJSONObject(i);
                        if (row == null) continue;
                        String id = row.optString("id", "");
                        if (id.isEmpty()) continue;
                        pool.entries.add(new Entry(id,
                            row.optString("label", ""),
                            row.optBoolean("enabled", true)));
                    }
                }
                pool.stored = true;
                return pool;
            }
        } catch (Exception e) {
            diag("key pool: read failed ("
                + e.getClass().getSimpleName()
                + "), returning an empty pool");
            return new Pool();
        }
        if (KeyVault.get(ctx, recordId) != null) {
            pool.entries.add(new Entry(DEFAULT_ID, "", true));
        }
        return pool;
    }

    private static boolean saveMetadata(Context ctx, String recordId,
                                        Pool pool) {
        try {
            JSONObject o = new JSONObject();
            o.put("rotate", pool.rotate);
            JSONArray rows = new JSONArray();
            for (Entry e : pool.entries) {
                JSONObject row = new JSONObject();
                row.put("id", e.id);
                row.put("label", e.label);
                row.put("enabled", e.enabled);
                rows.put(row);
            }
            o.put("keys", rows);
            prefs(ctx).edit().putString(recordId, o.toString()).apply();
            pool.stored = true;
            return true;
        } catch (Exception e) {
            diag("key pool: save failed ("
                + e.getClass().getSimpleName() + ")");
            return false;
        }
    }

    /** The value of one entry, or null when none is stored. */
    public static String value(Context ctx, String recordId, Entry e) {
        if (e == null) return null;
        return KeyVault.get(ctx, vaultRecord(recordId, e.id));
    }

    /** The pool as the core's validation JSON, values
     *  included: it crosses only into the core validator,
     *  which never echoes a value back. */
    private static String poolJson(Context ctx, String recordId,
                                   Pool pool, String extraValue) {
        try {
            JSONObject o = new JSONObject();
            o.put("rotate", pool.rotate);
            JSONArray rows = new JSONArray();
            for (Entry e : pool.entries) {
                JSONObject row = new JSONObject();
                row.put("id", e.id);
                row.put("label", e.label);
                String v = value(ctx, recordId, e);
                row.put("value", v == null ? "" : v);
                row.put("enabled", e.enabled);
                rows.put(row);
            }
            if (extraValue != null) {
                JSONObject row = new JSONObject();
                row.put("id", ID_PREFIX + UUID.randomUUID().toString());
                row.put("label", "");
                row.put("value", extraValue);
                row.put("enabled", true);
                rows.put(row);
            }
            o.put("keys", rows);
            return o.toString();
        } catch (Exception e) {
            diag("key pool: validation build failed ("
                + e.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** The core's validation verdict for the pool as it
     *  stands, or with one candidate value added; an empty
     *  string means the pool is well formed. */
    public static String validate(Context ctx, String recordId,
                                  Pool pool, String extraValue) {
        String json = poolJson(ctx, recordId, pool, extraValue);
        if (json == null) return "The key pool could not be read.";
        try {
            String verdict = Core.nativeKeyPoolValidateJson(json);
            return verdict == null ? "" : verdict;
        } catch (Throwable t) {
            diag("key pool: core validation unavailable ("
                + t.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /**
     * Add one key to a provider's pool. Returns the plain
     * validation verdict when the pool would break a rule
     * (too many keys, a duplicate value, a malformed value),
     * and an empty string on success. The value goes straight
     * to KeyVault; only its metadata lands here.
     */
    public static String addKey(Context ctx, String recordId,
                                String label, String value) {
        if (ctx == null || recordId == null || recordId.isEmpty()
                || value == null || value.isEmpty()) {
            return "Enter a valid API key without spaces or line breaks.";
        }
        Pool pool = load(ctx, recordId);
        String verdict = validate(ctx, recordId, pool, value);
        if (!verdict.isEmpty()) return verdict;
        Entry e = new Entry(ID_PREFIX + UUID.randomUUID().toString(),
            label == null ? "" : label.trim(), true);
        KeyVault.put(ctx, vaultRecord(recordId, e.id), value);
        pool.entries.add(e);
        saveMetadata(ctx, recordId, pool);
        diag("key pool: key added, pool now holds "
            + pool.entries.size() + " keys");
        return "";
    }

    /** Flip one entry's enabled switch. */
    public static void setEnabled(Context ctx, String recordId,
                                  String keyId, boolean enabled) {
        Pool pool = load(ctx, recordId);
        for (Entry e : pool.entries) {
            if (e.id.equals(keyId)) e.enabled = enabled;
        }
        saveMetadata(ctx, recordId, pool);
    }

    /** Flip the pool's rotate switch. */
    public static void setRotate(Context ctx, String recordId,
                                 boolean rotate) {
        Pool pool = load(ctx, recordId);
        pool.rotate = rotate;
        saveMetadata(ctx, recordId, pool);
    }

    /** Remove one entry and its KeyVault value. */
    public static void removeKey(Context ctx, String recordId,
                                 String keyId) {
        Pool pool = load(ctx, recordId);
        List<Entry> kept = new ArrayList<Entry>();
        for (Entry e : pool.entries) {
            if (!e.id.equals(keyId)) kept.add(e);
        }
        KeyVault.remove(ctx, vaultRecord(recordId, keyId));
        pool.entries.clear();
        pool.entries.addAll(kept);
        saveMetadata(ctx, recordId, pool);
        diag("key pool: key removed, pool now holds "
            + pool.entries.size() + " keys");
    }

    /** Remove the whole pool: every entry's value, the legacy
     *  value, and the metadata. Used when a provider record
     *  is deleted. */
    public static void removeAll(Context ctx, String recordId) {
        Pool pool = load(ctx, recordId);
        for (Entry e : pool.entries) {
            KeyVault.remove(ctx, vaultRecord(recordId, e.id));
        }
        KeyVault.remove(ctx, recordId);
        try {
            prefs(ctx).edit().remove(recordId).apply();
        } catch (Exception e) {
            diag("key pool: remove failed ("
                + e.getClass().getSimpleName() + ")");
        }
    }

    /**
     * The single-key editor's write, in the original's
     * replaceDefault shape: change the first enabled key's
     * value without deleting the rest of the pool. A blank
     * value removes the first enabled key; a value already in
     * the pool enables that entry and removes the old default.
     * Returns a validation verdict, empty on success.
     */
    public static String replaceDefaultValue(Context ctx,
                                             String recordId,
                                             String newValue) {
        Pool pool = load(ctx, recordId);
        List<Entry> entries = pool.entries;
        int index = -1;
        for (int i = 0; i < entries.size(); i++) {
            if (entries.get(i).enabled) { index = i; break; }
        }
        if (newValue == null || newValue.isEmpty()) {
            if (index >= 0) {
                Entry gone = entries.remove(index);
                KeyVault.remove(ctx, vaultRecord(recordId, gone.id));
                saveMetadata(ctx, recordId, pool);
            } else if (!pool.stored
                    && KeyVault.get(ctx, recordId) != null) {
                KeyVault.remove(ctx, recordId);
            }
            return "";
        }
        int same = -1;
        for (int i = 0; i < entries.size(); i++) {
            String v = value(ctx, recordId, entries.get(i));
            if (newValue.equals(v)) { same = i; break; }
        }
        if (same >= 0) {
            entries.get(same).enabled = true;
            if (index >= 0 && index != same) {
                Entry gone = entries.remove(index);
                KeyVault.remove(ctx, vaultRecord(recordId, gone.id));
            }
            saveMetadata(ctx, recordId, pool);
            return "";
        }
        String verdict = validate(ctx, recordId, pool,
            index >= 0 ? null : newValue);
        if (!verdict.isEmpty() && index < 0) return verdict;
        if (index >= 0) {
            KeyVault.put(ctx,
                vaultRecord(recordId, entries.get(index).id), newValue);
            if (!pool.stored) saveMetadata(ctx, recordId, pool);
        } else {
            Entry e = new Entry(ID_PREFIX + UUID.randomUUID().toString(),
                "", true);
            KeyVault.put(ctx, vaultRecord(recordId, e.id), newValue);
            entries.add(e);
            saveMetadata(ctx, recordId, pool);
        }
        return "";
    }

    /** The first enabled entry's value, or the legacy single
     *  key when the pool is empty: the value a non-rotating
     *  caller (the connection load, the probe) rides. */
    public static String defaultValue(Context ctx, String recordId) {
        Pool pool = load(ctx, recordId);
        for (Entry e : pool.enabled()) {
            String v = value(ctx, recordId, e);
            if (v != null && !v.isEmpty()) return v;
        }
        if (pool.entries.isEmpty()) {
            return KeyVault.get(ctx, recordId);
        }
        return null;
    }

    /** True when the pool holds keys but none are enabled:
     *  the generate road fails plainly on this, exactly as
     *  the original does. */
    public static boolean hasKeysNoneEnabled(Context ctx,
                                             String recordId) {
        Pool pool = load(ctx, recordId);
        return !pool.entries.isEmpty() && pool.enabled().isEmpty();
    }

    /**
     * The enabled keys' values in attempt order for one
     * request: the core's cursor picks the start (advancing
     * per request when rotate is on) and the order wraps
     * once through the pool. An empty result means the pool
     * is empty and the caller falls back to the legacy
     * single key. Values are returned, never logged.
     */
    public static List<String> orderedValues(Context ctx,
                                             String recordId) {
        List<String> out = new ArrayList<String>();
        Pool pool = load(ctx, recordId);
        List<Entry> enabled = pool.enabled();
        List<String> values = new ArrayList<String>();
        for (Entry e : enabled) {
            String v = value(ctx, recordId, e);
            if (v != null && !v.isEmpty()) values.add(v);
        }
        if (values.isEmpty()) return out;
        int start = 0;
        try {
            start = Core.nativeKeyPoolStartIndex(recordId,
                values.size(), pool.rotate);
        } catch (Throwable t) {
            diag("key pool: core cursor unavailable ("
                + t.getClass().getSimpleName()
                + "), starting at the first key");
        }
        if (start < 0 || start >= values.size()) start = 0;
        for (int i = 0; i < values.size(); i++) {
            out.add(values.get((start + i) % values.size()));
        }
        return out;
    }

    /** Whether a failure with this status and the core's
     *  classified code may advance to the next key. The
     *  decision is the core's (pa-key-pool). */
    public static boolean canRotate(int status, String errorCode) {
        try {
            return Core.nativeKeyPoolCanRotate(status,
                errorCode == null ? "" : errorCode);
        } catch (Throwable t) {
            return status == 401 || status == 402 || status == 403
                || status == 429;
        }
    }

    /** Pulse the rotation advance event (name only). */
    public static void noteAdvance() {
        pulse("key_pool_rotate_advance");
    }

    /** Pulse the pool exhausted event (name only). */
    public static void noteExhausted() {
        pulse("key_pool_exhausted");
    }

    /** Pulse the none-enabled event (name only). */
    public static void noteNoneEnabled() {
        pulse("key_pool_none_enabled");
    }
}

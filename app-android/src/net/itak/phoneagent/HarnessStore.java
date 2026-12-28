package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The shell-side coordinator for the built-in Harness provider
 * (NG9): the pooled free models, the refreshed Kilo catalog, the
 * per-model wire pins, and the key a Harness record may borrow
 * from another OpenCode-branded provider. Pool building, route
 * choice, sanitize, the Zen gate, and the Kilo reply filter all
 * live in the Rust core; this class only moves strings across
 * that seam, reads and writes the ProviderStore persistence the
 * pool and the pins live in, and runs the one catalog refresh
 * fetch. Every method is static, takes the Context first, logs
 * failures through the core diagnostic channel in plain words,
 * and never throws to callers.
 */
public final class HarnessStore {
    private HarnessStore() {}

    /** Preset id of the built-in Harness provider. */
    public static final String PRESET_ID = "harness";

    /** User-Agent sent on every Harness wire request. */
    public static final String USER_AGENT = "Alpha83";

    /** The key literal that means no key: it is never sent on
     *  the wire and never counts as a borrowed key. */
    public static final String KEYLESS_KEY = "harness-keyless";

    /** Cap on the Kilo catalog reply read during a refresh. */
    private static final int REFRESH_BODY_CAP = 1048576;

    /** The outcome of one catalog refresh, fired on the refresh
     *  worker thread. */
    public interface RefreshCallback {
        void onRefreshed(int count);
        void onError(String reason);
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** True when this record is the built-in Harness provider. */
    public static boolean isHarness(ProviderStore.Record rec) {
        return rec != null && PRESET_ID.equals(rec.presetId);
    }

    /** The saved record that stands behind the built-in
     *  provider card (U7), or null when none is saved yet. */
    public static ProviderStore.Record servingRecord(Context ctx) {
        if (ctx == null) return null;
        for (ProviderStore.Record rec : ProviderStore.list(ctx)) {
            if (isHarness(rec)) return rec;
        }
        return null;
    }

    /**
     * The serving record behind the built-in card, creating
     * and saving it from the preset values when none exists
     * yet: the catalog name, the Zen base URL, and the
     * default model from the named settings, with its enabled
     * flag taken from the card toggle. An existing record is
     * returned untouched, apart from the 0.36.58 name migration
     * ProviderStore.list already applies. This is what makes
     * the card a real provider: the record created here is
     * the one RemoteProvider serves through generateHarness.
     */
    public static ProviderStore.Record ensureServingRecord(
            Context ctx) {
        ProviderStore.Record existing = servingRecord(ctx);
        if (existing != null) return existing;
        if (ctx == null) return null;
        ProviderStore.Record rec = new ProviderStore.Record(
            PRESET_ID, ProviderCatalog.HARNESS_NAME,
            ProviderPresets.harnessZenBaseUrl());
        rec.defaultModel = ProviderPresets.harnessDefaultModel();
        rec.enabled = ProviderSettings.harnessEnabled(ctx);
        ProviderStore.save(ctx, rec);
        diag("harness store: serving record created for the "
            + "built-in card");
        try {
            Core.nativePulse("harness_card_record_created");
        } catch (Throwable ignored) {}
        return rec;
    }

    /**
     * Select the built-in provider as the active provider:
     * ensure its serving record, sanitize the model against
     * the live pool, and pin the selection the way an
     * explicit user pick is pinned. Returns the record, or
     * null when no record could be ensured.
     */
    public static ProviderStore.Record selectServing(Context ctx) {
        ProviderStore.Record rec = ensureServingRecord(ctx);
        if (rec == null) return null;
        String saved = ProviderStore.activeModel(ctx);
        String model = sanitize(ctx, rec,
            saved == null || saved.isEmpty()
                ? rec.defaultModel : saved);
        ProviderStore.setActivePinned(ctx, rec.id, model);
        diag("harness store: built-in provider selected, model "
            + model);
        try {
            Core.nativePulse("harness_card_selected");
        } catch (Throwable ignored) {}
        return rec;
    }

    /**
     * The core card decision for the built-in card (U7), as a
     * JSON object string: name, presetId, builtIn,
     * totalModels, enabledModels, serving, active, and
     * statusLine, computed from the live pool. An empty
     * string on any failure; callers fall back to formatting
     * the pool size themselves rather than inventing counts.
     */
    public static String cardJson(Context ctx, boolean isActive) {
        if (ctx == null) return "";
        try {
            String json = Core.nativeHarnessCardJson(poolJson(ctx),
                ProviderSettings.harnessEnabled(ctx), isActive);
            return json == null ? "" : json;
        } catch (Throwable t) {
            diag("harness store: card decision failed ("
                + t.getClass().getSimpleName() + ")");
            return "";
        }
    }

    private static String idsJson(Context ctx) {
        try {
            JSONArray rows = new JSONArray();
            for (String id : ProviderStore.harnessCatalogIds(ctx)) {
                rows.put(id);
            }
            return rows.toString();
        } catch (Exception e) {
            diag("harness store: catalog ids build failed ("
                + e.getClass().getSimpleName() + ")");
            return "[]";
        }
    }

    /**
     * The current Harness pool as a JSON array string of
     * {"id", "route", "note"} rows, built by the core from the
     * stored catalog tag and ids. An empty array string on any
     * failure.
     */
    public static String poolJson(Context ctx) {
        if (ctx == null) return "[]";
        try {
            String json = Core.nativeHarnessPoolJson(
                ProviderStore.harnessCatalogTag(ctx), idsJson(ctx));
            return json == null || json.isEmpty() ? "[]" : json;
        } catch (Throwable t) {
            diag("harness store: pool build failed ("
                + t.getClass().getSimpleName()
                + "), using an empty pool");
            return "[]";
        }
    }

    /** The pooled model ids, in pool order. */
    public static List<String> poolIds(Context ctx) {
        List<String> out = new ArrayList<String>();
        try {
            JSONArray rows = new JSONArray(poolJson(ctx));
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                String id = row.optString("id", "");
                if (!id.isEmpty()) out.add(id);
            }
        } catch (Exception e) {
            diag("harness store: pool ids parse failed ("
                + e.getClass().getSimpleName()
                + "), returning an empty list");
            return new ArrayList<String>();
        }
        return out;
    }

    /** The pool note for one pooled model id, or an empty string
     *  when the model is not in the pool. */
    public static String poolNote(Context ctx, String modelId) {
        if (modelId == null || modelId.isEmpty()) return "";
        try {
            JSONArray rows = new JSONArray(poolJson(ctx));
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                if (modelId.equals(row.optString("id", ""))) {
                    return row.optString("note", "");
                }
            }
        } catch (Exception e) {
            diag("harness store: pool note parse failed ("
                + e.getClass().getSimpleName() + ")");
        }
        return "";
    }

    /**
     * The pooled route for one model: "kilo", "pollinations",
     * or an empty string when the model is not pooled and so
     * takes the custom Zen road instead.
     */
    public static String route(Context ctx, String modelId) {
        if (ctx == null || modelId == null || modelId.isEmpty()) {
            return "";
        }
        try {
            String json = Core.nativeHarnessRouteJson(
                poolJson(ctx), modelId);
            if (json == null || json.isEmpty()) return "";
            JSONObject o = new JSONObject(json);
            String route = o.optString("route", "");
            return route == null ? "" : route;
        } catch (Throwable t) {
            diag("harness store: route lookup failed ("
                + t.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /** The custom model ids stored for this record, in stored
     *  order. */
    public static List<String> customIds(Context ctx,
                                         ProviderStore.Record rec) {
        List<String> out = new ArrayList<String>();
        if (ctx == null || rec == null || rec.id == null) return out;
        for (ProviderStore.CustomModel m
                : ProviderStore.customModels(ctx, rec.id)) {
            if (m != null && m.id != null && !m.id.isEmpty()) {
                out.add(m.id);
            }
        }
        return out;
    }

    /** The custom model ids for this record as a JSON array
     *  string, the shape the core harness calls take. */
    public static String customIdsJson(Context ctx,
                                       ProviderStore.Record rec) {
        try {
            JSONArray rows = new JSONArray();
            for (String id : customIds(ctx, rec)) rows.put(id);
            return rows.toString();
        } catch (Exception e) {
            diag("harness store: custom ids build failed ("
                + e.getClass().getSimpleName() + ")");
            return "[]";
        }
    }

    /**
     * The model a Harness turn should actually run: the saved
     * model when it is still available, else the core's
     * replacement. Falls back to the saved model itself when
     * the core gives no answer.
     */
    public static String sanitize(Context ctx,
                                  ProviderStore.Record rec,
                                  String savedModel) {
        String saved = savedModel == null ? "" : savedModel;
        if (ctx == null || rec == null) return saved;
        try {
            String out = Core.nativeHarnessSanitize(
                poolJson(ctx), customIdsJson(ctx, rec), saved);
            return out == null || out.isEmpty() ? saved : out;
        } catch (Throwable t) {
            diag("harness store: sanitize failed ("
                + t.getClass().getSimpleName()
                + "), keeping the saved model");
            return saved;
        }
    }

    /**
     * The Zen gate verdict for one custom model: an empty string
     * when the gate passes, else the core's plain-words error,
     * passed through untouched so the caller can show it as is.
     */
    public static String zenGateError(Context ctx,
                                      ProviderStore.Record rec,
                                      String modelId) {
        if (ctx == null || rec == null) return "";
        try {
            String json = Core.nativeHarnessZenGateJson(
                poolJson(ctx), customIdsJson(ctx, rec),
                modelId == null ? "" : modelId);
            if (json == null || json.isEmpty()) return "";
            JSONObject o = new JSONObject(json);
            if (o.optBoolean("ok", false)) return "";
            return o.optString("error", "");
        } catch (Throwable t) {
            diag("harness store: zen gate check failed ("
                + t.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /**
     * The wire token pinned for one model ("chat", "anthropic",
     * or "responses"), or an empty string when no pin is stored
     * or the stored pin name names no wire.
     */
    public static String pinToken(Context ctx, String modelId) {
        if (ctx == null) return "";
        String pin = ProviderStore.wirePin(ctx, modelId);
        if (pin == null || pin.isEmpty()) return "";
        try {
            String token = Core.nativeHarnessWireToken(pin);
            return token == null ? "" : token;
        } catch (Throwable t) {
            diag("harness store: wire pin read failed ("
                + t.getClass().getSimpleName() + ")");
            return "";
        }
    }

    /** Pin one model to a wire token, stored under the pin name
     *  the core gives for that token. A blank token clears the
     *  pin. */
    public static void savePin(Context ctx, String modelId,
                               String wireToken) {
        if (ctx == null || modelId == null || modelId.isEmpty()) {
            return;
        }
        if (wireToken == null || wireToken.isEmpty()) {
            ProviderStore.saveWirePin(ctx, modelId, "");
            return;
        }
        try {
            String pinName = Core.nativeHarnessPinName(wireToken);
            ProviderStore.saveWirePin(ctx, modelId,
                pinName == null ? "" : pinName);
        } catch (Throwable t) {
            diag("harness store: wire pin save failed ("
                + t.getClass().getSimpleName() + ")");
        }
    }

    /**
     * The API key of the first other configured provider whose
     * config is OpenCode-branded, per the core check, or an
     * empty string when no provider lends a key. The caller
     * checks the record's own key first; this is only the
     * borrowed fallback. The keyless literal never counts.
     */
    public static String borrowedKey(Context ctx,
                                     ProviderStore.Record self) {
        if (ctx == null) return "";
        try {
            for (ProviderStore.Record other
                    : ProviderStore.list(ctx)) {
                if (other == null || other.id == null) continue;
                if (self != null && other.id.equals(self.id)) {
                    continue;
                }
                if (!other.hasKey) continue;
                boolean branded;
                try {
                    branded = Core.nativeHarnessBranded(
                        other.presetId, other.baseUrl, other.name);
                } catch (Throwable t) {
                    diag("harness store: branded check failed ("
                        + t.getClass().getSimpleName() + ")");
                    return "";
                }
                if (!branded) continue;
                String key = KeyVault.get(ctx, other.id);
                if (key != null && !key.isEmpty()
                        && !KEYLESS_KEY.equals(key)) {
                    return key;
                }
            }
        } catch (Exception e) {
            diag("harness store: borrowed key lookup failed ("
                + e.getClass().getSimpleName() + ")");
        }
        return "";
    }

    /**
     * Refresh the Harness catalog from the Kilo model list, on a
     * background thread. A filtered reply with models saves the
     * ids under the config source tag and reports the count; a
     * filtered reply with an error passes that error wording to
     * the callback untouched, because the core owns the exact
     * wording. Any other failure reports a plain-words network
     * error. The callback fires on the background thread.
     */
    public static void refresh(final Context ctx,
                               final RefreshCallback cb) {
        final Context appCtx = ctx != null
            ? ctx.getApplicationContext() : null;
        new Thread(() -> {
            if (appCtx == null) {
                if (cb != null) {
                    cb.onError("Could not reach api.kilo.ai."
                        + " Check the network.");
                }
                return;
            }
            String base = ProviderPresets.harnessKiloBaseUrl();
            HttpURLConnection conn = null;
            try {
                // KG9: the catalog fetch rides the global
                // proxy like every provider request.
                conn = ProviderNetwork.openProxyOnly(appCtx, null,
                    RemoteProvider.joinUrl(base, "models"));
                conn.setRequestMethod("GET");
                conn.setConnectTimeout(ProviderPresets.configInt(
                    ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
                conn.setReadTimeout(ProviderPresets.configInt(
                    ProviderPresets.CONFIG_READ_TIMEOUT_MS, 30000));
                conn.setRequestProperty("User-Agent", USER_AGENT);
                int status = conn.getResponseCode();
                if (status < 200 || status >= 300) {
                    diag("harness store: catalog refresh failed,"
                        + " kilo models list HTTP " + status);
                    if (cb != null) {
                        cb.onError("Could not reach " + hostOf(base)
                            + ". Check the network.");
                    }
                    return;
                }
                String body = readUpTo(conn.getInputStream(),
                    REFRESH_BODY_CAP);
                String filtered = Core.nativeHarnessKiloFilterJson(
                    body == null ? "" : body);
                JSONObject o = new JSONObject(
                    filtered == null ? "{}" : filtered);
                JSONArray models = o.optJSONArray("models");
                if (models != null) {
                    List<String> ids = new ArrayList<String>();
                    for (int i = 0; i < models.length(); i++) {
                        String id = models.optString(i, "");
                        if (!id.isEmpty()) ids.add(id);
                    }
                    ProviderStore.saveHarnessCatalog(appCtx, ids,
                        ProviderPresets.harnessCatalogSourceTag());
                    diag("harness store: catalog refreshed, "
                        + ids.size() + " models");
                    if (cb != null) cb.onRefreshed(ids.size());
                    return;
                }
                String error = o.optString("error", "");
                if (error != null && !error.isEmpty()) {
                    if (cb != null) cb.onError(error);
                    return;
                }
                diag("harness store: catalog refresh failed,"
                    + " the kilo filter reply held neither models"
                    + " nor an error");
                if (cb != null) {
                    cb.onError("Could not reach " + hostOf(base)
                        + ". Check the network.");
                }
            } catch (Throwable t) {
                diag("harness store: catalog refresh failed ("
                    + t.getClass().getSimpleName() + ")");
                if (cb != null) {
                    cb.onError("Could not reach " + hostOf(base)
                        + ". Check the network.");
                }
            } finally {
                if (conn != null) {
                    try { conn.disconnect(); } catch (Throwable ignored) {}
                }
            }
        }).start();
    }

    private static String hostOf(String baseUrl) {
        try {
            String h = new URL(baseUrl).getHost();
            if (h != null && !h.isEmpty()) return h;
        } catch (Exception ignored) {}
        return baseUrl == null || baseUrl.isEmpty()
            ? "api.kilo.ai" : baseUrl;
    }

    private static String readUpTo(InputStream in, int cap) {
        if (in == null) return "";
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while (out.size() < cap
                    && (n = in.read(buf)) != -1) {
                int take = Math.min(n, cap - out.size());
                out.write(buf, 0, take);
            }
            return new String(out.toByteArray(),
                StandardCharsets.UTF_8);
        } catch (Exception e) {
            return "";
        }
    }
}

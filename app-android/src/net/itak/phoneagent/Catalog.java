package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The model catalog face: facts about cloud models (context
 * window, output cap, capability flags, per-token prices),
 * search over the catalog, and cost estimates, all owned by
 * the Rust core through the catalog seam. This class only
 * parses the core's JSON answers, memoizes lookups for the
 * life of the process, and hands out plain holders. The
 * catalog fetch settings (URL, refresh interval, fetch
 * timeout, bundled snapshot date) come from the core config
 * JSON, parsed once; they are never literals here beyond
 * the fallbacks used when that config cannot be read.
 * CatalogStore owns the on-device cache file and the
 * refresh that feeds loadCacheJson.
 */
public final class Catalog {
    private Catalog() {}

    /** Config keys in the JSON Core.nativeCatalogConfigJson
     *  hands back. */
    public static final String CONFIG_URL = "url";
    public static final String CONFIG_REFRESH_INTERVAL_HOURS =
        "refreshIntervalHours";
    public static final String CONFIG_FETCH_TIMEOUT_MS =
        "fetchTimeoutMs";
    public static final String CONFIG_SNAPSHOT_DATE = "snapshotDate";

    /** Fallbacks used only when the core catalog config
     *  cannot be read. */
    public static final long FALLBACK_REFRESH_INTERVAL_HOURS = 24;
    public static final int FALLBACK_FETCH_TIMEOUT_MS = 20000;

    /** How many hits one search asks the core for. */
    public static final int SEARCH_LIMIT = 50;

    /** Milliseconds in one hour, for the refresh interval. */
    private static final long HOUR_MS = 3600_000L;

    /** Separator inside a memo key. */
    private static final String KEY_SEPARATOR = "\n";

    /** One model's facts, exactly as the core reports them.
     *  A window or output cap of 0 means the catalog does
     *  not know it; a null price means the catalog does not
     *  price that side of the model. */
    public static final class Facts {
        public final long window;
        public final long maxOutput;
        public final boolean reasoning;
        public final boolean toolCall;
        public final boolean vision;
        public final Double inputPrice;
        public final Double outputPrice;

        Facts(long window, long maxOutput, boolean reasoning,
              boolean toolCall, boolean vision, Double inputPrice,
              Double outputPrice) {
            this.window = window;
            this.maxOutput = maxOutput;
            this.reasoning = reasoning;
            this.toolCall = toolCall;
            this.vision = vision;
            this.inputPrice = inputPrice;
            this.outputPrice = outputPrice;
        }
    }

    /** One search hit: the provider and model names beside
     *  the model's facts. */
    public static final class Hit {
        public final String providerId;
        public final String providerName;
        public final String modelId;
        public final String modelName;
        public final Facts facts;

        Hit(String providerId, String providerName, String modelId,
            String modelName, Facts facts) {
            this.providerId = providerId;
            this.providerName = providerName;
            this.modelId = modelId;
            this.modelName = modelName;
            this.facts = facts;
        }
    }

    /** Memoized lookups by provider key and model id. Only
     *  found facts are memoized; a miss asks the core again,
     *  so a model the next cache load adds is never hidden
     *  by an old miss. Guarded by its own monitor. */
    private static final Map<String, Facts> MEMO =
        new HashMap<String, Facts>();

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    // ----------------------------------------------------------
    // Config, parsed once from the core
    // ----------------------------------------------------------

    private static boolean configLoaded;
    private static String cfgUrl = "";
    private static long cfgRefreshIntervalHours =
        FALLBACK_REFRESH_INTERVAL_HOURS;
    private static int cfgFetchTimeoutMs = FALLBACK_FETCH_TIMEOUT_MS;
    private static String cfgSnapshotDate = "";

    private static synchronized void loadConfigOnce() {
        if (configLoaded) return;
        configLoaded = true;
        try {
            String json = Core.nativeCatalogConfigJson();
            if (json == null || json.isEmpty()) return;
            JSONObject o = new JSONObject(json);
            cfgUrl = o.optString(CONFIG_URL, "");
            long hours = o.optLong(CONFIG_REFRESH_INTERVAL_HOURS, 0);
            if (hours > 0) cfgRefreshIntervalHours = hours;
            int timeout = o.optInt(CONFIG_FETCH_TIMEOUT_MS, 0);
            if (timeout > 0) cfgFetchTimeoutMs = timeout;
            cfgSnapshotDate = o.optString(CONFIG_SNAPSHOT_DATE, "");
        } catch (Exception e) {
            diag("catalog: config parse failed ("
                + e.getClass().getSimpleName()
                + "), using the fallback fetch settings");
        }
    }

    /** The models.dev catalog URL the cache refresh fetches. */
    public static String url() {
        loadConfigOnce();
        return cfgUrl;
    }

    /** How long a fetched cache stays fresh, in milliseconds. */
    public static long refreshIntervalMs() {
        loadConfigOnce();
        return cfgRefreshIntervalHours * HOUR_MS;
    }

    /** Connect and read timeout for one catalog fetch. */
    public static int fetchTimeoutMs() {
        loadConfigOnce();
        return cfgFetchTimeoutMs;
    }

    /** The date of the catalog snapshot bundled in the core,
     *  which serves until the first fetch lands. */
    public static String snapshotDate() {
        loadConfigOnce();
        return cfgSnapshotDate;
    }

    // ----------------------------------------------------------
    // Facts, search, estimates
    // ----------------------------------------------------------

    private static Double priceOrNull(JSONObject o, String key) {
        try {
            if (o == null || o.isNull(key)) return null;
            return Double.valueOf(o.getDouble(key));
        } catch (Exception e) {
            return null;
        }
    }

    private static Facts factsFrom(JSONObject o) {
        if (o == null) return null;
        return new Facts(
            o.optLong("window", 0),
            o.optLong("maxOutput", 0),
            o.optBoolean("reasoning", false),
            o.optBoolean("toolCall", false),
            o.optBoolean("vision", false),
            priceOrNull(o, "inputPrice"),
            priceOrNull(o, "outputPrice"));
    }

    /**
     * The facts for one model under one provider key, or
     * null when the serving catalog does not carry it.
     * Found facts are memoized until the next cache load.
     */
    public static Facts lookup(String providerKey, String modelId) {
        if (providerKey == null || modelId == null) return null;
        String memoKey = providerKey + KEY_SEPARATOR + modelId;
        synchronized (MEMO) {
            Facts hit = MEMO.get(memoKey);
            if (hit != null) return hit;
        }
        Facts facts = null;
        try {
            String json = Core.nativeCatalogLookup(providerKey, modelId);
            if (json != null && !json.isEmpty()) {
                JSONObject o = new JSONObject(json);
                if (o.optBoolean("found", false)) facts = factsFrom(o);
            }
        } catch (Exception e) {
            diag("catalog: lookup parse failed ("
                + e.getClass().getSimpleName() + ")");
        }
        if (facts != null) {
            synchronized (MEMO) {
                MEMO.put(memoKey, facts);
            }
        }
        return facts;
    }

    /**
     * Catalog matches for a query, best first, capped at
     * SEARCH_LIMIT. An empty list on any failure.
     */
    public static List<Hit> search(String query) {
        List<Hit> out = new ArrayList<Hit>();
        try {
            String json = Core.nativeCatalogSearch(
                query == null ? "" : query, SEARCH_LIMIT);
            if (json == null || json.isEmpty()) return out;
            JSONArray rows = new JSONArray(json);
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                out.add(new Hit(
                    row.optString("providerId", ""),
                    row.optString("providerName", ""),
                    row.optString("modelId", ""),
                    row.optString("modelName", ""),
                    factsFrom(row)));
            }
        } catch (Exception e) {
            diag("catalog: search parse failed ("
                + e.getClass().getSimpleName() + ")");
        }
        return out;
    }

    /**
     * The estimated cost in USD of one call at the given
     * token counts, or -1 when the catalog cannot price it.
     */
    public static double estimate(String providerKey, String modelId,
                                  long inTok, long outTok) {
        if (providerKey == null || modelId == null) return -1;
        try {
            return Core.nativeCatalogEstimate(providerKey, modelId,
                inTok, outTok);
        } catch (Throwable t) {
            diag("catalog: estimate failed ("
                + t.getClass().getSimpleName() + ")");
            return -1;
        }
    }

    /**
     * Hand a fetched catalog body to the core. When the core
     * accepts it, the lookup memo clears, since every fact
     * may have changed; a body the core rejects leaves both
     * the serving catalog and the memo alone.
     */
    public static void loadCacheJson(String json) {
        if (json == null || json.isEmpty()) return;
        int count;
        try {
            count = Core.nativeCatalogLoad(json);
        } catch (Throwable t) {
            diag("catalog: cache load failed ("
                + t.getClass().getSimpleName() + ")");
            return;
        }
        if (count >= 0) {
            synchronized (MEMO) {
                MEMO.clear();
            }
        }
    }
}

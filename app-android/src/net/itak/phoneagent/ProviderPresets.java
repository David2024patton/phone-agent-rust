package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * The external provider presets and the provider tuning config,
 * both owned by the Rust core and read here as JSON. The preset
 * list (names, base URLs, key policies, default models, rate
 * lines) and every timeout or probe value live in the core config,
 * never as literals in Java; this class only parses the core's
 * answer once, caches it, and hands out plain holders. A parse
 * failure yields an empty preset list and a diagnostic line, never
 * an exception to a caller.
 */
public final class ProviderPresets {
    private ProviderPresets() {}

    /** Key policy values carried on Preset.keyPolicy. */
    public static final int KEY_REQUIRED = 0;
    public static final int KEY_OPTIONAL = 1;
    public static final int KEY_NONE = 2;

    /** Wire spellings of the key policies in the presets JSON. */
    public static final String POLICY_REQUIRED = "required";
    public static final String POLICY_OPTIONAL = "optional";
    public static final String POLICY_NONE = "none";

    /** Config keys read through configInt. */
    public static final String CONFIG_CONNECT_TIMEOUT_MS = "connectTimeoutMs";
    public static final String CONFIG_READ_TIMEOUT_MS = "readTimeoutMs";
    public static final String CONFIG_PROBE_TIMEOUT_MS = "probeTimeoutMs";
    public static final String CONFIG_PROBE_MAX_TOKENS = "probeMaxTokens";
    public static final String CONFIG_STREAM_IDLE_TIMEOUT_MS =
        "streamIdleTimeoutMs";

    /** One preset row from the core, fields exactly as shipped. */
    public static final class Preset {
        public final String id;
        public final String name;
        public final String baseUrl;
        public final String altBaseUrl;
        public final int keyPolicy;
        public final String defaultModel;
        public final String rateLine;

        Preset(String id, String name, String baseUrl, String altBaseUrl,
               int keyPolicy, String defaultModel, String rateLine) {
            this.id = id;
            this.name = name;
            this.baseUrl = baseUrl;
            this.altBaseUrl = altBaseUrl;
            this.keyPolicy = keyPolicy;
            this.defaultModel = defaultModel;
            this.rateLine = rateLine;
        }
    }

    private static List<Preset> cachedPresets;
    private static JSONObject cachedConfig;

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static int policyFromWire(String wire) {
        if (POLICY_OPTIONAL.equals(wire)) return KEY_OPTIONAL;
        if (POLICY_NONE.equals(wire)) return KEY_NONE;
        return KEY_REQUIRED;
    }

    /**
     * Every preset the core ships, in core order. Parsed once and
     * cached for the life of the process. On any failure the list
     * is empty and a diagnostic line says why in plain words.
     */
    public static synchronized List<Preset> all() {
        if (cachedPresets != null) return cachedPresets;
        List<Preset> out = new ArrayList<Preset>();
        try {
            String json = Core.nativeProviderPresetsJson();
            JSONObject root = new JSONObject(json);
            JSONArray rows = root.optJSONArray("presets");
            if (rows == null) {
                diag("provider presets: core JSON has no presets array,"
                    + " using an empty preset list");
            } else {
                for (int i = 0; i < rows.length(); i++) {
                    JSONObject row = rows.optJSONObject(i);
                    if (row == null) continue;
                    out.add(new Preset(
                        row.optString("id", ""),
                        row.optString("name", ""),
                        row.optString("baseUrl", ""),
                        row.optString("altBaseUrl", ""),
                        policyFromWire(row.optString("keyPolicy", "")),
                        row.optString("defaultModel", ""),
                        row.optString("rateLine", "")));
                }
            }
        } catch (Exception e) {
            diag("provider presets: parse failed ("
                + e.getClass().getSimpleName()
                + "), using an empty preset list");
            out = new ArrayList<Preset>();
        }
        cachedPresets = Collections.unmodifiableList(out);
        return cachedPresets;
    }

    /** The preset with this id, or null when no preset carries it. */
    public static Preset byId(String id) {
        if (id == null) return null;
        for (Preset p : all()) {
            if (id.equals(p.id)) return p;
        }
        return null;
    }

    /**
     * One integer from the core provider config, by key. The config
     * JSON is parsed once and cached. A missing key, a failed read,
     * or a failed parse returns the caller's fallback and leaves a
     * diagnostic line; this method never throws.
     */
    public static synchronized int configInt(String key, int fallback) {
        if (key == null) return fallback;
        try {
            if (cachedConfig == null) {
                String json = Core.nativeProviderConfigJson();
                cachedConfig = new JSONObject(json);
            }
            return cachedConfig.optInt(key, fallback);
        } catch (Exception e) {
            diag("provider config: read failed ("
                + e.getClass().getSimpleName()
                + "), using fallback for key " + key);
            return fallback;
        }
    }
}

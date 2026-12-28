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
    /** The core's provider_proxy_default_port setting (KG9),
     *  read through configInt from the same core provider
     *  config JSON: the port a fresh custom proxy starts
     *  with. */
    public static final String CONFIG_PROVIDER_PROXY_DEFAULT_PORT =
        "providerProxyDefaultPort";
    /** The KG18 stream stall guard's watchdog check
     *  interval, read through configInt from the same core
     *  provider config JSON. The guard's windows themselves
     *  are resolved in the core from the named settings;
     *  the shell only needs how often to ask. */
    public static final String CONFIG_STREAM_STALL_CHECK_INTERVAL_MS =
        "streamStallCheckIntervalMs";
    /** The core's thinking_default_level setting (NG10),
     *  read through configString: the level word a fresh
     *  install resolves to and a pre-NG10 "on" migrates to. */
    public static final String CONFIG_THINKING_DEFAULT_LEVEL =
        "thinkingDefaultLevel";
    /** The custom reasoning editor's caps (NG10 R5), read
     *  through configInt from the same core provider
     *  config JSON: the level count cap, the level name
     *  length cap, and the mapping length cap. */
    public static final String CONFIG_THINKING_CUSTOM_LEVELS_MAX =
        "thinkingCustomLevelsMax";
    public static final String CONFIG_THINKING_CUSTOM_LEVEL_NAME_MAX =
        "thinkingCustomLevelNameMaxChars";
    public static final String CONFIG_THINKING_MAPPING_MAX_CHARS =
        "thinkingMappingMaxChars";

    /** Config keys for the built-in Harness provider (NG9 and
     *  NG11), read through configString, configBoolean, and
     *  configInt from the same core provider config JSON. */
    public static final String CONFIG_HARNESS_ENABLED = "harnessEnabled";
    public static final String CONFIG_HARNESS_PROBE_ENABLED =
        "harnessProbeEnabled";
    public static final String CONFIG_HARNESS_ZEN_BASE_URL =
        "harnessZenBaseUrl";
    public static final String CONFIG_HARNESS_KILO_BASE_URL =
        "harnessKiloBaseUrl";
    public static final String CONFIG_HARNESS_POLLINATIONS_BASE_URL =
        "harnessPollinationsBaseUrl";
    public static final String CONFIG_HARNESS_DEFAULT_MODEL =
        "harnessDefaultModel";
    public static final String CONFIG_HARNESS_CATALOG_SOURCE_TAG =
        "harnessCatalogSourceTag";
    public static final String CONFIG_HARNESS_PROBE_CONNECT_TIMEOUT_MS =
        "harnessProbeConnectTimeoutMs";
    public static final String CONFIG_HARNESS_PROBE_WRITE_TIMEOUT_MS =
        "harnessProbeWriteTimeoutMs";
    public static final String CONFIG_HARNESS_PROBE_READ_TIMEOUT_MS =
        "harnessProbeReadTimeoutMs";
    public static final String CONFIG_HARNESS_PROBE_MAX_TOKENS =
        "harnessProbeMaxTokens";
    public static final String CONFIG_HARNESS_ANONYMOUS_REFERER =
        "harnessAnonymousReferer";
    /** Fallback for the anonymous referer when the core
     *  config cannot be read: the project's own feed door,
     *  matching the core default for the same setting. */
    public static final String ANON_REFERER_FALLBACK =
        "https://pulse.itak.live/feed/";

    /** One preset row from the core, fields exactly as shipped. */
    public static final class Preset {
        public final String id;
        public final String name;
        public final String baseUrl;
        public final String altBaseUrl;
        public final int keyPolicy;
        /** The wire pin name this preset's door speaks
         *  (NG10 R3); "" reads as the chat wire. */
        public final String wire;
        public final String defaultModel;
        public final String rateLine;

        Preset(String id, String name, String baseUrl, String altBaseUrl,
               int keyPolicy, String wire, String defaultModel,
               String rateLine) {
            this.id = id;
            this.name = name;
            this.baseUrl = baseUrl;
            this.altBaseUrl = altBaseUrl;
            this.keyPolicy = keyPolicy;
            this.wire = wire;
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
                        row.optString("wire", ""),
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

    /**
     * One string from the core provider config, by key. The config
     * JSON is parsed once and cached, shared with configInt. A
     * missing key, a failed read, or a failed parse returns the
     * caller's fallback and leaves a diagnostic line; this method
     * never throws.
     */
    public static synchronized String configString(String key,
                                                   String fallback) {
        if (key == null) return fallback;
        try {
            if (cachedConfig == null) {
                String json = Core.nativeProviderConfigJson();
                cachedConfig = new JSONObject(json);
            }
            String v = cachedConfig.optString(key, fallback);
            return v == null ? fallback : v;
        } catch (Exception e) {
            diag("provider config: read failed ("
                + e.getClass().getSimpleName()
                + "), using fallback for key " + key);
            return fallback;
        }
    }

    /**
     * One boolean from the core provider config, by key, with the
     * same caching and never-throws contract as configInt.
     */
    public static synchronized boolean configBoolean(String key,
                                                     boolean fallback) {
        if (key == null) return fallback;
        try {
            if (cachedConfig == null) {
                String json = Core.nativeProviderConfigJson();
                cachedConfig = new JSONObject(json);
            }
            return cachedConfig.optBoolean(key, fallback);
        } catch (Exception e) {
            diag("provider config: read failed ("
                + e.getClass().getSimpleName()
                + "), using fallback for key " + key);
            return fallback;
        }
    }

    /** True when the built-in Harness provider is switched on. */
    public static boolean harnessEnabled() {
        return configBoolean(CONFIG_HARNESS_ENABLED, false);
    }

    /** True when wire probing for custom Harness models is on. */
    public static boolean harnessProbeEnabled() {
        return configBoolean(CONFIG_HARNESS_PROBE_ENABLED, false);
    }

    /** Base URL of the Harness Zen door for custom models. */
    public static String harnessZenBaseUrl() {
        return configString(CONFIG_HARNESS_ZEN_BASE_URL, "");
    }

    /** Base URL of the Harness Kilo door for pooled models. */
    public static String harnessKiloBaseUrl() {
        return configString(CONFIG_HARNESS_KILO_BASE_URL, "");
    }

    /** Base URL of the Harness Pollinations door for pooled models. */
    public static String harnessPollinationsBaseUrl() {
        return configString(CONFIG_HARNESS_POLLINATIONS_BASE_URL, "");
    }

    /** The Harness model used when no saved model is available. */
    public static String harnessDefaultModel() {
        return configString(CONFIG_HARNESS_DEFAULT_MODEL, "");
    }

    /** The source tag stored beside a refreshed Harness catalog. */
    public static String harnessCatalogSourceTag() {
        return configString(CONFIG_HARNESS_CATALOG_SOURCE_TAG, "");
    }

    /** How often the KG18 stream stall guard's watchdog
     *  asks the core whether the stream went silent, in ms. */
    public static int streamStallCheckIntervalMs() {
        return configInt(CONFIG_STREAM_STALL_CHECK_INTERVAL_MS, 1000);
    }

    /** Connect timeout for one Harness wire probe step, in ms. */
    public static int harnessProbeConnectTimeoutMs() {
        return configInt(CONFIG_HARNESS_PROBE_CONNECT_TIMEOUT_MS, 15000);
    }

    /** Write timeout for one Harness wire probe step, in ms. */
    public static int harnessProbeWriteTimeoutMs() {
        return configInt(CONFIG_HARNESS_PROBE_WRITE_TIMEOUT_MS, 15000);
    }

    /** Read timeout for one Harness wire probe step, in ms. */
    public static int harnessProbeReadTimeoutMs() {
        return configInt(CONFIG_HARNESS_PROBE_READ_TIMEOUT_MS, 30000);
    }

    /** Token cap for one Harness wire probe step. */
    public static int harnessProbeMaxTokens() {
        return configInt(CONFIG_HARNESS_PROBE_MAX_TOKENS, 16);
    }
}

package net.itak.phoneagent;

import org.json.JSONObject;

/**
 * The voice settings (Phase 13 part one), read from the Rust
 * core through Core.nativeVoiceConfigJson: the voice master
 * switch, the transcription road and its two door addresses
 * with the one currently active, the recording shape, the
 * speech-out switch, the text-to-speech rate and voice, the
 * word-error ceiling the WER grade enforces and the
 * switch that turns that enforcement on or off, and the
 * dictation robustness switch.
 * Every value the voice surfaces enforce or show comes from
 * here, never from a literal in the UI code.
 * A failed read reports through diagnostics and falls back to
 * voice off, so a broken config refuses instead of guessing.
 *
 * The road words are the core's own: "server" for the
 * transcription door, "on_device" for the phone itself.
 */
public final class VoiceConfig {
    public static final String ROAD_SERVER = "server";
    public static final String ROAD_ON_DEVICE = "on_device";

    public final boolean enabled;
    public final String road;
    public final boolean usePublic;
    public final String serverUrl;
    public final String publicUrl;
    public final String activeUrl;
    public final int sampleRateHz;
    public final int maxRecordSeconds;
    public final boolean speechOutEnabled;
    public final double ttsRate;
    public final String ttsVoice;
    public final int werCeilingPercent;
    public final boolean werEnforcementEnabled;
    public final boolean dictationRobustnessEnabled;

    private VoiceConfig(boolean enabled, String road, boolean usePublic,
                        String serverUrl, String publicUrl, String activeUrl,
                        int sampleRateHz, int maxRecordSeconds,
                        boolean speechOutEnabled, double ttsRate,
                        String ttsVoice, int werCeilingPercent,
                        boolean werEnforcementEnabled,
                        boolean dictationRobustnessEnabled) {
        this.enabled = enabled;
        this.road = road;
        this.usePublic = usePublic;
        this.serverUrl = serverUrl;
        this.publicUrl = publicUrl;
        this.activeUrl = activeUrl;
        this.sampleRateHz = sampleRateHz;
        this.maxRecordSeconds = maxRecordSeconds;
        this.speechOutEnabled = speechOutEnabled;
        this.ttsRate = ttsRate;
        this.ttsVoice = ttsVoice;
        this.werCeilingPercent = werCeilingPercent;
        this.werEnforcementEnabled = werEnforcementEnabled;
        this.dictationRobustnessEnabled = dictationRobustnessEnabled;
    }

    private static VoiceConfig cached;

    /** Clears the cached config so the next get() re-reads
     *  the core. Called after a settings write flips a value
     *  the config carries, such as the voice master switch. */
    public static synchronized void refresh() {
        cached = null;
    }

    /** The current config, parsed once per process. */
    public static synchronized VoiceConfig get() {
        if (cached != null) return cached;
        VoiceConfig cfg = new VoiceConfig(false, ROAD_SERVER, false,
            "", "", "", 0, 0, false, 1.0, "", 0, false, true);
        try {
            String json = Core.nativeVoiceConfigJson();
            if (json != null && !json.trim().isEmpty()) {
                JSONObject o = new JSONObject(json.trim());
                cfg = new VoiceConfig(
                    o.optBoolean("enabled", false),
                    o.optString("road", ROAD_SERVER),
                    o.optBoolean("usePublic", false),
                    o.optString("serverUrl", ""),
                    o.optString("publicUrl", ""),
                    o.optString("activeUrl", ""),
                    o.optInt("sampleRateHz", 0),
                    o.optInt("maxRecordSeconds", 0),
                    o.optBoolean("speechOutEnabled", false),
                    o.optDouble("ttsRate", 1.0),
                    o.optString("ttsVoice", ""),
                    o.optInt("werCeilingPercent", 0),
                    o.optBoolean("werEnforcementEnabled", false),
                    o.optBoolean("dictationRobustnessEnabled", true));
            } else {
                Core.nativeDiag("voice config: core returned no config,"
                    + " voice stays off");
            }
        } catch (Exception e) {
            Core.nativeDiag("voice config parse failed: " + e);
        }
        cached = cfg;
        return cached;
    }

    /** True when dictation runs through the transcription door. */
    public boolean isServerRoad() {
        return ROAD_SERVER.equals(road);
    }

    /** True when dictation is meant to run on this phone. */
    public boolean isOnDeviceRoad() {
        return ROAD_ON_DEVICE.equals(road);
    }
}

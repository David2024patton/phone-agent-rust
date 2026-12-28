package net.itak.phoneagent;

import org.json.JSONObject;

/**
 * The multimodal settings, read from the Rust core through
 * Core.nativeMultimodalConfigJson: whether photo and audio
 * attachments are switched on, the largest photo in bytes, the
 * longest audio clip in seconds, and the largest photo edge in
 * pixels before a copy is downscaled. Every limit the attach
 * flow enforces comes from here, never from a literal in the
 * UI code. A failed read reports through diagnostics and falls
 * back to attachments off, so a broken config refuses instead
 * of guessing limits.
 */
public final class MediaConfig {
    public final boolean enabled;
    public final long maxImageBytes;
    public final int maxAudioSeconds;
    public final int maxImageEdgePx;

    private MediaConfig(boolean enabled, long maxImageBytes,
                        int maxAudioSeconds, int maxImageEdgePx) {
        this.enabled = enabled;
        this.maxImageBytes = maxImageBytes;
        this.maxAudioSeconds = maxAudioSeconds;
        this.maxImageEdgePx = maxImageEdgePx;
    }

    private static MediaConfig cached;

    /** Clears the cached config so the next get() re-reads
     *  the core. Called after a settings write flips a value
     *  the config carries, such as the multimodal switch. */
    public static synchronized void refresh() {
        cached = null;
    }

    /** The current config, parsed once per process. */
    public static synchronized MediaConfig get() {
        if (cached != null) return cached;
        MediaConfig cfg = new MediaConfig(false, 0, 0, 0);
        try {
            String json = Core.nativeMultimodalConfigJson();
            if (json != null && !json.trim().isEmpty()) {
                JSONObject o = new JSONObject(json.trim());
                cfg = new MediaConfig(
                    o.optBoolean("enabled", false),
                    o.optLong("maxImageBytes", 0),
                    o.optInt("maxAudioSeconds", 0),
                    o.optInt("maxImageEdgePx", 0));
            } else {
                Core.nativeDiag("media config: core returned no config,"
                    + " attachments stay off");
            }
        } catch (Exception e) {
            Core.nativeDiag("media config parse failed: " + e);
        }
        cached = cfg;
        return cached;
    }
}

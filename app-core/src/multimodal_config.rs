//! Building the multimodal config JSON for
//! `Core.nativeMultimodalConfigJson`.
//!
//! One flat object carrying the 0.20.0 named settings the
//! shell reads: the multimodal master switch, the media
//! caps, the hero emblem motion switch, the hero emblem
//! size in dp, and the speech-out
//! switch (reserved for the voice phase; no surface consumes
//! it in this release). 0.36.128 adds the opening emblem
//! scale percent, read by OpeningActivity for the splash.
//! 0.36.129 adds the opening gate watchdog bound and its
//! app-process restart switch, read by
//! Alpha83PrivilegeAutoStart, which arms the watchdog over
//! the launch raise the splash waits on. Every value comes
//! from pa-config, so the JSON is a wire shape only, never
//! a second home for a value.

use pa_config::Settings;
use serde_json::json;

/// The multimodal config JSON object as a string, read from
/// the live settings.
pub fn multimodal_config_json(settings: &Settings) -> String {
    json!({
        "enabled": settings.multimodal_enabled,
        "maxImageBytes": settings.media_max_image_bytes,
        "maxAudioSeconds": settings.media_max_audio_seconds,
        "maxImageEdgePx": settings.media_max_image_edge_px,
        "heroMotionEnabled": settings.hero_motion_enabled,
        "heroEmblemSizeDp": settings.hero_emblem_size_dp,
        "openingEmblemScalePercent": settings.opening_emblem_scale_percent,
        "openingGateWatchdogMs": settings.opening_gate_watchdog_ms,
        "openingGateRestartEnabled": settings.opening_gate_restart_enabled,
        "speechOutEnabled": settings.speech_out_enabled,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_json_carries_the_settings_defaults() {
        let root: serde_json::Value =
            serde_json::from_str(&multimodal_config_json(&Settings::default()))
                .expect("config output is valid JSON");
        assert_eq!(root["enabled"], true);
        assert_eq!(root["maxImageBytes"], 12_000_000u64);
        assert_eq!(root["maxAudioSeconds"], 300);
        assert_eq!(root["maxImageEdgePx"], 2048);
        assert_eq!(root["heroMotionEnabled"], true);
        assert_eq!(root["heroEmblemSizeDp"], 192);
        assert_eq!(root["openingEmblemScalePercent"], 240);
        assert_eq!(root["openingGateWatchdogMs"], 600_000u64);
        assert_eq!(root["openingGateRestartEnabled"], true);
        assert_eq!(root["speechOutEnabled"], false);
    }

    #[test]
    fn config_json_reflects_overridden_settings() {
        let settings = Settings {
            multimodal_enabled: false,
            media_max_image_bytes: 6_000_000,
            media_max_audio_seconds: 120,
            media_max_image_edge_px: 1024,
            hero_motion_enabled: false,
            hero_emblem_size_dp: 128,
            opening_emblem_scale_percent: 300,
            opening_gate_watchdog_ms: 450_000,
            opening_gate_restart_enabled: false,
            speech_out_enabled: true,
            ..Settings::default()
        };
        let root: serde_json::Value = serde_json::from_str(&multimodal_config_json(&settings))
            .expect("config output is valid JSON");
        assert_eq!(root["enabled"], false);
        assert_eq!(root["maxImageBytes"], 6_000_000u64);
        assert_eq!(root["maxAudioSeconds"], 120);
        assert_eq!(root["maxImageEdgePx"], 1024);
        assert_eq!(root["heroMotionEnabled"], false);
        assert_eq!(root["heroEmblemSizeDp"], 128);
        assert_eq!(root["openingEmblemScalePercent"], 300);
        assert_eq!(root["openingGateWatchdogMs"], 450_000u64);
        assert_eq!(root["openingGateRestartEnabled"], false);
        assert_eq!(root["speechOutEnabled"], true);
    }
}

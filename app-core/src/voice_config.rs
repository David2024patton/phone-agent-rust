//! Building the voice config JSON for
//! `Core.nativeVoiceConfigJson`.
//!
//! One flat object carrying the Phase 13 part one named
//! settings the shell reads: the voice master switch, the
//! transcription road and its two door URLs (plus the one
//! currently active), the recording shape, the speech-out
//! switch, the text-to-speech rate and voice, the
//! word-error-rate ceiling the voice checks grade against,
//! and the dictation robustness switch. Every value comes
//! from pa-config, so the JSON is a wire shape only, never
//! a second home for a value.

use pa_config::Settings;
use serde_json::json;

/// The voice config JSON object as a string, read from the
/// live settings.
pub fn voice_config_json(settings: &Settings) -> String {
    json!({
        "enabled": settings.voice_enabled,
        "road": settings.transcription_road,
        "usePublic": settings.transcription_use_public,
        "serverUrl": settings.transcription_server_url,
        "publicUrl": settings.transcription_public_url,
        "activeUrl": pa_voice_in::active_url(settings),
        "sampleRateHz": settings.voice_sample_rate_hz,
        "maxRecordSeconds": settings.voice_max_record_seconds,
        "speechOutEnabled": settings.speech_out_enabled,
        "ttsRate": settings.voice_tts_rate,
        "ttsVoice": settings.voice_tts_voice,
        "werCeilingPercent": settings.voice_wer_ceiling_percent,
        "werEnforcementEnabled": settings.voice_wer_enforcement_enabled,
        "dictationRobustnessEnabled": settings.dictation_robustness_enabled,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_json_carries_the_settings_defaults() {
        let defaults = Settings::default();
        let root: serde_json::Value = serde_json::from_str(&voice_config_json(&defaults))
            .expect("config output is valid JSON");
        assert_eq!(root["enabled"], defaults.voice_enabled);
        assert_eq!(root["road"], defaults.transcription_road.as_str());
        assert_eq!(root["usePublic"], defaults.transcription_use_public);
        assert_eq!(
            root["serverUrl"],
            defaults.transcription_server_url.as_str()
        );
        assert_eq!(
            root["publicUrl"],
            defaults.transcription_public_url.as_str()
        );
        assert_eq!(root["activeUrl"], pa_voice_in::active_url(&defaults));
        assert_eq!(root["sampleRateHz"], defaults.voice_sample_rate_hz);
        assert_eq!(root["maxRecordSeconds"], defaults.voice_max_record_seconds);
        assert_eq!(root["speechOutEnabled"], defaults.speech_out_enabled);
        assert_eq!(root["ttsVoice"], defaults.voice_tts_voice.as_str());
        assert_eq!(
            root["werCeilingPercent"],
            defaults.voice_wer_ceiling_percent
        );
        assert_eq!(
            root["werEnforcementEnabled"],
            defaults.voice_wer_enforcement_enabled
        );
        assert_eq!(
            root["dictationRobustnessEnabled"],
            defaults.dictation_robustness_enabled
        );
    }

    #[test]
    fn config_json_reflects_overridden_settings() {
        let settings = Settings {
            voice_enabled: true,
            transcription_road: "device".to_string(),
            transcription_use_public: true,
            speech_out_enabled: true,
            voice_tts_rate: 1.25,
            voice_tts_voice: "a different voice".to_string(),
            dictation_robustness_enabled: false,
            ..Settings::default()
        };
        let root: serde_json::Value = serde_json::from_str(&voice_config_json(&settings))
            .expect("config output is valid JSON");
        assert_eq!(root["enabled"], true);
        assert_eq!(root["road"], "device");
        assert_eq!(root["usePublic"], true);
        assert_eq!(root["speechOutEnabled"], true);
        assert_eq!(root["ttsRate"], 1.25);
        assert_eq!(root["ttsVoice"], "a different voice");
        assert_eq!(root["dictationRobustnessEnabled"], false);
    }
}

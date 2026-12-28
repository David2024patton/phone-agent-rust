//! Voice routing for Live Mode (parity U17).
//!
//! The ledger's U17 question was the original Live
//! Mode's exact TTS engine and voice routing per
//! turn. The settled answer, recorded in the ledger
//! itself: routing does not change per turn. The
//! same saved engine and the saved or default voice
//! speak every Live reply. This file makes that a
//! contract with tests, not an accident of the
//! wiring: the route is a pure function of the saved
//! voice settings, and the turn number is accepted
//! only so the tests can prove it changes nothing.
//!
//! The speech-to-text side follows the original's
//! LiveListener switch: the cloud whisper road when
//! the saved voice engine is not the inbuilt one,
//! the system recognizer otherwise.

/// The saved voice settings the route reads. The
/// shell fills these from 01-config and the voice
/// doors; empty voice name means the engine's
/// default voice.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct VoiceSettings {
    /// The saved speech engine name for replies, for
    /// example "system" for the on-device engine.
    pub tts_engine: String,
    /// The saved voice name; empty means default.
    pub voice_name: String,
    /// The saved dictation engine spelling: the
    /// inbuilt engine's name, or anything else for
    /// the cloud whisper road.
    pub voice_engine: String,
    /// The saved whisper model for the cloud road.
    pub whisper_model: String,
}

/// The inbuilt dictation engine's spelling in the
/// saved settings, the original's VOICE_ENGINE
/// inbuilt value as ours stores it.
pub const INBUILT_ENGINE: &str = "inbuilt";

/// The route one Live reply takes to the speaker.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct VoiceRoute {
    /// The TTS engine that speaks this reply.
    pub tts_engine: String,
    /// The voice that speaks this reply; empty means
    /// the engine's default voice.
    pub voice_name: String,
    /// True when the saved voice names a voice, false
    /// when the engine default speaks.
    pub voice_is_saved: bool,
}

/// The route for any turn. Identical for every turn
/// by design (U17): the turn number is a parameter
/// only so callers and tests state the claim
/// plainly.
pub fn route_for_turn(settings: &VoiceSettings, _turn: u32) -> VoiceRoute {
    VoiceRoute {
        tts_engine: settings.tts_engine.clone(),
        voice_name: settings.voice_name.clone(),
        voice_is_saved: !settings.voice_name.trim().is_empty(),
    }
}

/// Whether the listener transcribes through the
/// cloud whisper road: yes unless the saved voice
/// engine is the inbuilt one, the original's rule.
pub fn use_cloud_whisper(settings: &VoiceSettings) -> bool {
    settings.voice_engine.trim() != INBUILT_ENGINE
}

/// The whisper model the cloud road transcribes
/// with: the saved one.
pub fn whisper_model(settings: &VoiceSettings) -> &str {
    &settings.whisper_model
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> VoiceSettings {
        VoiceSettings {
            tts_engine: "system".to_owned(),
            voice_name: "en-us-x-sfg-local".to_owned(),
            voice_engine: "groq".to_owned(),
            whisper_model: "whisper-large-v3-turbo".to_owned(),
        }
    }

    #[test]
    fn the_route_never_changes_per_turn() {
        let s = settings();
        let first = route_for_turn(&s, 0);
        for turn in 1..8 {
            assert_eq!(route_for_turn(&s, turn), first);
        }
        assert!(first.voice_is_saved);
    }

    #[test]
    fn an_unset_voice_means_the_engine_default() {
        let mut s = settings();
        s.voice_name = String::new();
        let route = route_for_turn(&s, 3);
        assert!(!route.voice_is_saved);
        assert_eq!(route.tts_engine, "system");
    }

    #[test]
    fn whisper_road_follows_the_saved_engine() {
        let mut s = settings();
        assert!(use_cloud_whisper(&s));
        s.voice_engine = "inbuilt".to_owned();
        assert!(!use_cloud_whisper(&s));
        assert_eq!(whisper_model(&s), "whisper-large-v3-turbo");
    }
}

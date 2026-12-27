//! Plain values the shell passes in for Live Mode.
//!
//! This crate never reads 01-config itself. The shell
//! reads the named settings there (`live_mode_enabled`,
//! `live_mode_access`, `live_mode_speak_replies`,
//! `live_mode_silence_ms`, `live_mode_provider_id`,
//! `live_mode_model`, and the caps) and hands this
//! struct in, so the defaults here mirror the 01-config
//! defaults, which in turn mirror the original's
//! LiveModeSettings and LiveMode constants: enabled
//! starts OFF (experimental, and a settings import
//! never turns it on), access starts at READ, replies
//! are spoken, and the quiet time after speech is
//! 1,200 ms inside a 600 to 3,000 ms range.

/// How far the Live Mode assistant may reach beyond
/// talking. The original's LiveModeAccess, same three
/// levels, same order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveAccess {
    /// Conversation only. No tools, so replies come
    /// back fastest.
    Talk,
    /// Reads files and searches, never changes
    /// anything.
    Read,
    /// Reads, and may hand a task to the main agent,
    /// which runs it with the chat's usual permissions.
    StartTasks,
}

impl LiveAccess {
    /// The settings spelling of this level.
    pub fn as_str(&self) -> &'static str {
        match self {
            LiveAccess::Talk => "talk",
            LiveAccess::Read => "read",
            LiveAccess::StartTasks => "start_tasks",
        }
    }

    /// Parse the settings spelling; anything unknown
    /// reads as the default level, READ.
    pub fn parse(text: &str) -> LiveAccess {
        match text.trim().to_ascii_lowercase().as_str() {
            "talk" => LiveAccess::Talk,
            "start_tasks" => LiveAccess::StartTasks,
            _ => LiveAccess::Read,
        }
    }

    /// The next level in the settings cycle, for the
    /// surface's cycle button.
    pub fn next(&self) -> LiveAccess {
        match self {
            LiveAccess::Talk => LiveAccess::Read,
            LiveAccess::Read => LiveAccess::StartTasks,
            LiveAccess::StartTasks => LiveAccess::Talk,
        }
    }
}

/// The settings the Live Mode paths run under.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LiveConfig {
    /// Master switch: the original's Live Mode enable.
    /// Off means no Live session may start.
    pub enabled: bool,
    /// How far the live assistant may reach.
    pub access: LiveAccess,
    /// Speak each reply aloud before listening again.
    pub speak_replies: bool,
    /// Quiet time after speech before an utterance is
    /// treated as finished, in milliseconds. Clamped
    /// to the original's 600 to 3,000 range.
    pub silence_ms: i64,
    /// Saved provider id for the live model; empty
    /// means the chat's own model, the original's null.
    pub provider_id: String,
    /// Saved live model name; empty means the
    /// provider's own model.
    pub model: String,
    /// Cap on the saved transcript, in characters.
    pub max_transcript_chars: usize,
    /// Cap on one live reply, in output tokens.
    pub max_output_tokens: u32,
    /// How long the session waits for speech playback
    /// to start before listening anyway, in
    /// milliseconds.
    pub speech_start_timeout_ms: i64,
}

/// The original's default quiet time after speech.
pub const DEFAULT_SILENCE_MS: i64 = 1_200;
/// The original's shortest quiet time.
pub const MIN_SILENCE_MS: i64 = 600;
/// The original's longest quiet time.
pub const MAX_SILENCE_MS: i64 = 3_000;

impl LiveConfig {
    /// Clamp the silence into the original's range.
    pub fn clamped(mut self) -> Self {
        self.silence_ms = self.silence_ms.clamp(MIN_SILENCE_MS, MAX_SILENCE_MS);
        self
    }
}

impl Default for LiveConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            access: LiveAccess::Read,
            speak_replies: true,
            silence_ms: DEFAULT_SILENCE_MS,
            provider_id: String::new(),
            model: String::new(),
            max_transcript_chars: 60_000,
            max_output_tokens: 2_048,
            speech_start_timeout_ms: 20_000,
        }
        .clamped()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_original_and_the_settings() {
        let config = LiveConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.access, LiveAccess::Read);
        assert!(config.speak_replies);
        assert_eq!(config.silence_ms, 1_200);
        assert_eq!(config.max_transcript_chars, 60_000);
        assert_eq!(config.max_output_tokens, 2_048);
        assert_eq!(config.speech_start_timeout_ms, 20_000);
    }

    #[test]
    fn silence_clamps_to_the_original_range() {
        let mut config = LiveConfig::default();
        config.silence_ms = 50;
        assert_eq!(config.clone().clamped().silence_ms, 600);
        config.silence_ms = 99_000;
        assert_eq!(config.clamped().silence_ms, 3_000);
    }

    #[test]
    fn access_parses_and_cycles() {
        assert_eq!(LiveAccess::parse("talk"), LiveAccess::Talk);
        assert_eq!(LiveAccess::parse("START_TASKS"), LiveAccess::StartTasks);
        assert_eq!(LiveAccess::parse("bogus"), LiveAccess::Read);
        assert_eq!(LiveAccess::Read.next(), LiveAccess::StartTasks);
        assert_eq!(LiveAccess::StartTasks.next(), LiveAccess::Talk);
    }
}

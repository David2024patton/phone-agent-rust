//! Plain values the shell passes in for the Telegram
//! bridge.
//!
//! This crate never reads files itself for settings. The
//! shell reads the named settings in 01-config and hands
//! this struct in, so the defaults here mirror the
//! 01-config defaults for the same values, and every cap
//! the bridge honors is a named setting there, never a
//! literal buried in this crate.

/// The help text the /help command returns, the original's
/// user facing command set in plain words.
pub const HELP_TEXT: &str = "Telegram controls:\n/help Show controls\n/status Show project, model and task status\n/projects Choose a project\n/chats Choose a chat\n/new Start a new chat\n/model Choose a model\n/mode ACT or PLAN\n/stop Stop the task and its queue\n/retry Retry or resume a saved request\n/resume Resume a saved request\n/pause Pause Telegram\n/ask <text> Ask the agent\nAny plain message also asks the agent.";

/// The acknowledgement a queued prompt earns.
pub const QUEUED_TEXT: &str = "Queued for the agent.";

/// The reply an unknown slash command earns.
pub const UNKNOWN_COMMAND_TEXT: &str = "Unknown command. Use /help to see your Telegram controls.";

/// The reply a too long message earns.
pub const TOO_LONG_TEXT: &str = "Message is too long.";

/// The reply a full queue earns.
pub const QUEUE_FULL_TEXT: &str = "Queue is full. Use /stop or retry later.";

/// The wording a replayed or expired button earns.
pub const BUTTON_EXPIRED_TEXT: &str = "This button expired or was already used.";

/// The wording recorded when a delivery is interrupted.
pub const DELIVERY_INTERRUPTED_TEXT: &str =
    "Delivery was interrupted. Check Telegram before resending.";

/// The settings the Telegram bridge runs under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct TelegramConfig {
    /// Master switch for the whole bridge.
    pub master_enabled: bool,
    /// Whether the runtime is enabled (paired and on).
    pub enabled: bool,
    /// The run mode word: ACT or PLAN.
    pub mode: String,
    /// The Bot API base URL (a named endpoint setting, so a
    /// stub door can stand in for Telegram in tests).
    pub base_url: String,
    /// The paired owner chat id, 0 when unpaired. The
    /// allowlist is exactly this one private chat.
    pub owner_chat_id: i64,
    /// Most characters one inbound text may carry.
    pub text_max_chars: u32,
    /// Most prompts that may wait in the queue.
    pub queue_max: u32,
    /// Characters per outbound reply chunk.
    pub chunk_chars: u32,
    /// Choices one menu page shows.
    pub menu_page_size: u32,
    /// Milliseconds a button action stays live.
    pub action_expiry_ms: i64,
    /// Milliseconds a pairing code stays live.
    pub pairing_validity_ms: i64,
    /// Terminal request rows kept.
    pub terminal_kept: u32,
    /// Sent delivery rows kept.
    pub sent_kept: u32,
    /// Long poll timeout seconds for getUpdates.
    pub poll_timeout_seconds: u32,
    /// First reconnect backoff seconds.
    pub backoff_base_seconds: u32,
    /// Largest reconnect backoff seconds.
    pub backoff_cap_seconds: u32,
    /// Pause between deliveries, milliseconds (rate limit).
    pub delivery_pause_ms: u32,
    /// The help text.
    pub help_text: String,
}

impl Default for TelegramConfig {
    fn default() -> Self {
        Self {
            master_enabled: true,
            enabled: false,
            mode: "ACT".to_string(),
            base_url: "https://api.telegram.org".to_string(),
            owner_chat_id: 0,
            text_max_chars: 12_000,
            queue_max: 100,
            chunk_chars: 3_000,
            menu_page_size: 12,
            action_expiry_ms: 600_000,
            pairing_validity_ms: 600_000,
            terminal_kept: 200,
            sent_kept: 200,
            poll_timeout_seconds: 20,
            backoff_base_seconds: 1,
            backoff_cap_seconds: 30,
            delivery_pause_ms: 1_100,
            help_text: HELP_TEXT.to_string(),
        }
    }
}

/// Reconnect backoff for one attempt count, the original's
/// 1s shifted by attempt, capped.
pub fn backoff_seconds(config: &TelegramConfig, attempt: u32) -> u32 {
    let shifted = config
        .backoff_base_seconds
        .saturating_mul(1u32 << attempt.min(20));
    shifted.min(config.backoff_cap_seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original_caps() {
        let config = TelegramConfig::default();
        assert!(config.master_enabled);
        assert!(!config.enabled);
        assert_eq!(config.text_max_chars, 12_000);
        assert_eq!(config.queue_max, 100);
        assert_eq!(config.chunk_chars, 3_000);
        assert_eq!(config.menu_page_size, 12);
        assert_eq!(config.action_expiry_ms, 600_000);
        assert_eq!(config.terminal_kept, 200);
        assert_eq!(config.delivery_pause_ms, 1_100);
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let config = TelegramConfig::default();
        assert_eq!(backoff_seconds(&config, 0), 1);
        assert_eq!(backoff_seconds(&config, 1), 2);
        assert_eq!(backoff_seconds(&config, 4), 16);
        assert_eq!(backoff_seconds(&config, 9), 30);
    }
}

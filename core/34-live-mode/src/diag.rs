//! Diagnostics and telemetry names for Live Mode,
//! from birth.
//!
//! Every outcome carries plain diag lines for the
//! shell to write to the diag log, and the shell emits
//! the Beacon pulse events named here (our own
//! collector at pulse.itak.live/pulse) at the moments
//! those things happen. Event names and counts only:
//! what the user said, what the assistant answered,
//! and any audio never ride a diag line or a pulse
//! from this module, by design.

/// Pulse event when a Live session starts.
pub const EVENT_STARTED: &str = "live_mode.started";
/// Pulse event when one spoken exchange completes.
pub const EVENT_TURN: &str = "live_mode.turn";
/// Pulse event when a reply is spoken aloud.
pub const EVENT_SPOKEN: &str = "live_mode.spoken";
/// Pulse event when a task is handed to the main
/// agent from Live Mode.
pub const EVENT_TASK_HANDED: &str = "live_mode.task_handed";
/// Pulse event when a start or a call is refused.
pub const EVENT_REFUSED: &str = "live_mode.refused";
/// Pulse event when a Live session ends.
pub const EVENT_ENDED: &str = "live_mode.ended";
/// Pulse event when the floating panel is shown.
pub const EVENT_PANEL_SHOWN: &str = "live_panel.shown";
/// Pulse event when the floating panel sends a line.
pub const EVENT_PANEL_SENT: &str = "live_panel.sent";

/// The diag line for a finished exchange. Counts
/// only: character counts, never the words.
pub fn turn_note(user_chars: usize, reply_chars: usize) -> String {
    format!("live mode: exchange done, user {user_chars} chars, reply {reply_chars} chars")
}

/// The diag line for a refusal, with the plain reason
/// class and no values.
pub fn refused_note(reason: &str) -> String {
    format!("live mode: refused, {reason}")
}

/// The diag line for a session ending, with the
/// exchange count.
pub fn ended_note(exchanges: usize) -> String {
    format!("live mode: session ended, {exchanges} exchanges")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_carry_counts_and_names_only() {
        assert_eq!(
            turn_note(12, 40),
            "live mode: exchange done, user 12 chars, reply 40 chars"
        );
        assert_eq!(
            refused_note("live mode is off"),
            "live mode: refused, live mode is off"
        );
        assert_eq!(ended_note(3), "live mode: session ended, 3 exchanges");
        assert_eq!(EVENT_STARTED, "live_mode.started");
        assert_eq!(EVENT_PANEL_SHOWN, "live_panel.shown");
    }
}

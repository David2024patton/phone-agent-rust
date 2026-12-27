//! Diagnostics and telemetry names for this bridge, from
//! birth.
//!
//! Every outcome carries plain diag lines for the shell to
//! write to the diag log, and the shell emits the Beacon
//! pulse events named here (our own collector at
//! pulse.itak.live/pulse) when the bridge runs. Event
//! names and counts only: a bot token, a chat id, a
//! message text, and a reply never ride a diag line or a
//! pulse from this module, by design.

/// Pulse event when a poll step runs.
pub const EVENT_POLL: &str = "telegram.poll";
/// Pulse event when an update is ingested.
pub const EVENT_INGEST: &str = "telegram.ingest";
/// Pulse event when a sender is refused by the allowlist.
pub const EVENT_REFUSED: &str = "telegram.refused";
/// Pulse event when a prompt is queued for the agent.
pub const EVENT_QUEUED: &str = "telegram.queued";
/// Pulse event when a command is answered.
pub const EVENT_COMMAND: &str = "telegram.command";
/// Pulse event when a delivery is sent.
pub const EVENT_DELIVERED: &str = "telegram.delivered";
/// Pulse event when pairing completes.
pub const EVENT_PAIRED: &str = "telegram.paired";

/// The diag line for a poll step. Counts only.
pub fn poll_note(received: usize, refused: usize) -> String {
    format!("telegram: poll ran, {received} updates ingested, {refused} refused by the allowlist")
}

/// The diag line for a queued prompt. The request id only.
pub fn queued_note(request_id: i64) -> String {
    format!("telegram: request {request_id} queued for the agent")
}

/// The diag line for an answered command.
pub fn command_note(word: &str) -> String {
    format!("telegram: command {word} answered")
}

/// The diag line for a sent delivery.
pub fn delivered_note() -> String {
    "telegram: one delivery sent".to_string()
}

/// The diag line for a refusal, with the plain reason class
/// and no values.
pub fn refused_note(reason: &str) -> String {
    format!("telegram: refused, {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_carry_counts_and_names_only() {
        assert_eq!(
            poll_note(2, 1),
            "telegram: poll ran, 2 updates ingested, 1 refused by the allowlist"
        );
        assert_eq!(queued_note(7), "telegram: request 7 queued for the agent");
        assert_eq!(command_note("help"), "telegram: command help answered");
        assert_eq!(EVENT_REFUSED, "telegram.refused");
    }
}

//! Diagnostics and telemetry names for backup and
//! restore, from birth.
//!
//! Every outcome carries plain diag lines for the shell to
//! write to the diag log, and the shell emits the Beacon
//! pulse events named here (our own collector at
//! pulse.itak.live/pulse) when a backup or restore runs.
//! Event names and counts only: no setting value, no chat
//! title, no message text, and no file name ever rides a
//! diag line or a pulse from this module, by design.

/// Pulse event when a backup package is written.
pub const EVENT_EXPORT: &str = "backup.export";
/// Pulse event when a restore is applied.
pub const EVENT_RESTORE: &str = "backup.restore";
/// Pulse event when a package or a restore is refused.
pub const EVENT_REFUSED: &str = "backup.refused";

/// The diag line for a finished export. Counts only.
pub fn export_note(chats: usize, messages: usize, stripped: usize) -> String {
    format!(
        "backup: export wrote {chats} chats and {messages} messages, {stripped} credential fields left out"
    )
}

/// The diag line for a finished restore. Counts only.
pub fn restore_note(restored: usize, skipped: usize, stripped: usize) -> String {
    format!(
        "backup: restore brought in {restored} chats, skipped {skipped}, left out {stripped} credential fields"
    )
}

/// The diag line for a refusal, with the plain reason the
/// user also sees. Reasons never carry values.
pub fn refused_note(reason: &str) -> String {
    format!("backup: refused, {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_carry_counts_and_names_only() {
        assert_eq!(
            export_note(2, 5, 1),
            "backup: export wrote 2 chats and 5 messages, 1 credential fields left out"
        );
        assert_eq!(
            restore_note(1, 2, 0),
            "backup: restore brought in 1 chats, skipped 2, left out 0 credential fields"
        );
        assert_eq!(
            refused_note("not a backup file"),
            "backup: refused, not a backup file"
        );
        assert_eq!(EVENT_EXPORT, "backup.export");
        assert_eq!(EVENT_RESTORE, "backup.restore");
        assert_eq!(EVENT_REFUSED, "backup.refused");
    }
}

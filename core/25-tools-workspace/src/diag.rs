//! Diagnostics and telemetry names for the history and
//! patch tools (KG24). Event names and counts only:
//! never a path, a file content, or a hash value.

/// Beacon pulse event names for this seam.
pub const EVENT_CHECKPOINT_RECORDED: &str = "workspace.history.checkpoint_recorded";
/// Beacon pulse event name for a restore.
pub const EVENT_RESTORE_DONE: &str = "workspace.history.restore_done";
/// Beacon pulse event name for a multi edit.
pub const EVENT_MULTI_EDIT_DONE: &str = "workspace.patch.multi_edit_done";
/// Beacon pulse event name for a patch apply.
pub const EVENT_APPLY_PATCH_DONE: &str = "workspace.patch.apply_patch_done";

/// One plain diag line: event name plus proof word only.
pub fn diag_line(event: &str, proof: &str) -> String {
    format!("{event} proof={proof}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diag_lines_carry_no_payload() {
        let line = diag_line(EVENT_CHECKPOINT_RECORDED, "executed");
        assert_eq!(line, "workspace.history.checkpoint_recorded proof=executed");
        assert!(!line.contains('/'));
    }
}

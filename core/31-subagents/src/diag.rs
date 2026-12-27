//! Diagnostics and telemetry names for this family, from
//! birth.
//!
//! Every outcome carries plain diag lines for the shell to
//! write to the diag log, and the shell emits the Beacon
//! pulse events named here (our own collector at
//! pulse.itak.live/pulse) when it runs these tools. Event
//! names and diag notes only: a prompt, a reply, a model
//! catalog, and chat content never ride a diag line or a
//! pulse from this family, by design. The counts and ids
//! in a note are bookkeeping, not content: a child run id
//! names a record, never what the child read or wrote.

/// Pulse event when a foreground delegate finishes.
pub const EVENT_TASK: &str = "subagents.task";
/// Pulse event when a background delegate is spawned.
pub const EVENT_TASK_BACKGROUND: &str = "subagents.task_background";
/// Pulse event when a status call runs.
pub const EVENT_STATUS: &str = "subagents.status";
/// Pulse event when a wait call runs.
pub const EVENT_WAIT: &str = "subagents.wait";
/// Pulse event when a stop call runs.
pub const EVENT_STOP: &str = "subagents.stop";
/// Pulse event when a call is refused whole.
pub const EVENT_REFUSED: &str = "subagents.refused";

/// The diag line for a finished foreground delegate. The
/// child run id and the ending word only.
pub fn task_note(child_id: &str, status_word: &str) -> String {
    format!("subagents: delegate {child_id} finished {status_word}")
}

/// The diag line for a spawned background delegate.
pub fn background_note(child_id: &str) -> String {
    format!("subagents: background delegate {child_id} spawned")
}

/// The diag line for a status call. A count only.
pub fn status_note(shown: usize) -> String {
    format!("subagents: status ran, {shown} delegates listed")
}

/// The diag line for a wait call. The ending word only.
pub fn wait_note(status_word: &str) -> String {
    format!("subagents: wait ran, delegate is {status_word}")
}

/// The diag line for a stop call.
pub fn stop_note(child_id: &str) -> String {
    format!("subagents: stop requested for delegate {child_id}")
}

/// The diag line for a call refused whole, with the plain
/// reason class and no values.
pub fn refused_note(reason: &str) -> String {
    format!("subagents: call refused, {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_carry_ids_counts_and_names_only() {
        assert_eq!(
            task_note("sub-7", "completed"),
            "subagents: delegate sub-7 finished completed"
        );
        assert_eq!(
            background_note("sub-8"),
            "subagents: background delegate sub-8 spawned"
        );
        assert_eq!(status_note(3), "subagents: status ran, 3 delegates listed");
        assert_eq!(
            wait_note("running"),
            "subagents: wait ran, delegate is running"
        );
        assert!(refused_note("the master switch is off").contains("refused"));
        assert_eq!(EVENT_TASK, "subagents.task");
        assert_eq!(EVENT_REFUSED, "subagents.refused");
    }
}

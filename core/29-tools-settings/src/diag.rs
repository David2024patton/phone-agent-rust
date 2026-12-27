//! Diagnostics and telemetry names for this family, from
//! birth.
//!
//! Every outcome carries plain diag lines for the shell to
//! write to the diag log, and the shell emits the Beacon
//! pulse events named here (our own collector at
//! pulse.itak.live/pulse) when it runs these tools. Event
//! names and diag notes only: a setting value, a query, and
//! chat content never ride a diag line or a pulse from this
//! family, by design. The counts in a note are numbers, not
//! values.

/// Pulse event when a find call runs.
pub const EVENT_FIND: &str = "settings_tools.find";
/// Pulse event when a change call applies at least one change.
pub const EVENT_CHANGE: &str = "settings_tools.change";
/// Pulse event when a call is refused whole.
pub const EVENT_REFUSED: &str = "settings_tools.refused";

/// The diag line for a finished find call. Counts only.
pub fn find_note(hits: usize) -> String {
    format!("settings tools: find ran, {hits} catalog rows matched")
}

/// The diag line for a finished change call. Counts only:
/// how many changes applied and how many were refused, with
/// no key names and no values.
pub fn change_note(applied: usize, refused: usize) -> String {
    format!("settings tools: change ran, {applied} applied, {refused} refused")
}

/// The diag line for a call refused whole, with the plain
/// reason class and no values.
pub fn refused_note(reason: &str) -> String {
    format!("settings tools: call refused, {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_carry_counts_and_names_only() {
        assert_eq!(
            find_note(3),
            "settings tools: find ran, 3 catalog rows matched"
        );
        assert_eq!(
            change_note(2, 1),
            "settings tools: change ran, 2 applied, 1 refused"
        );
        assert!(refused_note("the master switch is off").contains("refused"));
        assert_eq!(EVENT_FIND, "settings_tools.find");
        assert_eq!(EVENT_CHANGE, "settings_tools.change");
        assert_eq!(EVENT_REFUSED, "settings_tools.refused");
    }
}

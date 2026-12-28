//! Diagnostics and telemetry names for the git family.
//!
//! Every event name here is a plain dotted word pair the
//! shell writes to the diag log and, for the pulse set,
//! emits to the Beacon collector (pulse.itak.live/pulse).
//! Event names only: no command, path, message, or any
//! other argument value ever rides one.

/// Pulse event: a git tool call finished.
pub const PULSE_TOOL_FINISHED: &str = "git_tools.tool_finished";
/// Pulse event: a git tool call was refused before running.
pub const PULSE_TOOL_REFUSED: &str = "git_tools.tool_refused";
/// Pulse event: git itself was not available on the road.
pub const PULSE_GIT_UNAVAILABLE: &str = "git_tools.git_unavailable";

/// The diag line for one finished call: the family, the
/// tool name, and the proof word. Nothing else.
pub fn finished_line(tool: &str, proof: &str) -> String {
    format!("git_tools: {tool} finished with proof {proof}")
}

/// The diag line for the git unavailable answer.
pub fn unavailable_line() -> String {
    "git_tools: git was not available on the shell road".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_carry_names_and_proof_only() {
        assert_eq!(
            finished_line("git_status", "executed"),
            "git_tools: git_status finished with proof executed"
        );
        assert!(PULSE_TOOL_FINISHED.starts_with("git_tools."));
        assert!(PULSE_GIT_UNAVAILABLE.starts_with("git_tools."));
    }
}

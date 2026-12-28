//! Diagnostics and telemetry names for the shell family.
//!
//! Every event name here is a plain dotted word pair the
//! shell writes to the diag log and, for the pulse set,
//! emits to the Beacon collector (pulse.itak.live/pulse).
//! Event names only: no command, package name, or any
//! other argument value ever rides one.

/// Pulse event: a shell tool call finished.
pub const PULSE_TOOL_FINISHED: &str = "shell_tools.tool_finished";
/// Pulse event: a shell tool call was refused before running.
pub const PULSE_TOOL_REFUSED: &str = "shell_tools.tool_refused";
/// Pulse event: a background job was started.
pub const PULSE_BG_STARTED: &str = "shell_tools.bg_started";
/// Pulse event: the package backend was not configured.
pub const PULSE_PKG_BACKEND_MISSING: &str = "shell_tools.pkg_backend_missing";

/// The diag line for one finished call: the family, the
/// tool name, and the proof word. Nothing else.
pub fn finished_line(tool: &str, proof: &str) -> String {
    format!("shell_tools: {tool} finished with proof {proof}")
}

/// The diag line for a started background job: the
/// family event and the job id only, never its command.
pub fn bg_started_line(id: u64) -> String {
    format!("shell_tools: background job {id} started")
}

/// The diag line for the package backend missing answer.
pub fn pkg_backend_missing_line() -> String {
    "shell_tools: the package backend is not configured".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_carry_names_and_proof_only() {
        assert_eq!(
            finished_line("bg_list", "executed"),
            "shell_tools: bg_list finished with proof executed"
        );
        assert_eq!(bg_started_line(3), "shell_tools: background job 3 started");
        assert!(PULSE_BG_STARTED.starts_with("shell_tools."));
    }
}

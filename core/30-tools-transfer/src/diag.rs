//! Diagnostics and telemetry names for the transfer
//! family. Event names and counts only: no path, host,
//! credential, or file content ever rides one.

pub const PULSE_TOOL_FINISHED: &str = "transfer_tools.tool_finished";
pub const PULSE_TOOL_REFUSED: &str = "transfer_tools.tool_refused";
pub const PULSE_SYNC_COPIED: &str = "transfer_tools.sync_copied";
pub const PULSE_SHARE_STARTED: &str = "transfer_tools.share_started";
pub const PULSE_SHARE_STOPPED: &str = "transfer_tools.share_stopped";
pub const PULSE_SFTP_UNAVAILABLE: &str = "transfer_tools.sftp_unavailable";

pub fn finished_line(tool: &str, proof: &str) -> String {
    format!("transfer_tools: {tool} finished with proof {proof}")
}
pub fn sftp_unavailable_line() -> String {
    "transfer_tools: sftp backend was not provisioned".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_carry_names_and_proof_only() {
        assert_eq!(
            finished_line("remote_list", "executed"),
            "transfer_tools: remote_list finished with proof executed"
        );
        assert!(PULSE_SYNC_COPIED.starts_with("transfer_tools."));
    }
}

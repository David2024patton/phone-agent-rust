//! Diagnostics and telemetry names for the Linux
//! environment.
//!
//! Every event name here is a plain dotted word pair
//! the shell writes to the diag log and, for the pulse
//! set, emits to the Beacon collector
//! (pulse.itak.live/pulse). Event names and counts
//! only: no package file name, URL, or any other value
//! from the repository or a call ever rides one. A
//! package name may appear in a diag line only where
//! the line is the plain-words sentence the user also
//! sees (an install failure names the package it
//! failed on, the same words the tool answer carries).

/// Pulse event: an install finished.
pub const PULSE_INSTALL_FINISHED: &str = "linux_env.install_finished";
/// Pulse event: an install failed.
pub const PULSE_INSTALL_FAILED: &str = "linux_env.install_failed";
/// Pulse event: the app-start repair pass changed
/// something.
pub const PULSE_REPAIR_FINISHED: &str = "linux_env.repair_finished";
/// Pulse event: a run raised an environment request
/// (a package tool found the environment missing).
pub const PULSE_REQUEST_RAISED: &str = "linux_env.request_raised";

/// The diag line for a finished install: the counts
/// only.
pub fn install_finished_line(installed_now: usize, reused: usize) -> String {
    format!("linux_env: install finished, {installed_now} installed, {reused} already present")
}

/// The diag line for a failed install: the plain
/// failure sentence, which is the same sentence the
/// caller is handed.
pub fn install_failed_line(message: &str) -> String {
    format!("linux_env: install failed: {message}")
}

/// The diag line for a repair pass that changed
/// something: the summary sentence itself.
pub fn repair_line(summary: &str) -> String {
    format!("linux_env: repair: {summary}")
}

/// The diag line for a status read that found the
/// environment broken: how many packages are marked
/// installed with files missing.
pub fn broken_line(broken: usize) -> String {
    format!("linux_env: {broken} installed package(s) have files missing")
}

/// Pulse event: a command ran inside the environment
/// on the app-uid tier (part B).
pub const PULSE_EXEC_RAN: &str = "linux_env.exec_ran";
/// Pulse event: the prefix was staged for the shell
/// tier (part B).
pub const PULSE_DEPLOY_STAGED: &str = "linux_env.deploy_staged";
/// Pulse event: a shell-tier deploy drive finished
/// with the deployed copy current (part C).
pub const PULSE_DEPLOY_FINISHED: &str = "linux_env.deploy_finished";
/// Pulse event: a shell-tier deploy drive failed
/// (part C).
pub const PULSE_DEPLOY_FAILED: &str = "linux_env.deploy_failed";

/// Pulse event: an install preview fed a package
/// install approval ask (part C).
pub const PULSE_PREVIEW_BUILT: &str = "linux_env.preview_built";

/// The diag line for one install preview: the counts
/// only (how many packages an install would fetch and
/// their total download size). Package names stay off
/// this line; they ride the ask card, which is the
/// user's surface, not the collector's.
pub fn preview_line(to_install: usize, download_bytes: u64) -> String {
    format!(
        "linux_env: install preview, {to_install} to install, {download_bytes} bytes to download"
    )
}

/// The diag line for one staged deploy: whether the
/// tarball was rewritten, and its size in bytes. The
/// tag itself never rides a diag line (it is a pair
/// of hashes, and hashes stay off the channel like
/// every other value).
pub fn staged_line(restaged: bool, tarball_bytes: u64) -> String {
    if restaged {
        format!("linux_env: staged the shell-tier copy, {tarball_bytes} bytes")
    } else {
        "linux_env: the staged shell-tier copy is current".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_carry_counts_and_words_only() {
        assert_eq!(
            install_finished_line(24, 3),
            "linux_env: install finished, 24 installed, 3 already present"
        );
        assert!(PULSE_INSTALL_FINISHED.starts_with("linux_env."));
        assert!(broken_line(1).contains("files missing"));
    }
}

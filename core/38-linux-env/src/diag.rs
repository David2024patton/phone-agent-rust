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

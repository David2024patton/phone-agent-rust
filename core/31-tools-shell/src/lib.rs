//! Module 31-tools-shell: the shell tools family
//! remainder (parity item KG22).
//!
//! The original's shell and packages family has twelve
//! tools; ours already has the foreground one (the
//! workspace family's Bash). This crate builds the other
//! eleven, one module each: shell_background, bg_list,
//! bg_kill, pkg_install, pkg_search, pkg_list,
//! read_logcat, device_owner_shell, android_sdk_install,
//! env_status, and doctor. They ride the same roads as
//! the rest of the build: commands run through the
//! runner seam in the workspace folder (the road Bash
//! runs on), background jobs live in a file store under
//! the workspace's .harness folder (the original's
//! BgProcessStore shape), and every world acting tool
//! rides the approvals ladder through its class.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: every outcome carries plain diag lines (event
//! names and proof words only, never a command or any
//! argument value) for the shell to write to the diag
//! log, and the diag module names the Beacon pulse
//! events (pulse.itak.live/pulse) for this family.
//!
//! Honest limits, stated once here and in
//! DRIFT-0.36.82: the package tools and the SDK install
//! ride a package backend seam; no Linux environment
//! backend is provisioned in this build yet, so with no
//! backend configured they answer with the original's
//! plain environment-not-ready sentence, exactly as the
//! original does before its environment is installed.
//! device_owner_shell likewise refuses plainly: this
//! build has no device owner enrollment. The seams are
//! proven on the host with a fake backend.

pub mod android_sdk_install;
pub mod bg_kill;
pub mod bg_list;
pub mod bgstore;
pub mod config;
pub mod contract;
pub mod device_owner_shell;
pub mod diag;
pub mod doctor;
pub mod env_status;
pub mod pkg;
pub mod pkg_install;
pub mod pkg_list;
pub mod pkg_search;
pub mod read_logcat;
pub mod runner;
pub mod shell_background;
pub mod tools;

#[cfg(test)]
mod test_support;

pub use bgstore::BgEntry;
pub use config::ShellToolsConfig;
pub use contract::{class_default_on, is_shell_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use runner::{CommandRunner, ProcessRunner, RunResult};
pub use tools::{run_tool, tool_definitions, ShellToolOutcome};

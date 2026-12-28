//! Module 30-tools-git: the local git tools family
//! (parity item KG22).
//!
//! The ten git tools of the original, one module each:
//! git_status, git_diff, git_commit, git_log, git_show,
//! git_branch, git_branch_manage, git_checkout, git_push,
//! and git_pull. Every tool builds its git command line
//! in the commands module (the original's GitTools.kt
//! builders, ported one for one: the safe.directory and
//! no-auto-maintenance flags on every segment, the
//! .harness exclusion on commit, the upstream self-heal
//! on push) and runs it through the runner seam in the
//! workspace folder, the same road the workspace family's
//! Bash tool runs on. The crate is transport free: the
//! shell passes plain config values in and the production
//! runner spawns the configured shell itself.
//!
//! The read tools are read only; commit, branch_manage,
//! checkout, push, and pull are world acting and ride
//! the approvals ladder like every world acting tool.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: every outcome carries plain diag lines (event
//! names and proof words only, never a command, a path,
//! or any argument value) for the shell to write to the
//! diag log, and the diag module names the Beacon pulse
//! events (pulse.itak.live/pulse) for this family.
//!
//! Honest limit, stated once here and in DRIFT-0.36.82:
//! the family runs git through the shell road, so it
//! works wherever a working git binary runs under the
//! app. On the emulator today no git binary does (see
//! NG28 and NG29), so on device the tools answer with
//! the original's plain "git is not available here"
//! refusal until a git binary is provisioned; the
//! command builders, the result shaping, and the retry
//! and self-heal flows are proven on the host, where
//! git runs.

pub mod branch;
pub mod branch_manage;
pub mod checkout;
pub mod commands;
pub mod commit;
pub mod config;
pub mod contract;
pub mod diag;
pub mod diff;
pub mod log;
pub mod pull;
pub mod push;
pub mod quote;
pub mod result;
pub mod run;
pub mod runner;
pub mod show;
pub mod status;
pub mod tools;

#[cfg(test)]
mod test_support;

pub use config::GitConfig;
pub use contract::{class_default_on, is_git_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use runner::{CommandRunner, ProcessRunner, RunResult};
pub use tools::{run_tool, tool_definitions, GitToolOutcome};

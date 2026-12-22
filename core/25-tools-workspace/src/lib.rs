//! Module 25-tools-workspace: the workspace tools family.
//!
//! Five small tools the agent loop can call in Code mode:
//! glob, read, write, and edit for text files in one
//! workspace folder, plus bash for shell commands that run
//! with that folder as the working directory. Every path a
//! tool touches is resolved inside the workspace root first;
//! escapes are refused in plain words. The crate is
//! transport free: the shell passes plain config values in
//! and this crate does the file and process work itself.
//! Beside the tools sits the snapshot: a bounded count of
//! what is in the workspace, so the app can state the
//! workspace state it already knows before a run.

pub mod bash;
pub mod config;
pub mod contract;
pub mod edit;
pub mod glob;
pub mod paths;
pub mod read;
pub mod snapshot;
pub mod tools;
pub mod write;

#[cfg(test)]
mod test_support;

pub use config::WorkspaceConfig;
pub use contract::{
    class_default_on, is_workspace_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS,
};
pub use paths::{relative_display, resolve_in_workspace};
pub use snapshot::{snapshot, snapshot_line, WorkspaceSnapshot};
pub use tools::{run_tool, tool_definitions, WorkspaceToolOutcome};

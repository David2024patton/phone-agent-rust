//! Module 25-tools-workspace: the workspace tools family.
//!
//! Six small tools the agent loop can call in Code mode:
//! glob, read, write, and edit for text files in one
//! workspace folder, bash for shell commands that run
//! with that folder as the working directory, and
//! makepdf, which writes a real PDF in the folder from
//! structured content through the documents module
//! (core/27-documents). Every path a
//! tool touches is resolved inside the workspace root first;
//! escapes are refused in plain words. The crate is
//! transport free: the shell passes plain config values in
//! and this crate does the file and process work itself.
//! Beside the tools sits the snapshot: a bounded count of
//! what is in the workspace, so the app can state the
//! workspace state it already knows before a run.

pub mod bash;
pub mod cancel;
pub mod config;
pub mod contract;
pub mod diag;
pub mod edit;
pub mod fuzzy;
pub mod glob;
pub mod history;
pub mod history_tools;
pub mod makepdf;
pub mod multi_edit;
pub mod notes;
pub mod notes_recall;
pub mod notes_tools;
pub mod patch;
pub mod paths;
pub mod read;
pub mod snapshot;
pub mod tools;
pub mod write;

#[cfg(test)]
mod test_support;

pub use cancel::{clear_run_cancel, request_run_cancel, run_cancel_requested};
pub use config::WorkspaceConfig;
pub use contract::{
    class_default_on, is_workspace_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS,
};
pub use history::{sha256_hex, FileVersion};
pub use notes_recall::recall_block;
pub use paths::{relative_display, resolve_in_workspace};
pub use snapshot::{snapshot, snapshot_line, WorkspaceSnapshot};
pub use tools::{run_tool, tool_definitions, WorkspaceToolOutcome};

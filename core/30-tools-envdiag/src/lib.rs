//! Module 30-tools-envdiag: the CodeGraph, language
//! server, plugins, doctor, and env_status cluster
//! (parity item KG25). The app-settings half of KG25
//! (app_settings_find and app_settings_change) already
//! landed as NG32 in core/29-tools-settings and is not
//! duplicated here.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: every outcome carries plain diag lines (event
//! names and counts only, never file contents, tokens,
//! or secret values) and the diag module names the
//! Beacon pulse events for this family.

pub mod codegraph;
pub mod config;
pub mod contract;
pub mod diag;
pub mod doctor;
pub mod env_status;
pub mod github;
pub mod index;
pub mod lsp;
pub mod plugins;
pub mod tools;

pub use config::EnvDiagConfig;
pub use contract::{is_envdiag_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use index::{build_index, load_index, save_index, CodeIndex, Edge, Symbol};
pub use plugins::{PluginRecord, PluginStore};
pub use tools::{run_tool, tool_definitions, EnvDiagOutcome, EnvDiagState};

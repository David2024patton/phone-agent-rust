//! Module 29-tools-settings: the agent settings tools
//! family (parity item NG32).
//!
//! Two small tools the agent loop can call: app_settings_find
//! looks settings up in a catalog by plain words, and
//! app_settings_change changes a keyed setting by key. The
//! catalog is generated from the real settings registry
//! (module 01-config's Settings, serialized): every named
//! setting lands in the catalog with its key, its type, and
//! its current value, so the catalog can never drift from
//! the registry it describes. Extra sections register their
//! own rows into the same catalog through the registry
//! interface (see catalog::CatalogBuilder), which is how
//! user created custom sections (NG31) join: by
//! registration, not by editing this crate. The wiring
//! lives in app-core's settings_jni, against the landed
//! pa-config custom sections surface.
//!
//! The change tool is world acting. It rides the approvals
//! ladder like every other world acting tool (its class in
//! the contract table is what the ladder reads), and every
//! applied change reports its before and after values, so
//! the run record, which keeps every tool result, carries
//! the change with both values.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: every outcome carries plain diag lines (event
//! names and notes only, never a setting value and never
//! chat content) for the shell to write to the diag log,
//! and the diag module names the Beacon pulse events
//! (pulse.itak.live/pulse) the shell emits for this family.

pub mod catalog;
pub mod change;
pub mod config;
pub mod contract;
pub mod diag;
pub mod entry;
pub mod find;
pub mod store;
pub mod tools;

pub use catalog::{build_catalog, Catalog, CatalogBuilder, CatalogEntry};
pub use change::{apply_changes, Change, ChangeRequest, ChangeSet};
pub use config::SettingsToolsConfig;
pub use contract::{is_settings_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use entry::{normalize, SettingKind};
pub use find::{find_settings, FindHit};
pub use store::SettingsStore;
pub use tools::{run_tool, tool_definitions, SettingsToolOutcome};

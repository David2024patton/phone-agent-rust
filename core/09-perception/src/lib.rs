//! Module 09-perception: the screen reading family
//! (Phase 8).
//!
//! Three tools let the agent loop see the phone's
//! screen: `current_app` names the app in front,
//! `screen_summary` reads the screen as a short written
//! summary, and `screen_capture` takes a screenshot the
//! model can look at itself. The crate is transport
//! free: the shell owns the accessibility service and
//! the camera behind the `ScreenHost` seam and passes
//! plain config values in.
//!
//! The rules this module lives by:
//! - The model never sees the raw tree. The host's
//!   snapshot is parsed, filtered, and rendered into
//!   summary lines here, and only those lines leave.
//! - Masking comes before summary. Every window is
//!   judged through the approvals tier book
//!   (core/12-approvals) before any of its nodes are
//!   read; a masked window renders one placeholder
//!   line naming only the kind of app, never the
//!   package, and none of its content.
//! - Captures are gated. A screenshot of a masked app
//!   is refused by the capture judge and the host is
//!   never asked; every capture that does run has
//!   already passed the non-waivable screenshot ask in
//!   the approvals ladder before it reaches this crate.
//! - A password node's own text is never rendered,
//!   anywhere.

pub mod capture;
pub mod config;
pub mod contract;
pub mod filters;
pub mod host;
pub mod mask;
pub mod summary;
pub mod tools;
pub mod tree;

#[cfg(test)]
mod test_support;

pub use capture::{judge_capture, CaptureJudge};
pub use config::PerceptionConfig;
pub use contract::{
    is_perception_tool, spec_for, ToolSpec, CAPTURE_FILE_MARKER, TOOL_FAMILY, TOOL_SPECS,
};
pub use filters::{filter_tree, FilterStats};
pub use host::{CaptureScope, HostApp, HostCapture, HostStatus, ScreenHost};
pub use mask::{is_masked, masked_words, verdict, Mask};
pub use summary::{summarize, Summary, SummaryStats};
pub use tools::{
    run_current_app, run_screen_capture, run_screen_summary, tool_definitions, Outcome,
};
pub use tree::{parse_snapshot, Node, Snapshot, Window};

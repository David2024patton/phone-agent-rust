//! Module 26-output-rules: the harness output rules
//! (Phase 17).
//!
//! Standing output rules stop being advice to the model
//! and become behavior of the harness itself. This crate
//! owns one job: a pure text transform over completed
//! assistant text, applied at the render seam before the
//! text is shown or spoken. Rule one is the dash rule:
//! no em dashes and no double hyphens in assistant prose.
//!
//! The transform is prose only. Fenced code blocks,
//! inline code spans, markdown link targets, bare URLs,
//! and file paths are protected spans and pass through
//! byte for byte. The crate is transport free and holds
//! no state: the shell passes the two named switches in
//! from pa-config (`output_rules_enabled` and
//! `output_rule_no_em_dash` in core/01-config) and this
//! crate does the rewriting. Diagnostics ride the `log`
//! callback, the same shape core/03-downloader uses; the
//! crate carries no telemetry of its own, like
//! core/25-tools-workspace, and no vendor telemetry is
//! involved anywhere.

pub mod filter;
pub mod protect;
pub mod rules;

pub use filter::{filter_assistant_text, filter_assistant_text_with_log};
pub use rules::OutputRules;

#[cfg(test)]
mod tests;

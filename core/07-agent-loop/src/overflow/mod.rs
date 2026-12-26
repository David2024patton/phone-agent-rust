//! Overflow window learning (NG13): reading a door's
//! "the request is too long for this model" error, the
//! one-for-one copy of the original's ContextOverflow
//! (agent/ContextOverflow.kt) plus its ContextBudget.
//!
//! Gateways often serve a model with a smaller window
//! than the model itself has, and the error is the only
//! place that real window shows up. This module is the
//! parser plus the per-run recovery state machine: it
//! parses the real limit out of the error, learns a
//! smaller window for that provider and model, and the
//! session persists it (through the settings store's
//! learned_context_limits map) and budgets against it on
//! later runs. The compaction trigger also moves down
//! when the door's own count of a rejected request runs
//! ahead of the loop's estimate.
//!
//! One job per file, per the modular law:
//! - `parse`: the marker lists and the number scanners
//!   (the original's regexes, in the original's order).
//! - `format`: the token count rendering the notice
//!   uses, the original's formatTokenCount.
//! - `recovery`: the Recovery state machine and its
//!   notice strings.
//! - `budget`: the ContextBudget the session holds.
//! - `diag`: the diagnostic lines and the telemetry
//!   pulse name this module's events ride, so every
//!   refusal, learning, and verdict can be pulled back
//!   out of the run record and the Beacon collector
//!   (pulse_url in settings, system name Beacon).
//!
//! The three constants the original hard coded are
//! named settings here, per the nothing-hard-coded law:
//! overflow_max_recoveries (2), overflow_min_limit_tokens
//! (4096), overflow_max_estimate_scale (4.0), all in
//! core/01-config.

pub mod budget;
pub mod diag;
pub mod format;
pub mod parse;
pub mod recovery;

pub use budget::ContextBudget;
pub use format::format_token_count;
pub use parse::{is_overflow, reported_limit, reported_tokens};
pub use recovery::Recovery;

#[cfg(test)]
mod tests;

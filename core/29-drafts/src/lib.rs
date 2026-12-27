//! Module 29-drafts: drafts held for a tap
//! (Phase 21 step 4).
//!
//! When the Assistant prepares an outward action it
//! cannot complete without approval, the prepared work
//! is stored here as a draft instead of dying at the
//! ask. The MyCo rule: it drafts, he decides, and no
//! prepared work is lost.
//!
//! - `record` holds one draft: the finished content,
//!   its target, the Pro that prepared it, and the run
//!   it came from, plus the discard and execution
//!   records.
//! - `store` is the one JSON store for the drafts,
//!   with hold, edit, and discard. Discarding is final
//!   and recorded as discarded, by the user, with the
//!   time. Drafts carry no expiry in this phase.
//! - `execute` is the only door from a draft to a
//!   send: it runs core/12-approvals `decide` first,
//!   at the same rung and under the same BLOCKED floor
//!   as the live action, records a user decision given
//!   at its ask for the approval log, and only then
//!   runs the same tool or connector call that
//!   prepared the draft. A failed execution keeps the
//!   draft, marked stale with what failed.
//!
//! Diagnostics and telemetry ride the caller's
//! channels: store loads and saves return plain words
//! notes, and the approve report carries event names
//! and diag notes only, never draft content. Named
//! values (the caps, the list labels) live in
//! core/01-config; this crate receives the caps as
//! plain values, the approvals crate pattern. This
//! crate never reads a clock: every time arrives as a
//! parameter.

pub mod execute;
pub mod record;
pub mod store;

pub use execute::{
    approve_and_execute, begin_approval, class_for, finish_execution, ApproveOutcome,
    ApproveReport, BeginOutcome, BeginReport, DraftExecutor,
};
pub use record::{Draft, DraftKind, DraftStatus, HoldReason};
pub use store::{load, save, DraftLimits, DraftStore, LoadedStore};

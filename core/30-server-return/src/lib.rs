//! Module 30-server-return: the return path (HARNESS-PLAN
//! Phase 14, step 3).
//!
//! When a run executes on the user's own home computer
//! (the server provider of step 1, handed off under the
//! rule of step 2), what it produces comes back to the
//! phone chat that started the job. This crate owns that
//! return: the package shape, its verification, and its
//! settlement into the originating thread. Everything
//! stays on the user's own machines; no vendor cloud sits
//! in the middle of a return.
//!
//! File map, one job per file:
//!
//! - `package` holds the return package itself: a named,
//!   versioned structure, the companion to step 2's
//!   handoff context package. It carries the run's reply
//!   text, its tool outcomes, and its artifact references
//!   (name, size, SHA-256, and the bytes only for
//!   artifacts under the named inline cap).
//! - `verify` holds the acceptance rules: the named caps
//!   from core/01-config read into a [`ReturnConfig`], the
//!   version check, and the artifact hash check. A package
//!   that fails is refused whole with a plain words
//!   reason; nothing is ever truncated into a partial
//!   append.
//! - `settle` holds the settlement: the verified package
//!   is appended to the ORIGINATING thread through a
//!   [`settle::ReturnSink`], the one message store path
//!   local turns use (app-core implements the sink over
//!   the thread store). Settlement is idempotent per run,
//!   a missing thread is a recorded outcome, and a failed
//!   or partial return settles with a plain words failure
//!   note through the same sink, never a bare marker and
//!   never a hang.
//!
//! Diagnostics from birth: every settlement returns diag
//! lines beside its outcome. The lines carry the
//! placement marker, counts, sizes, and reason names
//! only, never chat content, payloads, file contents, or
//! secrets. Telemetry from birth: the caller emits the
//! [`settle::TELEMETRY_EVENT_SETTLED`] pulse (Beacon, the
//! app's own collector) with the same counts beside those
//! diag lines; this crate itself sends nothing.
//!
//! Inert by construction: nothing in this crate runs
//! unless a return package arrives. With no handoff
//! (steps 1 and 2 absent or unused) no package ever
//! arrives and no existing behavior changes.

pub mod package;
pub mod settle;
pub mod verify;

pub use package::{ArtifactRef, ReturnPackage, ToolOutcome, PACKAGE_VERSION, PLACEMENT_SERVER};
pub use settle::{
    settle_partial, settle_return, AppendMessage, ReturnSink, SettleOutcome, SettleReport,
    ThreadState, TELEMETRY_EVENT_SETTLED,
};
pub use verify::{verify, Refusal, ReturnConfig, VerifiedPackage};

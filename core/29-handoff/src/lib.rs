//! Module 29-handoff: the Phase 14 step 2 handoff rule.
//!
//! Work moves between the phone and the user's own computer
//! only at tool-result boundaries in a run: never mid-tool and
//! never mid-generation. At a boundary the phone may hand the
//! run to its server provider (Phase 14 step 1, release
//! 0.36.117): the phone sends a package built from its saved
//! context, the server continues the run from there, and
//! approval requests route back to the phone and block the
//! server-side step until answered. Everything stays on the
//! user's own machines; no vendor cloud sits in the middle.
//!
//! The pieces:
//!
//! - [`decide`]: the handoff decision, one pure function over
//!   the run state at a boundary. No clock, no IO, no network.
//! - [`context`]: the versioned context package, built only
//!   from saved state (the thread's stored messages and the
//!   run record), never from unsaved in-flight buffers.
//! - [`placement`]: the placement seam. Placement settings
//!   proper are Phase 14 step 4 (release 0.36.120); until then
//!   a narrow trait stands in, with a named default that reads
//!   the `handoff_*` settings and the standing
//!   `never_offload_classes` list.
//! - [`relay`]: the approval relay. While a run executes on
//!   the computer arm, asks are decided by the phone through
//!   the same approvals ladder that runs locally; the relay
//!   itself never decides an ask.
//!
//! A handoff is an optimization of placement, never a new
//! failure mode: when the receiving side is absent or refuses,
//! the decision is Stay and the run simply continues on the
//! phone, with no user-visible failure.
//!
//! Debugging and telemetry from birth: every decision carries
//! a stable reason name, and [`telemetry`] builds the diag
//! lines and Beacon event names for this module. Those lines
//! carry event names, counts, sizes, and reason names only,
//! never chat content, context payloads, file contents, or
//! secrets.

pub mod context;
pub mod decide;
pub mod placement;
pub mod relay;
pub mod telemetry;

pub use context::{
    ContextError, ContextMessage, ContextPackage, RunSnapshot, SavedThreadState, PACKAGE_VERSION,
};
pub use decide::{
    decide, BoundaryPhase, HandoffConfig, HandoffDecision, HandoffInput, RequestMeta,
    ServerPresence,
};
pub use placement::{NamedDefaultPlacement, PlacementPolicy, PlacementVerdict};
pub use relay::{ApprovalRelay, RelayOutcome};

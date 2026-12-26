//! Module 29-crew-roster: the master Pro list's crew side
//! and pull-ins (Phase 22 addendum two, part 1).
//!
//! Addendum two gives every Pro sight of the master Pro
//! list and one road to an outsider: the pull-in. The
//! roster itself (identity basics only, never a soul)
//! lives in pa-pals `roster`, beside the Pro records it is
//! built from. This crate carries the rest:
//!
//! - `crew` holds the crew seam: the crew record and crew
//!   thread event shapes, and the two small traits the
//!   pull-in machinery runs against. The crews core
//!   (release 0.36.55, its own branch) owns the real crew
//!   store and thread store; at landing its types
//!   implement these traits and this crate runs unchanged.
//!   That adapter is the one join point between the two
//!   releases, named in docs/DRIFT-0.36.56.md.
//! - `json_store` is a JSON file implementation of the
//!   seam, so the machinery is real and provable at the
//!   store level on this branch. It retires when the
//!   crews core store takes over at landing.
//! - `pullin` holds the pull-in settle logic: the
//!   `crew_pull_in_mode` setting (ask by default, auto),
//!   request and refusal events recorded in the crew
//!   thread, the join event, and pending requests derived
//!   from the thread record.
//! - `scope` holds the join-point memory rule (a
//!   pulled-in Pro recalls the crew from its join event
//!   onward, never back) and the isolation rule (a named
//!   addressee resolves only inside the crew).
//!
//! Settings: every value comes from core/01-config
//! (`crew_pull_in_mode`, `crew_roster_enabled`,
//! `crew_pull_in_reason_max_chars`,
//! `crew_pull_in_pending_max_per_crew`); nothing is hard
//! coded here. Diagnostics: every refusal and store
//! problem is a plain words note returned with the
//! result, and the JNI wire logs each note through the
//! app diag channel. Telemetry: outcomes name their
//! Beacon pulse event (see `PullInOutcome::event_name`);
//! pulses carry event names and counts only, never
//! thread content, reasons, or roster data.

mod crew;
mod json_store;
mod pullin;
mod scope;

pub use crew::{CrewEvent, CrewRecord, CrewStore, CrewThreadLog};
pub use json_store::JsonCrewStore;
pub use pullin::{
    mode_of, pending_requests, request_pull_in, settle_pull_in, PullInMode, PullInOutcome,
    PullInRequest, KIND_JOIN, KIND_REFUSED, KIND_REQUEST,
};
pub use scope::{recall_floor, recall_slice, resolve_addressee, visible_from};

//! Module 12-approvals: the safety fence. The permission
//! ladder, the app tiers with the BLOCKED floor, standing
//! answers, the approval log, and the policy engine that
//! turns a tool call into Allow, Deny, or Ask.
//!
//! Phase 7 steps 1 to 4 land here: the ladder (`rung`), the
//! tiers (`floor`, `tiers`, `tierbook`), standing answers
//! (`standing`), and the prompt and verdict types plus the
//! pure decision function (`decide`). The engine is
//! transport-free and clock-free: the current time is always
//! an input parameter, never read from the system, and every
//! store takes its file path from the caller.
//!
//! One rule outranks every rung, Full access included: the
//! BLOCKED floor (banking, authenticator, crypto) is not a
//! safeguard the ladder can switch off, and the non-waivable
//! list (`nonwaivable`) asks at every rung and never takes a
//! standing answer.

pub mod class;
pub mod decide;
pub mod fingerprint;
pub mod floor;
pub mod log;
pub mod nonwaivable;
pub mod record;
pub mod rung;
pub mod standing;
pub mod standing_store;
pub mod store_io;
pub mod tier_store;
pub mod tierbook;
pub mod tiers;

pub use class::ActionClass;
pub use decide::{
    auto_continue_class, decide, AllowVia, ApprovalsConfig, AskPrompt, AskRequest, NetworkSource,
    Verdict, PACKAGE_INSTALL_TITLE, PACKAGE_INSTALL_WARNING,
};
pub use fingerprint::payload_fingerprint;
pub use log::ApprovalLog;
pub use nonwaivable::NonWaivable;
pub use record::{ApprovalRecord, Decision};
pub use rung::Rung;
pub use standing::{StandingAnswer, StandingAnswers};
pub use tierbook::TierBook;
pub use tiers::{AppRef, Tier};

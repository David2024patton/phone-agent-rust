//! Module 11-virtual-display: the virtual display
//! session lifecycle policy (Phase 8).
//!
//! A long job can run on a second screen, served by
//! Shizuku, while the user keeps the real screen. The
//! shell (Java) owns the platform objects: the Shizuku
//! binding, the display itself, and the capsule
//! screen. This crate owns the policy: the session
//! state machine every surface consults, so pairing,
//! permission, takeover, reboot loss, and idle end are
//! planned states with plain words, never a silent
//! stop.
//!
//! The rules this module lives by:
//! - The shell measures, this crate decides. The shell
//!   reports plain facts with every event; the policy
//!   answers with a state, a line for the user, a line
//!   for diagnostics, and whether input is allowed.
//! - Pairing loss on reboot is a planned state.
//!   Shizuku does not survive a restart, so a changed
//!   boot count lands in ShizukuStopped with the
//!   re-pairing prompt, never a silent stop.
//! - Takeover means the assistant's hands are off.
//!   Input is allowed in the Active state only; once
//!   the user takes the wheel, input stays off until
//!   the user hands the screen back.
//! - The background work switch gates every session.
//!   With it off, no session starts, whatever state
//!   the session is resting in.

pub mod config;
pub mod contract;
pub mod host;
pub mod policy;

pub use config::VirtualDisplayConfig;
pub use contract::{SessionEvent, SessionState};
pub use host::ProbeFacts;
pub use policy::{step, Step};

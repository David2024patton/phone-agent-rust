//! Module 29-privilege-bridge: Alpha83's own privilege
//! bridge (0.36.59 part 1, the server; 0.36.60 part 2,
//! the start flow).
//!
//! Alpha83 carries its own privileged server instead of
//! depending on a separate app for privilege. The design
//! follows the public reference pattern (a server
//! process started with shell identity through
//! app_process, handing the app a binder so system API
//! calls run at that level), implemented here in our
//! own stack and under Alpha83's own names throughout.
//!
//! The start flow is what makes that server usable with
//! no computer and no separate app: pair from inside
//! Alpha83 with the phone's own wireless debugging,
//! connect, run the starter, and restart after a reboot.
//! Pairing persists across a reboot; the server does
//! not. The server auto-starts at app launch from the
//! persisted pairing, verified by a tiny check (David's
//! order, 2026-12-26, overruling the one-tap design),
//! and never asks for a new pairing code. The manual
//! flow is the recovery path when the auto-start check
//! fails.
//!
//! The rules this module lives by:
//! - One engine per job: this is the only privilege
//!   module. The own server is the first transport; the
//!   external fallback is a transport choice inside
//!   this module, never a second control stack.
//! - Level honesty: a level is only ever the level a
//!   measured uid implies. App level is reported as app
//!   level, not dressed up as privilege. The level shown
//!   is the level the server's own check reported, never
//!   a stronger claim.
//! - Honest limits: the server dies on reboot and needs
//!   a restart; ADB level is limited and version
//!   dependent. Both are stated on the settings surface.
//! - The pairing code is a credential. It never
//!   appears in a diagnostic line, a telemetry
//!   event, a capture, or a fixture. [`flow::pairing`]
//!   is where that rule is enforced.
//! - Nothing is hard coded: ports, timeouts, and
//!   the server's starter entry are named settings
//!   in 01-config, carried in as [`PrivilegeConfig`].
//!
//! The shell (Java) owns the platform objects: the
//! server process, the binder, the provider that hands
//! the binder to the app, the starter, the sockets, and
//! the pairing exchange. This crate owns the policy:
//! level mapping, transport choice, the starter command
//! shape, the wire protocol, and the flow shapes, so
//! every surface plans the same states with the same
//! plain words.
//!
//! Two level types live here on purpose. The measured
//! level, [`level::PrivilegeLevel`], is what a measured
//! uid implies and is the crate root's `PrivilegeLevel`.
//! The flow's reported level word,
//! [`contract::PrivilegeLevel`], is the coarser word the
//! start flow plans against; it stays under `contract`
//! so the two never blur.

pub mod client;
pub mod config;
pub mod contract;
pub mod diag;
pub mod flow;
pub mod host;
pub mod launch;
pub mod level;
pub mod policy;
pub mod starter;
pub mod transport;

pub use client::{CallOutcome, TX_CHECK_PERMISSION, TX_EXEC, TX_GET_UID, TX_INPUT, TX_PING};
pub use config::PrivilegeConfig;
pub use contract::{BridgeState, FlowEvent};
pub use host::BridgeFacts;
pub use launch::{DownReason, LaunchCheck};
pub use level::{LevelReport, PrivilegeLevel};
pub use policy::{step_policy, Step};
pub use starter::{adb_command, server_command, REBOOT_LIMIT_LINE};
pub use transport::{choose, PrivilegeTransport, TransportFacts};

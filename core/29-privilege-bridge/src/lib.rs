//! Module 29-privilege-bridge: Alpha83's own privilege
//! bridge (0.36.59, part 1 of the built-in bridge).
//!
//! Alpha83 carries its own privileged server instead of
//! depending on a separate app for privilege. The design
//! follows the public reference pattern (a server
//! process started with shell identity through
//! app_process, handing the app a binder so system API
//! calls run at that level), implemented here in our
//! own stack and under Alpha83's own names throughout.
//!
//! The rules this module lives by:
//! - One engine per job: this is the only privilege
//!   module. The own server is the first transport; the
//!   external fallback is a transport choice inside
//!   this module, never a second control stack.
//! - Level honesty: a level is only ever the level a
//!   measured uid implies. App level is reported as app
//!   level, not dressed up as privilege.
//! - Honest limits: the server dies on reboot and needs
//!   a restart; ADB level is limited and version
//!   dependent. Both are stated on the settings surface.
//!
//! The shell (Java) owns the platform objects: the
//! server process, the binder, the provider that hands
//! the binder to the app, and the starter. This crate
//! owns the policy: level mapping, transport choice,
//! the starter command shape, and the wire protocol.

pub mod client;
pub mod config;
pub mod diag;
pub mod launch;
pub mod level;
pub mod starter;
pub mod transport;

pub use client::{CallOutcome, TX_CHECK_PERMISSION, TX_EXEC, TX_GET_UID, TX_INPUT, TX_PING};
pub use config::PrivilegeConfig;
pub use launch::{DownReason, LaunchCheck};
pub use level::{LevelReport, PrivilegeLevel};
pub use starter::{adb_command, server_command, REBOOT_LIMIT_LINE};
pub use transport::{choose, PrivilegeTransport, TransportFacts};

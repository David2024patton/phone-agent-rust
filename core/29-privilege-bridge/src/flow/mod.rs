//! The flow area of the privilege bridge: one file
//! per job, in the order the start flow runs them.
//!
//! - [`pairing`] pairs Alpha83 with the phone's own
//!   wireless debugging from inside the app.
//! - [`connect`] connects to wireless debugging and
//!   frames the ADB wire protocol the shell channel
//!   speaks.
//! - [`starter`] builds the command that launches
//!   Alpha83's own privileged server, on the
//!   wireless road and on the root road.
//! - [`restart`] decides the one-tap restart after
//!   a reboot, which never asks for a new pairing
//!   code.

pub mod connect;
pub mod pairing;
pub mod restart;
pub mod starter;

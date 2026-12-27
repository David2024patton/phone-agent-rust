//! The facts the shell measures and hands to the
//! policy with every step.
//!
//! The shell measures, this crate decides. Every
//! field here is a plain measured value. No field
//! can carry the pairing code: the code never leaves
//! the pairing exchange, so it is not a fact.

use crate::contract::PrivilegeLevel;

/// The measured facts one policy step runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BridgeFacts {
    /// True when Alpha83's own privileged server
    /// answers its level check right now.
    pub server_alive: bool,
    /// True when a wireless debugging pairing is
    /// stored on the phone for Alpha83.
    pub pairing_stored: bool,
    /// The phone's current boot count. It rises by
    /// one on every reboot.
    pub boot_count: u32,
    /// The boot count the phone was on when the
    /// pairing was stored, when one was recorded.
    pub paired_boot_count: Option<u32>,
    /// True when the root road exists on this phone
    /// (a su binary answers).
    pub root_available: bool,
    /// The privilege level the server's own level
    /// check reported (the 0.36.59 check). None when
    /// no server answers.
    pub reported_level: PrivilegeLevel,
    /// True when wireless debugging is on in system
    /// settings, as far as the shell can tell.
    pub wireless_debugging_on: bool,
    /// The port wireless debugging reports for the
    /// connect step, or 0 when none was measured.
    pub reported_port: u32,
}

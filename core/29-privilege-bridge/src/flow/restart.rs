//! The restart step of the start flow.
//!
//! The privileged server does not survive a reboot:
//! the process dies with the phone. What does
//! survive is the pairing. Wireless debugging keeps
//! the paired key across a reboot, so after a reboot
//! Alpha83 does not pair again; at the next app
//! start the auto-start reconnects and runs the
//! starter on its own, with no tap and no new
//! pairing code.
//!
//! This module owns that decision and nothing else:
//! given the measured facts, it says whether a
//! restart is owed (the raise is automatic at app
//! start since David's 2026-12-26 overrule of the
//! one-tap design), whether a fresh start is owed,
//! whether pairing comes first, or whether nothing
//! is owed because the server already answers.

use crate::host::BridgeFacts;

/// What the restart step decides from the facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartDecision {
    /// The server already answers. Nothing to do.
    AlreadyRunning,
    /// The phone rebooted, a pairing is stored, and
    /// the server is down: the restart is owed. The
    /// raise itself is automatic at the next app
    /// start (David's order, 2026-12-26 overruled
    /// the one-tap design); this decision names the
    /// state the surface shows until the raise
    /// lands, and the recovery offer when the raise
    /// fails. No new pairing code is asked for,
    /// ever, on this road.
    OfferOneTapRestart,
    /// No reboot, a pairing is stored, and the
    /// server is down: the plain start road.
    StartFresh,
    /// No pairing is stored: the pairing road comes
    /// first.
    NeedsPairing,
}

/// Decide the restart offer from the measured
/// facts.
///
/// The reboot test is the boot count: the phone's
/// boot count rises by one on every reboot, so a
/// live boot count past the paired boot count means
/// the phone rebooted after pairing. The pairing
/// itself is stored by wireless debugging and is
/// still good; only the server process is gone.
pub fn decide(facts: &BridgeFacts) -> RestartDecision {
    if facts.server_alive {
        return RestartDecision::AlreadyRunning;
    }
    if !facts.pairing_stored {
        return RestartDecision::NeedsPairing;
    }
    match facts.paired_boot_count {
        Some(paired_boot) if facts.boot_count > paired_boot => RestartDecision::OfferOneTapRestart,
        _ => RestartDecision::StartFresh,
    }
}

/// The plain line the surface shows for a decision.
pub fn decision_line(decision: RestartDecision) -> &'static str {
    match decision {
        RestartDecision::AlreadyRunning => "The privileged server is running. Nothing to restart.",
        RestartDecision::OfferOneTapRestart => {
            "The phone restarted, so the privileged server stopped. \
             Your pairing is still saved, so Alpha83 raises it on its \
             own at the next app start. No new pairing code is needed."
        }
        RestartDecision::StartFresh => {
            "The privileged server is not running. Alpha83 raises it \
             on its own at app start, from the saved pairing."
        }
        RestartDecision::NeedsPairing => {
            "Pair Alpha83 with wireless debugging first. Pairing is one time; \
             after that, starts and restarts are one tap."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(
        server_alive: bool,
        pairing_stored: bool,
        boot: u32,
        paired: Option<u32>,
    ) -> BridgeFacts {
        BridgeFacts {
            server_alive,
            pairing_stored,
            boot_count: boot,
            paired_boot_count: paired,
            root_available: false,
            reported_level: crate::contract::PrivilegeLevel::None,
            wireless_debugging_on: true,
            reported_port: 0,
        }
    }

    #[test]
    fn a_running_server_needs_no_restart() {
        assert_eq!(
            decide(&facts(true, true, 9, Some(8))),
            RestartDecision::AlreadyRunning
        );
    }

    #[test]
    fn a_reboot_with_a_stored_pairing_offers_the_one_tap_restart() {
        assert_eq!(
            decide(&facts(false, true, 9, Some(8))),
            RestartDecision::OfferOneTapRestart
        );
    }

    #[test]
    fn no_reboot_with_a_stored_pairing_is_a_plain_start() {
        assert_eq!(
            decide(&facts(false, true, 8, Some(8))),
            RestartDecision::StartFresh
        );
        // A pairing recorded before boot counts were
        // kept still starts fresh, never re-pairs.
        assert_eq!(
            decide(&facts(false, true, 8, None)),
            RestartDecision::StartFresh
        );
    }

    #[test]
    fn no_pairing_means_pairing_first_even_after_a_reboot() {
        assert_eq!(
            decide(&facts(false, false, 9, None)),
            RestartDecision::NeedsPairing
        );
    }
}

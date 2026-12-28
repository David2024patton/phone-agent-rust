//! The privilege bridge policy: one step function
//! every surface consults.
//!
//! The shell measures, this crate decides. The
//! shell reports where the flow stands, what
//! happened, and the facts it measured; the policy
//! answers with the new state, a line for the user,
//! a line for diagnostics, the privilege level to
//! show, and whether the one-tap restart is on
//! offer.
//!
//! The rules this policy lives by:
//! - The bridge switch gates every start. With it
//!   off, no start and no pairing begins, whatever
//!   state the flow rests in.
//! - A reboot is a planned state, never a silent
//!   stop. A boot count past the paired boot count
//!   lands in StoppedByReboot with the one-tap
//!   restart on offer, and the restart never asks
//!   for a new pairing code: the pairing survives
//!   the reboot, only the server process dies.
//! - The level shown is the level the server's own
//!   check reported. When no server answers, the
//!   level is None, whatever road was tried.
//! - No line this policy builds carries the pairing
//!   code. The code is not a fact and never reaches
//!   this function.

use crate::config::PrivilegeConfig;
use crate::contract::{BridgeState, FlowEvent, PrivilegeLevel};
use crate::flow::restart::{self, RestartDecision};
use crate::host::BridgeFacts;

/// The answer one policy step hands back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The state the flow rests in after this step.
    pub state: BridgeState,
    /// The plain line for the user.
    pub user_line: String,
    /// The line for diagnostics: state and event
    /// words only, never a value.
    pub diag_line: String,
    /// The privilege level to show, from the facts.
    pub level: PrivilegeLevel,
    /// True when a restart is owed (the
    /// StoppedByReboot state): the auto-start raise
    /// is the normal road, and the surface offers
    /// the manual flow as the recovery path.
    pub offer_restart: bool,
    /// The telemetry event name for this step's
    /// outcome, when the collector counts it.
    pub event_name: Option<&'static str>,
}

fn step(
    state: BridgeState,
    user_line: &str,
    event: FlowEvent,
    facts: &BridgeFacts,
    event_name: Option<&'static str>,
) -> Step {
    let level = if facts.server_alive {
        facts.reported_level
    } else {
        PrivilegeLevel::None
    };
    Step {
        state,
        user_line: user_line.to_owned(),
        diag_line: format!(
            "privilege bridge: event {} lands in state {}",
            event.word(),
            state.word()
        ),
        level,
        offer_restart: state == BridgeState::StoppedByReboot,
        event_name,
    }
}

/// Step the privilege bridge policy once.
pub fn step_policy(
    config: &PrivilegeConfig,
    state: BridgeState,
    event: FlowEvent,
    facts: &BridgeFacts,
) -> Step {
    // A reboot noticed from any resting state lands
    // in the planned reboot state, as long as a
    // pairing is stored and the server is down.
    if event == FlowEvent::RebootNoticed {
        if restart::decide(facts) == RestartDecision::OfferOneTapRestart {
            return step(
                BridgeState::StoppedByReboot,
                restart::decision_line(RestartDecision::OfferOneTapRestart),
                event,
                facts,
                Some(crate::diag::EVENT_RESTART_OFFERED),
            );
        }
        return step(state, "", event, facts, None);
    }

    if !config.enabled {
        return step(
            state,
            "The privilege bridge is off in settings, so the start flow is closed.",
            event,
            facts,
            Some(crate::diag::EVENT_BRIDGE_OFF),
        );
    }

    // The launch auto-start (David's order,
    // 2026-12-26): at app start the check runs
    // first; a verified-up server lands in Running
    // with no tap anywhere. A down server with a
    // stored pairing raises on its own. A down
    // server with no pairing stays down and the
    // manual flow is the recovery path.
    match event {
        FlowEvent::VerifiedUp => {
            return step(
                BridgeState::Running,
                "The privileged server is on. Alpha83 verified it at start.",
                event,
                facts,
                Some(crate::diag::EVENT_LAUNCH_CHECK),
            );
        }
        FlowEvent::VerifiedDown => {
            let (down_state, line) = if !facts.pairing_stored {
                (
                    BridgeState::NotPaired,
                    "The privileged server is off: no pairing is stored. \
                     Pair once from the Privilege bridge screen; after that \
                     it starts on its own at every app start.",
                )
            } else if restart::decide(facts) == RestartDecision::OfferOneTapRestart {
                (
                    BridgeState::StoppedByReboot,
                    "The privileged server is off and the automatic start \
                     could not raise it. The manual start on the Privilege \
                     bridge screen is the recovery path.",
                )
            } else {
                (
                    BridgeState::Paired,
                    "The privileged server is off and the automatic start \
                     could not raise it. The manual start on the Privilege \
                     bridge screen is the recovery path.",
                )
            };
            return step(
                down_state,
                line,
                event,
                facts,
                Some(crate::diag::EVENT_AUTO_START_FAILED),
            );
        }
        FlowEvent::AutoStartRequested => {
            if !facts.pairing_stored {
                return step(
                    BridgeState::NotPaired,
                    "The privileged server is off: no pairing is stored. \
                     Pair once from the Privilege bridge screen; after that \
                     it starts on its own at every app start.",
                    event,
                    facts,
                    Some(crate::diag::EVENT_LAUNCH_CHECK),
                );
            }
            return step(
                BridgeState::Connecting,
                "Alpha83 is starting its privileged server on its own, \
                 from the saved pairing.",
                event,
                facts,
                Some(crate::diag::EVENT_LAUNCH_RAISE),
            );
        }
        _ => {}
    }

    match (state, event) {
        (_, FlowEvent::PairRequested) => step(
            BridgeState::Pairing,
            "Pairing with wireless debugging. Type the code the phone shows.",
            event,
            facts,
            Some(crate::diag::EVENT_PAIR_STARTED),
        ),
        (BridgeState::Pairing, FlowEvent::PairSucceeded) => step(
            BridgeState::Paired,
            "Paired. Alpha83 can now start its privileged server on this phone.",
            event,
            facts,
            Some(crate::diag::EVENT_PAIR_SUCCEEDED),
        ),
        (BridgeState::Pairing, FlowEvent::PairFailed) => step(
            BridgeState::Failed,
            "Pairing did not complete. Check that wireless debugging is on and type the code again.",
            event,
            facts,
            Some(crate::diag::EVENT_PAIR_FAILED),
        ),
        (_, FlowEvent::StartRequested) if !facts.pairing_stored => step(
            BridgeState::NotPaired,
            "Pair Alpha83 with wireless debugging first. Pairing is one time.",
            event,
            facts,
            None,
        ),
        (_, FlowEvent::StartRequested) => {
            let name = if state == BridgeState::StoppedByReboot {
                Some(crate::diag::EVENT_RESTART_STARTED)
            } else {
                Some(crate::diag::EVENT_CONNECT_STARTED)
            };
            step(
                BridgeState::Connecting,
                "Connecting to wireless debugging on this phone.",
                event,
                facts,
                name,
            )
        }
        (_, FlowEvent::RootStartRequested) if !facts.root_available => step(
            BridgeState::Failed,
            "This phone does not offer the root road. Use the wireless debugging road.",
            event,
            facts,
            Some(crate::diag::EVENT_START_FAILED),
        ),
        (_, FlowEvent::RootStartRequested) => step(
            BridgeState::Starting,
            "Starting the privileged server as root.",
            event,
            facts,
            Some(crate::diag::EVENT_ROOT_START_STARTED),
        ),
        (BridgeState::Connecting, FlowEvent::ConnectSucceeded) => step(
            BridgeState::Starting,
            "Connected. Starting the privileged server.",
            event,
            facts,
            Some(crate::diag::EVENT_STARTER_RAN),
        ),
        (BridgeState::Connecting, FlowEvent::ConnectFailed) => step(
            BridgeState::Failed,
            "Alpha83 could not connect to wireless debugging. Check that it is still on, then try again.",
            event,
            facts,
            Some(crate::diag::EVENT_CONNECT_FAILED),
        ),
        (BridgeState::Starting, FlowEvent::StarterSucceeded) => step(
            BridgeState::Running,
            "The privileged server is running.",
            event,
            facts,
            Some(crate::diag::EVENT_SERVER_RUNNING),
        ),
        (BridgeState::Starting, FlowEvent::StarterFailed) => step(
            BridgeState::Failed,
            "The privileged server did not start. Try the start again; if it keeps failing, re-pair from the pairing step.",
            event,
            facts,
            Some(crate::diag::EVENT_START_FAILED),
        ),
        (_, FlowEvent::ServerLost) => {
            if restart::decide(facts) == RestartDecision::OfferOneTapRestart {
                step(
                    BridgeState::StoppedByReboot,
                    restart::decision_line(RestartDecision::OfferOneTapRestart),
                    event,
                    facts,
                    Some(crate::diag::EVENT_RESTART_OFFERED),
                )
            } else {
                step(
                    BridgeState::Paired,
                    "The privileged server stopped. Start it again with one tap.",
                    event,
                    facts,
                    None,
                )
            }
        }
        _ => step(state, "", event, facts, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(alive: bool, stored: bool, boot: u32, paired: Option<u32>) -> BridgeFacts {
        BridgeFacts {
            server_alive: alive,
            pairing_stored: stored,
            boot_count: boot,
            paired_boot_count: paired,
            root_available: false,
            reported_level: PrivilegeLevel::Shell,
            wireless_debugging_on: true,
            reported_port: 0,
        }
    }

    #[test]
    fn the_full_first_start_road_walks_in_order() {
        let config = PrivilegeConfig::default();
        let f = facts(false, false, 4, None);
        let s = step_policy(
            &config,
            BridgeState::NotPaired,
            FlowEvent::PairRequested,
            &f,
        );
        assert_eq!(s.state, BridgeState::Pairing);
        let s = step_policy(&config, BridgeState::Pairing, FlowEvent::PairSucceeded, &f);
        assert_eq!(s.state, BridgeState::Paired);

        let f = facts(false, true, 4, Some(4));
        let s = step_policy(&config, BridgeState::Paired, FlowEvent::StartRequested, &f);
        assert_eq!(s.state, BridgeState::Connecting);
        let s = step_policy(
            &config,
            BridgeState::Connecting,
            FlowEvent::ConnectSucceeded,
            &f,
        );
        assert_eq!(s.state, BridgeState::Starting);
        let f = facts(true, true, 4, Some(4));
        let s = step_policy(
            &config,
            BridgeState::Starting,
            FlowEvent::StarterSucceeded,
            &f,
        );
        assert_eq!(s.state, BridgeState::Running);
        assert_eq!(s.level, PrivilegeLevel::Shell);
    }

    #[test]
    fn a_start_without_pairing_goes_back_to_pairing() {
        let config = PrivilegeConfig::default();
        let f = facts(false, false, 4, None);
        let s = step_policy(
            &config,
            BridgeState::NotPaired,
            FlowEvent::StartRequested,
            &f,
        );
        assert_eq!(s.state, BridgeState::NotPaired);
    }

    #[test]
    fn a_reboot_lands_in_the_planned_state_with_the_restart_on_offer() {
        let config = PrivilegeConfig::default();
        let f = facts(false, true, 5, Some(4));
        let s = step_policy(&config, BridgeState::Running, FlowEvent::RebootNoticed, &f);
        assert_eq!(s.state, BridgeState::StoppedByReboot);
        assert!(s.offer_restart);
        assert!(s.user_line.contains("No new pairing code is needed"));
        assert_eq!(s.level, PrivilegeLevel::None);
    }

    #[test]
    fn the_restart_after_a_reboot_uses_the_start_road_with_no_pairing() {
        let config = PrivilegeConfig::default();
        let f = facts(false, true, 5, Some(4));
        let s = step_policy(
            &config,
            BridgeState::StoppedByReboot,
            FlowEvent::StartRequested,
            &f,
        );
        assert_eq!(s.state, BridgeState::Connecting);
        assert_eq!(s.event_name, Some(crate::diag::EVENT_RESTART_STARTED));
    }

    #[test]
    fn the_launch_auto_start_raises_from_a_stored_pairing_with_no_tap() {
        let config = PrivilegeConfig::default();
        let f = facts(false, true, 5, Some(4));
        let s = step_policy(
            &config,
            BridgeState::StoppedByReboot,
            FlowEvent::AutoStartRequested,
            &f,
        );
        assert_eq!(s.state, BridgeState::Connecting);
        assert_eq!(s.event_name, Some(crate::diag::EVENT_LAUNCH_RAISE));
    }

    #[test]
    fn a_verified_up_launch_lands_in_running() {
        let config = PrivilegeConfig::default();
        let f = facts(true, true, 5, Some(4));
        let s = step_policy(&config, BridgeState::Paired, FlowEvent::VerifiedUp, &f);
        assert_eq!(s.state, BridgeState::Running);
        assert_eq!(s.level, PrivilegeLevel::Shell);
        assert_eq!(s.event_name, Some(crate::diag::EVENT_LAUNCH_CHECK));
    }

    #[test]
    fn a_verified_down_launch_names_the_recovery_path() {
        let config = PrivilegeConfig::default();
        let f = facts(false, true, 5, Some(4));
        let s = step_policy(&config, BridgeState::Paired, FlowEvent::VerifiedDown, &f);
        assert_eq!(s.state, BridgeState::StoppedByReboot);
        assert!(s.user_line.contains("recovery path"));
        let f = facts(false, false, 5, None);
        let s = step_policy(&config, BridgeState::NotPaired, FlowEvent::VerifiedDown, &f);
        assert_eq!(s.state, BridgeState::NotPaired);
        assert!(s.user_line.contains("no pairing is stored"));
    }

    #[test]
    fn the_off_switch_refuses_every_start() {
        let config = PrivilegeConfig {
            enabled: false,
            ..PrivilegeConfig::default()
        };
        let f = facts(false, true, 4, Some(4));
        let s = step_policy(&config, BridgeState::Paired, FlowEvent::StartRequested, &f);
        assert_eq!(s.state, BridgeState::Paired);
        assert!(s.user_line.contains("off in settings"));
    }

    #[test]
    fn the_root_road_refuses_plainly_without_root() {
        let config = PrivilegeConfig::default();
        let f = facts(false, true, 4, Some(4));
        let s = step_policy(
            &config,
            BridgeState::Paired,
            FlowEvent::RootStartRequested,
            &f,
        );
        assert_eq!(s.state, BridgeState::Failed);
    }

    #[test]
    fn diag_lines_carry_words_only() {
        let config = PrivilegeConfig::default();
        let f = facts(false, true, 4, Some(4));
        let s = step_policy(&config, BridgeState::Paired, FlowEvent::StartRequested, &f);
        assert!(s.diag_line.chars().all(|c| !c.is_ascii_digit()));
    }
}

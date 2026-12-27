//! The words the privilege bridge flow speaks: the
//! bridge states and the privilege levels, each with
//! its wire word and its plain line for the user.
//!
//! The shell and the core agree on these words only.
//! A word neither side knows steps nothing: the
//! policy hands the shell's own state word back
//! unchanged, the same refusal shape the virtual
//! display policy uses.

/// Where the privileged server stands, as the start
/// flow sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeState {
    /// No pairing is stored and the server is not
    /// running. The first road is pairing.
    NotPaired,
    /// A pairing attempt is running.
    Pairing,
    /// A pairing is stored but the server is not
    /// running and no reboot has been noticed. The
    /// next step is connect and start.
    Paired,
    /// A connect attempt to wireless debugging is
    /// running.
    Connecting,
    /// The starter command is running.
    Starting,
    /// The privileged server answers.
    Running,
    /// The phone rebooted since the pairing was
    /// stored. The server is gone; the pairing is
    /// not. The auto-start at the next app launch
    /// raises the server from the stored pairing
    /// with no tap and no new pairing code; this
    /// state is what the surface shows until the
    /// raise lands or fails.
    StoppedByReboot,
    /// A start or pairing attempt failed. The user
    /// line on the step says what failed in plain
    /// words.
    Failed,
}

impl BridgeState {
    /// The wire word for this state.
    pub fn word(self) -> &'static str {
        match self {
            BridgeState::NotPaired => "not_paired",
            BridgeState::Pairing => "pairing",
            BridgeState::Paired => "paired",
            BridgeState::Connecting => "connecting",
            BridgeState::Starting => "starting",
            BridgeState::Running => "running",
            BridgeState::StoppedByReboot => "stopped_by_reboot",
            BridgeState::Failed => "failed",
        }
    }

    /// Read a state back from its wire word. An
    /// unknown word reads as None.
    pub fn from_word(word: &str) -> Option<BridgeState> {
        match word {
            "not_paired" => Some(BridgeState::NotPaired),
            "pairing" => Some(BridgeState::Pairing),
            "paired" => Some(BridgeState::Paired),
            "connecting" => Some(BridgeState::Connecting),
            "starting" => Some(BridgeState::Starting),
            "running" => Some(BridgeState::Running),
            "stopped_by_reboot" => Some(BridgeState::StoppedByReboot),
            "failed" => Some(BridgeState::Failed),
            _ => None,
        }
    }
}

/// What happened, as reported by the shell. Each
/// event is one measured outcome of one flow step;
/// the policy never guesses an outcome the shell did
/// not report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowEvent {
    /// The user asked to pair from inside Alpha83.
    PairRequested,
    /// The pairing exchange completed.
    PairSucceeded,
    /// The pairing exchange failed.
    PairFailed,
    /// The user asked to connect and start the
    /// server (also the one-tap restart after a
    /// reboot: same road, no new pairing code).
    StartRequested,
    /// The connect step reached wireless debugging.
    ConnectSucceeded,
    /// The connect step failed.
    ConnectFailed,
    /// The starter command ran and the server
    /// answered its level check.
    StarterSucceeded,
    /// The starter command failed or the server did
    /// not answer.
    StarterFailed,
    /// The user asked for the root road.
    RootStartRequested,
    /// The server stopped answering.
    ServerLost,
    /// App launch: the auto-start check ran and the
    /// server was down with a pairing stored, so the
    /// flow raises it on its own, no tap (David's
    /// order, 2026-12-26: the start is auto
    /// triggered when Alpha83 starts, with a tiny
    /// check to verify it is on).
    AutoStartRequested,
    /// The launch verification found the server up
    /// at a privileged level with permission.
    VerifiedUp,
    /// The launch verification found the server
    /// down. The facts carry the reason; the manual
    /// flow is the recovery path.
    VerifiedDown,
    /// The facts show the boot count moved past the
    /// paired boot count: the phone rebooted.
    RebootNoticed,
}

impl FlowEvent {
    /// Read an event from its wire word. An unknown
    /// word reads as None.
    pub fn from_word(word: &str) -> Option<FlowEvent> {
        match word {
            "pair_requested" => Some(FlowEvent::PairRequested),
            "pair_succeeded" => Some(FlowEvent::PairSucceeded),
            "pair_failed" => Some(FlowEvent::PairFailed),
            "start_requested" => Some(FlowEvent::StartRequested),
            "connect_succeeded" => Some(FlowEvent::ConnectSucceeded),
            "connect_failed" => Some(FlowEvent::ConnectFailed),
            "starter_succeeded" => Some(FlowEvent::StarterSucceeded),
            "starter_failed" => Some(FlowEvent::StarterFailed),
            "root_start_requested" => Some(FlowEvent::RootStartRequested),
            "server_lost" => Some(FlowEvent::ServerLost),
            "auto_start_requested" => Some(FlowEvent::AutoStartRequested),
            "verified_up" => Some(FlowEvent::VerifiedUp),
            "verified_down" => Some(FlowEvent::VerifiedDown),
            "reboot_noticed" => Some(FlowEvent::RebootNoticed),
            _ => None,
        }
    }

    /// The wire word for this event.
    pub fn word(self) -> &'static str {
        match self {
            FlowEvent::PairRequested => "pair_requested",
            FlowEvent::PairSucceeded => "pair_succeeded",
            FlowEvent::PairFailed => "pair_failed",
            FlowEvent::StartRequested => "start_requested",
            FlowEvent::ConnectSucceeded => "connect_succeeded",
            FlowEvent::ConnectFailed => "connect_failed",
            FlowEvent::StarterSucceeded => "starter_succeeded",
            FlowEvent::StarterFailed => "starter_failed",
            FlowEvent::RootStartRequested => "root_start_requested",
            FlowEvent::ServerLost => "server_lost",
            FlowEvent::AutoStartRequested => "auto_start_requested",
            FlowEvent::VerifiedUp => "verified_up",
            FlowEvent::VerifiedDown => "verified_down",
            FlowEvent::RebootNoticed => "reboot_noticed",
        }
    }
}

/// The privilege level the server actually holds,
/// from the level check the 0.36.59 server release
/// reports. The settings surface shows this word and
/// nothing stronger: the bridge never claims a level
/// the check did not report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrivilegeLevel {
    /// No server is running, so no level is held.
    #[default]
    None,
    /// The server runs with the shell identity ADB
    /// gives it. Stronger than the app alone, weaker
    /// than root, and its exact reach depends on the
    /// Android version.
    Shell,
    /// The server runs as root (the root road).
    Root,
}

impl PrivilegeLevel {
    /// The wire word for this level.
    pub fn word(self) -> &'static str {
        match self {
            PrivilegeLevel::None => "none",
            PrivilegeLevel::Shell => "shell",
            PrivilegeLevel::Root => "root",
        }
    }

    /// Read a level back from its wire word. An
    /// unknown word reads as None level, never a
    /// stronger one.
    pub fn from_word(word: &str) -> PrivilegeLevel {
        match word {
            "shell" => PrivilegeLevel::Shell,
            "root" => PrivilegeLevel::Root,
            _ => PrivilegeLevel::None,
        }
    }

    /// The plain line the settings surface shows for
    /// this level.
    pub fn plain_line(self) -> &'static str {
        match self {
            PrivilegeLevel::None => "Privilege level: none. The privileged server is not running.",
            PrivilegeLevel::Shell => {
                "Privilege level: shell (ADB). Stronger than the app alone, \
                 weaker than root. What it can reach depends on the Android version."
            }
            PrivilegeLevel::Root => "Privilege level: root. The server runs as root.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_words_round_trip() {
        for state in [
            BridgeState::NotPaired,
            BridgeState::Pairing,
            BridgeState::Paired,
            BridgeState::Connecting,
            BridgeState::Starting,
            BridgeState::Running,
            BridgeState::StoppedByReboot,
            BridgeState::Failed,
        ] {
            assert_eq!(BridgeState::from_word(state.word()), Some(state));
        }
        assert_eq!(BridgeState::from_word("bogus"), None);
    }

    #[test]
    fn event_words_round_trip() {
        for event in [
            FlowEvent::PairRequested,
            FlowEvent::PairSucceeded,
            FlowEvent::PairFailed,
            FlowEvent::StartRequested,
            FlowEvent::ConnectSucceeded,
            FlowEvent::ConnectFailed,
            FlowEvent::StarterSucceeded,
            FlowEvent::StarterFailed,
            FlowEvent::RootStartRequested,
            FlowEvent::ServerLost,
            FlowEvent::RebootNoticed,
            FlowEvent::AutoStartRequested,
            FlowEvent::VerifiedUp,
            FlowEvent::VerifiedDown,
        ] {
            assert_eq!(FlowEvent::from_word(event.word()), Some(event));
        }
        assert_eq!(FlowEvent::from_word("bogus"), None);
    }

    #[test]
    fn unknown_level_word_reads_as_none() {
        assert_eq!(PrivilegeLevel::from_word("shell"), PrivilegeLevel::Shell);
        assert_eq!(PrivilegeLevel::from_word("root"), PrivilegeLevel::Root);
        assert_eq!(PrivilegeLevel::from_word("system"), PrivilegeLevel::None);
        assert_eq!(PrivilegeLevel::from_word(""), PrivilegeLevel::None);
    }
}

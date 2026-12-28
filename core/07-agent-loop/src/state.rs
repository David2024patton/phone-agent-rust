//! The run states of one agent run and the legal moves
//! between them. Done, failed, and stopped are terminal:
//! once a run lands there it never moves again.

/// Where one agent run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    /// Created, not yet started.
    Queued,
    /// A step is in flight or the next step is being built.
    Running,
    /// A plan is written and waiting for approval.
    WaitingApproval,
    /// Held by a pause command; a resume re-emits the held
    /// action.
    Paused,
    /// Finished, with an answer or a plain-words report.
    Done,
    /// Failed in a way the user should see.
    Failed,
    /// Stopped by command.
    Stopped,
}

impl RunState {
    /// The wire word: "queued", "running", and so on.
    pub fn as_str(&self) -> &'static str {
        match self {
            RunState::Queued => "queued",
            RunState::Running => "running",
            RunState::WaitingApproval => "waiting_approval",
            RunState::Paused => "paused",
            RunState::Done => "done",
            RunState::Failed => "failed",
            RunState::Stopped => "stopped",
        }
    }

    /// Terminal states never move again.
    pub fn is_terminal(&self) -> bool {
        matches!(self, RunState::Done | RunState::Failed | RunState::Stopped)
    }
}

/// Whether a run may move from `from` to `to`. Staying in
/// the same state is not a move and is not listed; the
/// table here is exactly the legal moves:
///
/// - queued to running
/// - running to waiting_approval, paused, done, failed,
///   stopped
/// - waiting_approval to running, stopped, failed
/// - paused to running, stopped, failed
/// - done, failed, stopped: nowhere (terminal)
pub fn can_move(from: RunState, to: RunState) -> bool {
    use RunState::*;
    match from {
        Queued => matches!(to, Running),
        Running => matches!(to, WaitingApproval | Paused | Done | Failed | Stopped),
        WaitingApproval => matches!(to, Running | Stopped | Failed),
        Paused => matches!(to, Running | Stopped | Failed),
        Done | Failed | Stopped => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_words() {
        assert_eq!(RunState::Queued.as_str(), "queued");
        assert_eq!(RunState::Running.as_str(), "running");
        assert_eq!(RunState::WaitingApproval.as_str(), "waiting_approval");
        assert_eq!(RunState::Paused.as_str(), "paused");
        assert_eq!(RunState::Done.as_str(), "done");
        assert_eq!(RunState::Failed.as_str(), "failed");
        assert_eq!(RunState::Stopped.as_str(), "stopped");
    }

    #[test]
    fn legal_moves_match_the_table() {
        use RunState::*;
        assert!(can_move(Queued, Running));
        assert!(!can_move(Queued, Done));
        for to in [WaitingApproval, Paused, Done, Failed, Stopped] {
            assert!(can_move(Running, to), "running to {to:?}");
        }
        assert!(!can_move(Running, Queued));
        for to in [Running, Stopped, Failed] {
            assert!(can_move(WaitingApproval, to), "waiting to {to:?}");
        }
        assert!(!can_move(WaitingApproval, Done));
        assert!(!can_move(WaitingApproval, Paused));
        for to in [Running, Stopped, Failed] {
            assert!(can_move(Paused, to), "paused to {to:?}");
        }
        assert!(!can_move(Paused, Done));
        for from in [Done, Failed, Stopped] {
            for to in [
                Queued,
                Running,
                WaitingApproval,
                Paused,
                Done,
                Failed,
                Stopped,
            ] {
                assert!(!can_move(from, to), "{from:?} is terminal");
            }
        }
    }
}

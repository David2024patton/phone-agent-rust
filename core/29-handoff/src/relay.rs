//! The approval relay: approvals stay on the phone while
//! the server works.
//!
//! When a run executes on the computer arm and a step needs
//! approval, the ask routes back to the phone and the
//! server-side step blocks until the phone answers. The
//! relay is the bookkeeping for that block:
//!
//! - An ask the ladder allows or denies on its own rules
//!   (rungs 0 to 3, the BLOCKED floor, standing answers)
//!   resolves at once through the same pure
//!   `pa_approvals::decide` the local loop uses. The floor
//!   refuses at every rung and no relay path overrides it.
//! - An ask the ladder turns into a question becomes
//!   Blocked: it sits in the relay until the phone records
//!   an answer through [`ApprovalRelay::phone_answer`]. The
//!   relay has no answer method of its own and no timer: an
//!   unanswered ask blocks forever rather than proceeding,
//!   so auto-continue is forced off on this road whatever
//!   the stored setting says. No approval is ever decided
//!   on the computer side.

use std::collections::HashMap;

use pa_approvals::{
    decide, ApprovalsConfig, AskPrompt, AskRequest, Decision, StandingAnswers, TierBook, Verdict,
};

/// Where one relayed ask stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayOutcome {
    /// The ladder allowed the step; it may run on the server.
    Allowed,
    /// The ladder refused the step, with its plain reason.
    Denied {
        /// Why not, in plain words, from the ladder.
        reason: String,
    },
    /// The step is blocked on the phone. The prompt is what
    /// the phone shows; nothing runs until the phone answers.
    Blocked {
        /// The ask id the phone answers against.
        ask_id: String,
        /// The prompt the phone renders, verbatim.
        prompt: AskPrompt,
    },
}

struct Pending {
    prompt: AskPrompt,
}

/// The relay's bookkeeping. One relay serves one handed-off
/// run; ask ids are the caller's, unique within the run.
#[derive(Default)]
pub struct ApprovalRelay {
    pending: HashMap<String, Pending>,
    answered: HashMap<String, bool>,
}

impl ApprovalRelay {
    /// A fresh relay with nothing waiting.
    pub fn new() -> ApprovalRelay {
        ApprovalRelay::default()
    }

    /// The prompt a blocked ask is showing on the phone, so
    /// the phone can re-render it after a reconnect.
    pub fn pending_prompt(&self, ask_id: &str) -> Option<&AskPrompt> {
        self.pending.get(ask_id).map(|p| &p.prompt)
    }

    /// How many asks are blocked on the phone right now.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Submit one server-side ask. `config` is the phone's
    /// approvals config with auto-continue forced off by this
    /// method: a remote ask never proceeds unanswered.
    pub fn submit(
        &mut self,
        ask_id: &str,
        config: &ApprovalsConfig,
        book: &TierBook,
        standing: &StandingAnswers,
        request: &AskRequest,
        now_unix: i64,
    ) -> RelayOutcome {
        let forced = ApprovalsConfig {
            auto_continue: false,
            ..*config
        };
        match decide(&forced, book, standing, request, now_unix) {
            Verdict::Allow { .. } => RelayOutcome::Allowed,
            Verdict::Deny { reason, .. } => RelayOutcome::Denied { reason },
            Verdict::Ask { prompt } => {
                self.pending.insert(
                    ask_id.to_owned(),
                    Pending {
                        prompt: prompt.clone(),
                    },
                );
                RelayOutcome::Blocked {
                    ask_id: ask_id.to_owned(),
                    prompt,
                }
            }
        }
    }

    /// Record the phone's answer to a blocked ask. True
    /// approves the step, false refuses it. Returns the
    /// outcome the server-side step unblocks into, or None
    /// when no ask with this id is waiting (a late or stray
    /// answer changes nothing).
    pub fn phone_answer(&mut self, ask_id: &str, approved: bool) -> Option<RelayOutcome> {
        self.pending.remove(ask_id)?;
        self.answered.insert(ask_id.to_owned(), approved);
        Some(if approved {
            RelayOutcome::Allowed
        } else {
            RelayOutcome::Denied {
                reason: "The phone declined this step.".to_owned(),
            }
        })
    }

    /// The recorded phone answer for an ask, when one landed.
    pub fn phone_decision(&self, ask_id: &str) -> Option<Decision> {
        self.answered.get(ask_id).map(|approved| {
            if *approved {
                Decision::Allow
            } else {
                Decision::Deny
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_approvals::{ActionClass, AppRef, Rung};

    fn config(rung: Rung) -> ApprovalsConfig {
        ApprovalsConfig {
            rung,
            auto_continue: true,
            expiry_secs: 300,
        }
    }

    fn request(app: Option<AppRef>, class: ActionClass) -> AskRequest {
        AskRequest {
            tool: "tap".to_owned(),
            family: "hands".to_owned(),
            class,
            app,
            network_source: None,
            non_waivable: None,
            payload_hash: "h".to_owned(),
            recipient: String::new(),
        }
    }

    #[test]
    fn blocked_floor_refuses_at_every_rung() {
        let package = pa_approvals::floor::FLOOR_PACKAGES[0].to_owned();
        for rung in [
            Rung::ConfirmEverything,
            Rung::ConfirmRisky,
            Rung::FullAuto,
            Rung::FullAccess,
        ] {
            let mut relay = ApprovalRelay::new();
            let out = relay.submit(
                "a1",
                &config(rung),
                &TierBook::new(),
                &StandingAnswers::new(),
                &request(
                    Some(AppRef {
                        package: package.clone(),
                        category: None,
                    }),
                    ActionClass::WorldActing,
                ),
                1_000,
            );
            assert!(
                matches!(out, RelayOutcome::Denied { .. }),
                "rung {rung:?} must refuse the floor"
            );
            assert_eq!(relay.pending_count(), 0);
        }
    }

    #[test]
    fn ask_blocks_until_the_phone_answers() {
        let mut relay = ApprovalRelay::new();
        let out = relay.submit(
            "a1",
            &config(Rung::ConfirmEverything),
            &TierBook::new(),
            &StandingAnswers::new(),
            &request(None, ActionClass::ReadOnly),
            1_000,
        );
        assert!(matches!(out, RelayOutcome::Blocked { .. }));
        assert_eq!(relay.pending_count(), 1);
        // No server-side answer exists: a stray id does nothing.
        assert_eq!(relay.phone_answer("nope", true), None);
        assert_eq!(relay.pending_count(), 1);
        let out = relay.phone_answer("a1", false).expect("ask was waiting");
        assert!(matches!(out, RelayOutcome::Denied { .. }));
        assert_eq!(relay.pending_count(), 0);
        assert_eq!(relay.phone_decision("a1"), Some(Decision::Deny));
    }

    #[test]
    fn phone_approval_unblocks_the_step() {
        let mut relay = ApprovalRelay::new();
        let out = relay.submit(
            "a1",
            &config(Rung::ConfirmRisky),
            &TierBook::new(),
            &StandingAnswers::new(),
            &request(None, ActionClass::WorldActing),
            1_000,
        );
        assert!(matches!(out, RelayOutcome::Blocked { .. }));
        assert_eq!(relay.phone_answer("a1", true), Some(RelayOutcome::Allowed));
        assert_eq!(relay.phone_decision("a1"), Some(Decision::Allow));
    }
}

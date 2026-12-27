//! Approving a draft, through core/12-approvals only.
//!
//! There is no path from a draft to a send that skips
//! the ladder: this module is the only execution door
//! the drafts store has, and every call runs the
//! approvals `decide` function first, with the draft's
//! own tool, class, and payload fingerprint, at the
//! caller's rung, under the same BLOCKED floor.
//!
//! The flow mirrors a live run's ask:
//!
//! 1. `decide` runs. A Deny (the floor, a category
//!    block, or a standing deny) refuses the draft:
//!    nothing runs, the draft stays held.
//! 2. An Allow earned by the rung or a standing answer
//!    runs the preparing call at once.
//! 3. An Ask parks: the caller shows the prompt, and
//!    calls again with the user's decision. An allow
//!    decision is recorded as an approval record for
//!    the caller to append to the approval log, and
//!    only then does the preparing call run. A deny
//!    decision is recorded too, and nothing runs.
//!
//! The preparing call itself runs through a
//! [`DraftExecutor`]: the same tool or connector call
//! that prepared the draft, with the draft's (possibly
//! edited) arguments. An executor failure keeps the
//! draft and marks it stale with what failed, in
//! plain words.

use pa_approvals::{
    ActionClass, ApprovalRecord, ApprovalsConfig, AskPrompt, AskRequest, Decision, StandingAnswers,
    TierBook, Verdict,
};

use crate::record::{Draft, DraftKind};
use crate::store::DraftStore;

/// The action class a draft's tool carries, matching
/// the classes the live registries give those tools:
/// the chat draft tools are DraftIntent, the forge
/// write tools that send are WorldActing (a forge
/// prepare call, which sends nothing, is DraftIntent),
/// and any other held outward action is WorldActing.
pub fn class_for(draft: &Draft) -> ActionClass {
    match draft.kind {
        DraftKind::Email | DraftKind::Message => ActionClass::DraftIntent,
        DraftKind::ForgeWrite => {
            if draft.tool.contains("prepare_") {
                ActionClass::DraftIntent
            } else {
                ActionClass::WorldActing
            }
        }
        DraftKind::OutwardAction => ActionClass::WorldActing,
    }
}

/// Runs the preparing call for one draft. The text
/// back is the call's own result text; an `Err` is
/// the plain words reason it did not land (a stale
/// target included).
pub trait DraftExecutor {
    /// Run the draft's tool with the draft's arguments.
    fn execute(&mut self, draft: &Draft) -> Result<String, String>;
}

/// What approving a draft came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApproveOutcome {
    /// The ladder allowed it and the preparing call
    /// ran. Carries the call's result text.
    Executed {
        /// The preparing call's result text.
        result: String,
    },
    /// The ladder asked: the caller must show this
    /// prompt and call again with the user's decision.
    /// Nothing ran.
    NeedsAnswer {
        /// The prompt to render, verbatim.
        prompt: AskPrompt,
    },
    /// The ladder refused it (the floor, a category
    /// block, a standing deny) or the user answered
    /// deny at the ask. Nothing ran; the draft stays
    /// held.
    Refused {
        /// Why not, in plain words.
        reason: String,
    },
    /// The ladder allowed it but the preparing call
    /// failed, most often a stale target. The draft is
    /// kept, marked stale with what failed.
    Failed {
        /// What failed, in plain words.
        note: String,
    },
    /// The draft is not open (already executed or
    /// discarded, or not in the store). Nothing ran.
    Closed {
        /// Why not, in plain words.
        reason: String,
    },
}

/// The full report of one approve call: the outcome,
/// the approval record to append to the approval log
/// when the user gave a decision at an ask, and the
/// telemetry and diag events to emit (event names and
/// plain notes only, never draft content).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproveReport {
    /// What the approve came to.
    pub outcome: ApproveOutcome,
    /// The approval record for the approval log, when
    /// the user answered an ask in this call.
    pub record: Option<ApprovalRecord>,
    /// Event name and diag note pairs, in order.
    pub events: Vec<(String, String)>,
}

/// What beginning an approval came to, before any
/// execution runs. The shell uses this two-step shape
/// when the preparing call itself lives in the shell
/// (the chat tools run through the Java tool host):
/// begin, run the call, then finish with
/// [`finish_execution`]. The ladder decision happens
/// here and only here; finishing never re-decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeginOutcome {
    /// The ladder allowed it. The caller may run the
    /// preparing call now, then finish.
    Allowed,
    /// The ladder asked: show the prompt and begin
    /// again with the user's decision. Nothing may run.
    NeedsAnswer {
        /// The prompt to render, verbatim.
        prompt: AskPrompt,
    },
    /// The ladder refused it, or the user answered
    /// deny. Nothing may run; the draft stays held.
    Refused {
        /// Why not, in plain words.
        reason: String,
    },
    /// The draft is not open. Nothing may run.
    Closed {
        /// Why not, in plain words.
        reason: String,
    },
}

/// The report of beginning an approval: the outcome,
/// the approval record for the approval log when the
/// user gave a decision at an ask, and the events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeginReport {
    /// What beginning came to.
    pub outcome: BeginOutcome,
    /// The approval record for the approval log, when
    /// the user answered an ask in this call.
    pub record: Option<ApprovalRecord>,
    /// Event name and diag note pairs, in order.
    pub events: Vec<(String, String)>,
}

/// Run the ladder for one draft, without executing
/// anything. This is the first half of
/// [`approve_and_execute`], exposed so a caller whose
/// preparing call lives elsewhere (the shell's tool
/// host) can run that call between the decision and
/// the finish, with no second decision in between.
#[allow(clippy::too_many_arguments)]
pub fn begin_approval(
    store: &DraftStore,
    id: &str,
    config: &ApprovalsConfig,
    book: &TierBook,
    standing: &StandingAnswers,
    user_decision: Option<Decision>,
    now_unix: i64,
) -> BeginReport {
    let mut events: Vec<(String, String)> = Vec::new();
    let Some(draft) = store.get(id).cloned() else {
        return BeginReport {
            outcome: BeginOutcome::Closed {
                reason: "That draft is not in the store, so nothing ran.".to_owned(),
            },
            record: None,
            events,
        };
    };
    if !draft.status.is_open() {
        return BeginReport {
            outcome: BeginOutcome::Closed {
                reason: "That draft is already closed, so nothing ran.".to_owned(),
            },
            record: None,
            events,
        };
    }
    let (payload_hash, recipient) =
        pa_approvals::payload_fingerprint(&draft.tool, &draft.arguments);
    let request = AskRequest {
        tool: draft.tool.clone(),
        family: "drafts".to_owned(),
        class: class_for(&draft),
        app: None,
        network_source: None,
        non_waivable: None,
        payload_hash: payload_hash.clone(),
        recipient: recipient.clone(),
    };
    let verdict = pa_approvals::decide(config, book, standing, &request, now_unix);
    match verdict {
        Verdict::Deny { reason, .. } => {
            events.push((
                "draft_approve_refused".to_owned(),
                format!(
                    "drafts: approving {} was refused by the approvals ladder: {reason}",
                    draft.id
                ),
            ));
            BeginReport {
                outcome: BeginOutcome::Refused { reason },
                record: None,
                events,
            }
        }
        Verdict::Ask { prompt } => match user_decision {
            None => {
                events.push((
                    "draft_approve_asked".to_owned(),
                    format!(
                        "drafts: approving {} waits for the user's answer at the approvals ladder",
                        draft.id
                    ),
                ));
                BeginReport {
                    outcome: BeginOutcome::NeedsAnswer { prompt },
                    record: None,
                    events,
                }
            }
            Some(decision) => {
                let record = ApprovalRecord {
                    id: format!("draft-{}-{now_unix}", draft.id),
                    tool: draft.tool.clone(),
                    stage: 1,
                    payload_hash,
                    recipient,
                    decision,
                    rung: config.rung.as_u32(),
                    at_unix: now_unix,
                };
                if decision == Decision::Deny {
                    events.push((
                        "draft_approve_denied".to_owned(),
                        format!(
                            "drafts: the user denied approving {}; nothing ran and the draft stays held",
                            draft.id
                        ),
                    ));
                    return BeginReport {
                        outcome: BeginOutcome::Refused {
                            reason: "You said no to this draft, so nothing ran. The draft stays in the list.".to_owned(),
                        },
                        record: Some(record),
                        events,
                    };
                }
                events.push((
                    "draft_approve_allowed".to_owned(),
                    format!(
                        "drafts: the user allowed {}; the approval log carries the decision",
                        draft.id
                    ),
                ));
                BeginReport {
                    outcome: BeginOutcome::Allowed,
                    record: Some(record),
                    events,
                }
            }
        },
        Verdict::Allow { .. } => {
            events.push((
                "draft_approve_allowed".to_owned(),
                format!(
                    "drafts: the approvals ladder allowed {} at the current rung",
                    draft.id
                ),
            ));
            BeginReport {
                outcome: BeginOutcome::Allowed,
                record: None,
                events,
            }
        }
    }
}

/// Finish an approval the ladder already allowed:
/// record the preparing call's result on the draft.
/// An Ok result marks the draft executed; an Err
/// keeps the draft and marks it stale with what
/// failed. Returns the outcome and the events.
pub fn finish_execution(
    store: &mut DraftStore,
    id: &str,
    result: Result<String, String>,
    now_unix: i64,
) -> (ApproveOutcome, Vec<(String, String)>) {
    let mut events: Vec<(String, String)> = Vec::new();
    match result {
        Ok(text) => {
            let _ = store.mark_executed(id, now_unix);
            events.push((
                "draft_executed".to_owned(),
                format!("drafts: {id} executed through the approvals path"),
            ));
            (ApproveOutcome::Executed { result: text }, events)
        }
        Err(note) => {
            let _ = store.mark_stale(id, &note, now_unix);
            events.push((
                "draft_execute_failed".to_owned(),
                format!("drafts: executing {id} failed and the draft was kept: {note}"),
            ));
            (ApproveOutcome::Failed { note }, events)
        }
    }
}

/// Approve one draft and, when the ladder allows it,
/// execute it through `executor`. `user_decision` is
/// the user's answer when a prior call answered
/// `NeedsAnswer` and the caller showed the prompt;
/// pass `None` for a fresh approve tap.
#[allow(clippy::too_many_arguments)]
pub fn approve_and_execute(
    store: &mut DraftStore,
    id: &str,
    config: &ApprovalsConfig,
    book: &TierBook,
    standing: &StandingAnswers,
    user_decision: Option<Decision>,
    now_unix: i64,
    executor: &mut dyn DraftExecutor,
) -> ApproveReport {
    let begin = begin_approval(store, id, config, book, standing, user_decision, now_unix);
    let mut events = begin.events;
    let outcome = match begin.outcome {
        BeginOutcome::NeedsAnswer { prompt } => ApproveOutcome::NeedsAnswer { prompt },
        BeginOutcome::Refused { reason } => ApproveOutcome::Refused { reason },
        BeginOutcome::Closed { reason } => ApproveOutcome::Closed { reason },
        BeginOutcome::Allowed => {
            let draft = store.get(id).cloned().expect("draft checked by begin");
            let result = executor.execute(&draft);
            let (outcome, mut finish_events) = finish_execution(store, id, result, now_unix);
            events.append(&mut finish_events);
            outcome
        }
    };
    ApproveReport {
        outcome,
        record: begin.record,
        events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::HoldReason;
    use crate::store::DraftLimits;
    use pa_approvals::Rung;

    struct FakeExecutor {
        calls: Vec<(String, serde_json::Value)>,
        fail_with: Option<String>,
    }

    impl DraftExecutor for FakeExecutor {
        fn execute(&mut self, draft: &Draft) -> Result<String, String> {
            self.calls
                .push((draft.tool.clone(), draft.arguments.clone()));
            match &self.fail_with {
                Some(note) => Err(note.clone()),
                None => Ok("sent".to_owned()),
            }
        }
    }

    fn limits() -> DraftLimits {
        DraftLimits {
            max_open: 10,
            content_max_chars: 10_000,
        }
    }

    fn held_email() -> (DraftStore, String) {
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "draft_email",
                &serde_json::json!({"to": "a@example.com", "subject": "Hi", "body": "Body"}),
                HoldReason::Refused,
                "pal-1",
                "Default",
                "run-1",
                100,
                limits(),
            )
            .expect("hold");
        (store, id)
    }

    fn config(rung: Rung) -> ApprovalsConfig {
        ApprovalsConfig {
            rung,
            auto_continue: false,
            expiry_secs: 120,
        }
    }

    #[test]
    fn approve_at_an_asking_rung_parks_then_sends_with_the_decision() {
        // Rung 0 (confirm everything) asks for a DraftIntent.
        let (mut store, id) = held_email();
        let mut executor = FakeExecutor {
            calls: Vec::new(),
            fail_with: None,
        };
        let first = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(0)),
            &TierBook::default(),
            &StandingAnswers::default(),
            None,
            200,
            &mut executor,
        );
        assert!(
            matches!(first.outcome, ApproveOutcome::NeedsAnswer { .. }),
            "{:?}",
            first.outcome
        );
        assert!(executor.calls.is_empty(), "nothing runs before the answer");
        assert!(first.record.is_none());

        let second = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(0)),
            &TierBook::default(),
            &StandingAnswers::default(),
            Some(Decision::Allow),
            201,
            &mut executor,
        );
        assert_eq!(
            second.outcome,
            ApproveOutcome::Executed {
                result: "sent".to_owned()
            }
        );
        assert_eq!(executor.calls.len(), 1);
        assert_eq!(executor.calls[0].0, "draft_email");
        let record = second.record.expect("the decision is recorded");
        assert_eq!(record.decision, Decision::Allow);
        assert_eq!(record.tool, "draft_email");
        assert_eq!(record.recipient, "a@example.com");
        assert_eq!(
            store.get(&id).expect("draft").status,
            crate::record::DraftStatus::Executed
        );
    }

    #[test]
    fn deny_at_the_ask_runs_nothing_and_keeps_the_draft() {
        let (mut store, id) = held_email();
        let mut executor = FakeExecutor {
            calls: Vec::new(),
            fail_with: None,
        };
        let report = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(0)),
            &TierBook::default(),
            &StandingAnswers::default(),
            Some(Decision::Deny),
            200,
            &mut executor,
        );
        assert!(matches!(report.outcome, ApproveOutcome::Refused { .. }));
        assert!(executor.calls.is_empty());
        assert_eq!(report.record.expect("record").decision, Decision::Deny);
        assert_eq!(store.open_count(), 1);
    }

    #[test]
    fn edited_content_is_what_executes() {
        let (mut store, id) = held_email();
        store
            .edit(&id, "Edited body", None, limits())
            .expect("edit");
        let mut executor = FakeExecutor {
            calls: Vec::new(),
            fail_with: None,
        };
        // Rung 3 (full auto) allows a DraftIntent with
        // no ask: the ladder still decided it.
        let report = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(3)),
            &TierBook::default(),
            &StandingAnswers::default(),
            None,
            200,
            &mut executor,
        );
        assert!(
            matches!(report.outcome, ApproveOutcome::Executed { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(
            executor.calls[0].1["body"],
            serde_json::json!("Edited body")
        );
    }

    #[test]
    fn stale_target_keeps_the_draft_marked() {
        let (mut store, id) = held_email();
        let mut executor = FakeExecutor {
            calls: Vec::new(),
            fail_with: Some("The thread was closed before the send could run.".to_owned()),
        };
        let report = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(3)),
            &TierBook::default(),
            &StandingAnswers::default(),
            None,
            200,
            &mut executor,
        );
        assert!(matches!(report.outcome, ApproveOutcome::Failed { .. }));
        let draft = store.get(&id).expect("draft");
        assert_eq!(draft.status, crate::record::DraftStatus::Stale);
        assert!(draft.failure_note.contains("thread was closed"));
        assert_eq!(store.open_count(), 1);
    }

    #[test]
    fn forge_write_draft_runs_through_the_same_door() {
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "github_push_prepared",
                &serde_json::json!({"id": "prep-1"}),
                HoldReason::Expired,
                "pal-1",
                "Default",
                "run-9",
                100,
                limits(),
            )
            .expect("hold");
        let mut executor = FakeExecutor {
            calls: Vec::new(),
            fail_with: None,
        };
        // A WorldActing forge write asks at rung 1;
        // the fixture door answers allow.
        let first = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(1)),
            &TierBook::default(),
            &StandingAnswers::default(),
            None,
            200,
            &mut executor,
        );
        let second = match first.outcome {
            ApproveOutcome::NeedsAnswer { .. } => approve_and_execute(
                &mut store,
                &id,
                &config(Rung::from_u32(1)),
                &TierBook::default(),
                &StandingAnswers::default(),
                Some(Decision::Allow),
                201,
                &mut executor,
            ),
            other => panic!("expected an ask first, got {other:?}"),
        };
        assert!(matches!(second.outcome, ApproveOutcome::Executed { .. }));
        assert_eq!(executor.calls[0].0, "github_push_prepared");
        assert_eq!(executor.calls[0].1["id"], serde_json::json!("prep-1"));
    }

    #[test]
    fn discarded_draft_cannot_execute() {
        let (mut store, id) = held_email();
        store.discard(&id, 150).expect("discard");
        let mut executor = FakeExecutor {
            calls: Vec::new(),
            fail_with: None,
        };
        let report = approve_and_execute(
            &mut store,
            &id,
            &config(Rung::from_u32(3)),
            &TierBook::default(),
            &StandingAnswers::default(),
            None,
            200,
            &mut executor,
        );
        assert!(matches!(report.outcome, ApproveOutcome::Closed { .. }));
        assert!(executor.calls.is_empty());
    }
}

//! Pull-ins: how an outside Pro joins a crew (Phase 22
//! addendum two).
//!
//! A Pro in a crew may request that a named outside Pro
//! be pulled into the crew. The request names the Pro
//! and the reason. How it settles is the named setting
//! `crew_pull_in_mode` in core/01-config:
//!
//! - Ask (the default): the request is written into the
//!   crew thread as a request event and waits for
//!   David's tap. [`settle_pull_in`] with approval seats
//!   the Pro and writes a join event saying who joined
//!   and why; with refusal it writes the refusal into the
//!   thread too, so the crew sees the answer in the
//!   conversation instead of wondering.
//! - Auto: the named Pro joins at once, and the join is
//!   noted in the crew thread the same way, with the
//!   requesting Pro, the joined Pro, and the reason all
//!   in the note.
//!
//! Pull-ins are the Pros' road, not a limit on David: he
//! adds and removes members in the crew editor any time,
//! whatever the setting says, and that road does not pass
//! through here. Since 0.36.138 his @mention of an
//! outside Pro in a crew conversation also raises a
//! request through here, with David himself as the
//! requester (see [`DAVID_REQUESTER_ID`]); the settle
//! follows the mode setting exactly, ask included. A pull-in changes the crew record only;
//! it never opens, copies, or alters the Pro itself. A
//! seated Pro joins under the same crew rules from that
//! point, and its memory of the crew reaches from the
//! join event onward (see `crate::scope`).
//!
//! Pending requests are not a second store: they are
//! derived from the thread's recorded events. A request
//! event with no later join or refusal event for the
//! same target is still waiting. The thread is the
//! record, exactly as the spec writes it.
//!
//! Diagnostics and telemetry: every outcome carries
//! plain words notes for the diag channel, and the
//! caller fires the telemetry event named by
//! [`PullInOutcome::event_name`] (event names and counts
//! only, never the reason text or any thread content).

use pa_config::Settings;
use pa_pals::RosterEntry;

use crate::crew::{CrewEvent, CrewStore, CrewThreadLog};

/// Thread event kind for a pull-in request (ask mode,
/// waiting for David's tap).
pub const KIND_REQUEST: &str = "pull_in_request";

/// The requester id a pull-in raised by David himself
/// carries (0.36.138: his @mention of an outside Pro in
/// a crew conversation raises the request). David owns
/// the crew and is unbound by crew isolation, so his id
/// is a valid requester beside the members; the settle
/// still follows `crew_pull_in_mode` exactly, ask
/// waiting for his tap like any other request.
pub const DAVID_REQUESTER_ID: &str = "david";
/// Thread event kind for a recorded pull-in refusal.
pub const KIND_REFUSED: &str = "pull_in_refused";
/// Thread event kind for a Pro joining a crew. The join
/// point for the memory rule in `crate::scope`.
pub const KIND_JOIN: &str = "crew_join";

/// How pull-in requests settle, from the
/// `crew_pull_in_mode` setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PullInMode {
    /// Requests wait for David's tap. The default.
    Ask,
    /// The named Pro joins at once.
    Auto,
}

/// The mode in force for these settings. Only the exact
/// value "auto" seats a Pro without David's tap; "ask"
/// and any unknown stored value both read as Ask, so a
/// corrupt setting can never widen the road.
pub fn mode_of(settings: &Settings) -> PullInMode {
    if settings.crew_pull_in_mode == "auto" {
        PullInMode::Auto
    } else {
        PullInMode::Ask
    }
}

/// One pull-in request still waiting for David's tap,
/// rebuilt from the thread's recorded events.
#[derive(Debug, Clone, PartialEq)]
pub struct PullInRequest {
    /// The crew member who asked.
    pub requester_id: String,
    /// The outside Pro named in the request.
    pub target_id: String,
    /// The reason the requester gave.
    pub reason: String,
    /// The thread sequence of the request event.
    pub seq: u64,
    /// When the request was recorded, milliseconds.
    pub at_ms: i64,
}

/// The requests in a thread still waiting for a tap,
/// oldest first. A request stops waiting when a join
/// event seats its target or a refusal event answers it;
/// either event after the request closes it.
pub fn pending_requests(events: &[CrewEvent]) -> Vec<PullInRequest> {
    let mut pending: Vec<PullInRequest> = Vec::new();
    for event in events {
        match event.kind.as_str() {
            KIND_REQUEST => pending.push(PullInRequest {
                requester_id: event.actor_id.clone(),
                target_id: event.target_id.clone(),
                reason: event.reason.clone(),
                seq: event.seq,
                at_ms: event.at_ms,
            }),
            KIND_JOIN => pending.retain(|r| r.target_id != event.actor_id),
            KIND_REFUSED => pending.retain(|r| r.target_id != event.actor_id),
            _ => {}
        }
    }
    pending
}

/// What a pull-in call did. Every variant is a finished
/// state the caller can show and log; a validation refusal
/// records nothing anywhere.
#[derive(Debug, Clone, PartialEq)]
pub enum PullInOutcome {
    /// Auto mode: the target was seated and the join
    /// event recorded. Carries the stored join event; its
    /// `seq` is the new member's join point.
    Joined(CrewEvent),
    /// Ask mode: the request event was recorded and the
    /// request now waits for David's tap.
    Pending(PullInRequest),
    /// A settle call approved a waiting request: the Pro
    /// was seated and the join event recorded.
    Seated(CrewEvent),
    /// A settle call refused a waiting request: the
    /// refusal event was recorded in the thread.
    RefusalRecorded(CrewEvent),
    /// A settle call found no waiting request for the
    /// named target. Nothing was recorded.
    NoPending(String),
    /// The request or settle was refused in plain words
    /// before anything was recorded: an unknown crew, a
    /// requester outside the crew, a target that is not
    /// on the roster or already sits in the crew, a
    /// missing or over-cap reason, or the pending cap.
    Refused(String),
}

impl PullInOutcome {
    /// The telemetry event name for this outcome, fired
    /// by the caller through the Beacon pulse road. Names
    /// and counts only; no thread content ever rides a
    /// pulse.
    pub fn event_name(&self) -> &'static str {
        match self {
            PullInOutcome::Joined(_) => "crew_pull_in_joined",
            PullInOutcome::Pending(_) => "crew_pull_in_requested",
            PullInOutcome::Seated(_) => "crew_pull_in_approved",
            PullInOutcome::RefusalRecorded(_) => "crew_pull_in_refused",
            PullInOutcome::NoPending(_) => "crew_pull_in_no_pending",
            PullInOutcome::Refused(_) => "crew_pull_in_refused_request",
        }
    }
}

fn roster_name(roster: &[RosterEntry], pro_id: &str) -> String {
    if pro_id == DAVID_REQUESTER_ID {
        return "David".to_owned();
    }
    roster
        .iter()
        .find(|e| e.id == pro_id)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| pro_id.to_owned())
}

fn refused(notes: &mut Vec<String>, why: String) -> PullInOutcome {
    notes.push(format!("crew roster: pull-in refused: {why}"));
    PullInOutcome::Refused(why)
}

/// Seat `target_id` in the crew and record the join
/// event. Shared by the auto road and the approval road
/// so both write the same note shape: who joined, who
/// asked, and the reason.
#[allow(clippy::too_many_arguments)]
fn seat_and_record<S: CrewStore + CrewThreadLog>(
    store: &mut S,
    roster: &[RosterEntry],
    crew_id: &str,
    thread_id: &str,
    requester_id: &str,
    target_id: &str,
    reason: &str,
    at_ms: i64,
    notes: &mut Vec<String>,
) -> Option<CrewEvent> {
    let (crew, mut load_notes) = store.crew(crew_id);
    notes.append(&mut load_notes);
    let mut crew = crew?;
    if !crew.member_ids.iter().any(|id| id == target_id) {
        crew.member_ids.push(target_id.to_owned());
    }
    let (ok, mut save_notes) = store.save_crew(&crew);
    notes.append(&mut save_notes);
    if !ok {
        notes.push(format!(
            "crew roster: pull-in could not seat {target_id:?} in crew {crew_id:?}, the crew record did not save"
        ));
        return None;
    }
    let join = CrewEvent {
        seq: 0,
        kind: KIND_JOIN.to_owned(),
        actor_id: target_id.to_owned(),
        target_id: requester_id.to_owned(),
        text: format!(
            "{} joined the crew. {} asked for the pull-in: {}",
            roster_name(roster, target_id),
            roster_name(roster, requester_id),
            reason
        ),
        reason: reason.to_owned(),
        at_ms,
    };
    let (stored, mut append_notes) = store.append_event(thread_id, &join);
    notes.append(&mut append_notes);
    match stored {
        Some(event) => Some(event),
        None => {
            notes.push(format!(
                "crew roster: {target_id:?} was seated in crew {crew_id:?} but the join note did not land in thread {thread_id:?}"
            ));
            None
        }
    }
}

/// Raise a pull-in request: `requester_id`, a member of
/// the crew, asks that the outside Pro `target_id` join,
/// for `reason`. Under ask mode the request is recorded
/// in the thread and waits; under auto mode the target
/// is seated at once and the join noted. Every refusal
/// is plain words and records nothing.
#[allow(clippy::too_many_arguments)]
pub fn request_pull_in<S: CrewStore + CrewThreadLog>(
    store: &mut S,
    settings: &Settings,
    roster: &[RosterEntry],
    crew_id: &str,
    thread_id: &str,
    requester_id: &str,
    target_id: &str,
    reason: &str,
    at_ms: i64,
) -> (PullInOutcome, Vec<String>) {
    let mut notes = Vec::new();
    if !settings.crew_roster_enabled {
        return (
            refused(
                &mut notes,
                "the master Pro list is off (crew_roster_enabled), so no pull-in can be raised"
                    .to_owned(),
            ),
            notes,
        );
    }
    let (crew, mut load_notes) = store.crew(crew_id);
    notes.append(&mut load_notes);
    let Some(crew) = crew else {
        return (
            refused(&mut notes, format!("there is no crew with id {crew_id:?}")),
            notes,
        );
    };
    if requester_id != DAVID_REQUESTER_ID && !crew.is_member(requester_id) {
        return (
            refused(
                &mut notes,
                format!(
                    "{requester_id:?} is not a member of this crew, so it cannot ask for a pull-in"
                ),
            ),
            notes,
        );
    }
    if roster.iter().all(|e| e.id != target_id) {
        return (
            refused(
                &mut notes,
                format!(
                    "{target_id:?} is not on the master Pro list, so there is nobody to pull in"
                ),
            ),
            notes,
        );
    }
    if crew.is_member(target_id) {
        return (
            refused(
                &mut notes,
                format!(
                    "{} already sits in this crew, so there is nothing to pull in",
                    roster_name(roster, target_id)
                ),
            ),
            notes,
        );
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return (
            refused(
                &mut notes,
                "a pull-in request must name a reason".to_owned(),
            ),
            notes,
        );
    }
    if reason.chars().count() > settings.crew_pull_in_reason_max_chars as usize {
        return (
            refused(
                &mut notes,
                format!(
                    "the reason is longer than {} characters, so the request was not recorded",
                    settings.crew_pull_in_reason_max_chars
                ),
            ),
            notes,
        );
    }
    let (events, mut event_notes) = store.events(thread_id);
    notes.append(&mut event_notes);
    let pending = pending_requests(&events);
    if pending.iter().any(|r| r.target_id == target_id) {
        return (
            refused(
                &mut notes,
                format!(
                    "a pull-in for {} is already waiting for David's answer in this crew",
                    roster_name(roster, target_id)
                ),
            ),
            notes,
        );
    }
    if pending.len() >= settings.crew_pull_in_pending_max_per_crew as usize {
        return (
            refused(
                &mut notes,
                format!(
                    "this crew already has {} pull-in requests waiting, so no new one was recorded",
                    settings.crew_pull_in_pending_max_per_crew
                ),
            ),
            notes,
        );
    }
    match mode_of(settings) {
        PullInMode::Auto => {
            match seat_and_record(
                store,
                roster,
                crew_id,
                thread_id,
                requester_id,
                target_id,
                reason,
                at_ms,
                &mut notes,
            ) {
                Some(event) => (PullInOutcome::Joined(event), notes),
                None => (
                    refused(&mut notes, "the pull-in could not be completed".to_owned()),
                    notes,
                ),
            }
        }
        PullInMode::Ask => {
            let request = CrewEvent {
                seq: 0,
                kind: KIND_REQUEST.to_owned(),
                actor_id: requester_id.to_owned(),
                target_id: target_id.to_owned(),
                text: format!(
                    "{} asked to pull {} into the crew: {}",
                    roster_name(roster, requester_id),
                    roster_name(roster, target_id),
                    reason
                ),
                reason: reason.to_owned(),
                at_ms,
            };
            let (stored, mut append_notes) = store.append_event(thread_id, &request);
            notes.append(&mut append_notes);
            match stored {
                Some(event) => (
                    PullInOutcome::Pending(PullInRequest {
                        requester_id: event.actor_id.clone(),
                        target_id: event.target_id.clone(),
                        reason: event.reason.clone(),
                        seq: event.seq,
                        at_ms: event.at_ms,
                    }),
                    notes,
                ),
                None => (
                    refused(
                        &mut notes,
                        "the request could not be recorded in the crew thread".to_owned(),
                    ),
                    notes,
                ),
            }
        }
    }
}

/// Settle a waiting pull-in request: David's tap on the
/// request recorded in the thread. Approval seats the
/// Pro and records the join; refusal records the refusal
/// in the thread so the crew sees the answer. Settling a
/// target with no waiting request is a plain no-pending
/// answer and records nothing.
#[allow(clippy::too_many_arguments)]
pub fn settle_pull_in<S: CrewStore + CrewThreadLog>(
    store: &mut S,
    roster: &[RosterEntry],
    crew_id: &str,
    thread_id: &str,
    target_id: &str,
    approve: bool,
    at_ms: i64,
) -> (PullInOutcome, Vec<String>) {
    let mut notes = Vec::new();
    let (events, mut event_notes) = store.events(thread_id);
    notes.append(&mut event_notes);
    let pending = pending_requests(&events);
    let Some(request) = pending.iter().find(|r| r.target_id == target_id) else {
        let why = format!(
            "no pull-in for {} is waiting in this crew",
            roster_name(roster, target_id)
        );
        notes.push(format!("crew roster: settle found nothing waiting: {why}"));
        return (PullInOutcome::NoPending(why), notes);
    };
    if approve {
        match seat_and_record(
            store,
            roster,
            crew_id,
            thread_id,
            &request.requester_id,
            target_id,
            &request.reason,
            at_ms,
            &mut notes,
        ) {
            Some(event) => (PullInOutcome::Seated(event), notes),
            None => (
                refused(&mut notes, "the approval could not seat the Pro".to_owned()),
                notes,
            ),
        }
    } else {
        let refusal = CrewEvent {
            seq: 0,
            kind: KIND_REFUSED.to_owned(),
            actor_id: target_id.to_owned(),
            target_id: request.requester_id.clone(),
            text: format!(
                "{} was not pulled into the crew. {} had asked: {}",
                roster_name(roster, target_id),
                roster_name(roster, &request.requester_id),
                request.reason
            ),
            reason: request.reason.clone(),
            at_ms,
        };
        let (stored, mut append_notes) = store.append_event(thread_id, &refusal);
        notes.append(&mut append_notes);
        match stored {
            Some(event) => (PullInOutcome::RefusalRecorded(event), notes),
            None => (
                refused(
                    &mut notes,
                    "the refusal could not be recorded in the crew thread".to_owned(),
                ),
                notes,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::{CrewRecord, CrewStore, CrewThreadLog};
    use std::collections::HashMap;

    /// The in-memory seam store the pull-in tests run
    /// against. The production store is the crews core's
    /// store behind the app-core adapter (the landing
    /// join); the rules under test here speak only the
    /// seam traits, so this stand-in exercises the same
    /// surface.
    #[derive(Default)]
    struct TestStore {
        crews: HashMap<String, CrewRecord>,
        threads: HashMap<String, Vec<CrewEvent>>,
    }

    impl CrewStore for TestStore {
        fn crew(&self, crew_id: &str) -> (Option<CrewRecord>, Vec<String>) {
            (self.crews.get(crew_id).cloned(), Vec::new())
        }

        fn save_crew(&mut self, crew: &CrewRecord) -> (bool, Vec<String>) {
            self.crews.insert(crew.id.clone(), crew.clone());
            (true, Vec::new())
        }
    }

    impl CrewThreadLog for TestStore {
        fn events(&self, thread_id: &str) -> (Vec<CrewEvent>, Vec<String>) {
            (
                self.threads.get(thread_id).cloned().unwrap_or_default(),
                Vec::new(),
            )
        }

        fn append_event(
            &mut self,
            thread_id: &str,
            event: &CrewEvent,
        ) -> (Option<CrewEvent>, Vec<String>) {
            let log = self.threads.entry(thread_id.to_owned()).or_default();
            let mut stored = event.clone();
            stored.seq = log.len() as u64;
            log.push(stored.clone());
            (Some(stored), Vec::new())
        }
    }

    fn roster() -> Vec<RosterEntry> {
        ["rusty", "penny", "sarge"]
            .iter()
            .map(|id| RosterEntry {
                id: id.to_string(),
                name: id.to_string(),
                avatar: "spark".to_owned(),
                description: String::new(),
            })
            .collect()
    }

    fn seeded(_tag: &str) -> TestStore {
        let mut store = TestStore::default();
        let crew = CrewRecord {
            id: "c1".to_owned(),
            name: "Code Table".to_owned(),
            member_ids: vec!["rusty".to_owned(), "penny".to_owned()],
        };
        assert!(store.save_crew(&crew).0);
        store
    }

    fn ask_settings() -> Settings {
        Settings::default()
    }

    fn auto_settings() -> Settings {
        Settings {
            crew_pull_in_mode: "auto".to_owned(),
            ..Settings::default()
        }
    }

    #[test]
    fn mode_defaults_to_ask_and_unknown_values_read_as_ask() {
        assert_eq!(mode_of(&ask_settings()), PullInMode::Ask);
        assert_eq!(mode_of(&auto_settings()), PullInMode::Auto);
        let weird = Settings {
            crew_pull_in_mode: "sometimes".to_owned(),
            ..Settings::default()
        };
        assert_eq!(mode_of(&weird), PullInMode::Ask);
    }

    #[test]
    fn ask_mode_records_the_request_and_waits() {
        let mut store = seeded("ask");
        let (outcome, _) = request_pull_in(
            &mut store,
            &ask_settings(),
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            "We need a driver for the trip.",
            10,
        );
        let PullInOutcome::Pending(request) = outcome else {
            panic!("expected pending, got {outcome:?}");
        };
        assert_eq!(request.requester_id, "rusty");
        assert_eq!(request.target_id, "sarge");
        assert_eq!(request.seq, 0);
        // The crew record is untouched while the request waits.
        assert!(!store.crew("c1").0.expect("crew").is_member("sarge"));
        // The thread carries the request, with the reason.
        let events = store.events("t1").0;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, KIND_REQUEST);
        assert!(
            events[0].text.contains("asked to pull sarge"),
            "{}",
            events[0].text
        );
        assert_eq!(pending_requests(&events).len(), 1);
    }

    #[test]
    fn david_can_raise_a_request_by_mention() {
        // 0.36.138: David's @mention of an outside Pro
        // raises the request with David as the requester,
        // even though he is not a crew member. Ask mode
        // still waits for his tap, and the note names
        // him in plain words.
        let mut store = seeded("david-ask");
        let (outcome, _) = request_pull_in(
            &mut store,
            &ask_settings(),
            &roster(),
            "c1",
            "t1",
            DAVID_REQUESTER_ID,
            "sarge",
            "Mentioned by name in the crew conversation.",
            10,
        );
        let PullInOutcome::Pending(request) = outcome else {
            panic!("expected pending, got {outcome:?}");
        };
        assert_eq!(request.requester_id, DAVID_REQUESTER_ID);
        let events = store.events("t1").0;
        assert_eq!(events.len(), 1);
        assert!(
            events[0].text.contains("David asked to pull sarge"),
            "{}",
            events[0].text
        );
        // His tap seats Sarge, and the join note names
        // David as the one who asked.
        let (outcome, _) = settle_pull_in(&mut store, &roster(), "c1", "t1", "sarge", true, 20);
        let PullInOutcome::Seated(join) = outcome else {
            panic!("expected seated, got {outcome:?}");
        };
        assert!(join.text.contains("David asked"), "{}", join.text);
        assert!(store.crew("c1").0.expect("crew").is_member("sarge"));
    }

    #[test]
    fn approval_seats_the_pro_and_records_the_join() {
        let mut store = seeded("approve");
        let _ = request_pull_in(
            &mut store,
            &ask_settings(),
            &roster(),
            "c1",
            "t1",
            "penny",
            "sarge",
            "For the heavy lifting.",
            10,
        );
        let (outcome, _) = settle_pull_in(&mut store, &roster(), "c1", "t1", "sarge", true, 20);
        let PullInOutcome::Seated(join) = outcome else {
            panic!("expected seated, got {outcome:?}");
        };
        assert_eq!(join.kind, KIND_JOIN);
        assert_eq!(join.seq, 1);
        assert_eq!(join.actor_id, "sarge");
        assert!(join.text.contains("joined the crew"), "{}", join.text);
        assert!(
            join.text.contains("For the heavy lifting."),
            "{}",
            join.text
        );
        assert!(store.crew("c1").0.expect("crew").is_member("sarge"));
        assert!(pending_requests(&store.events("t1").0).is_empty());
    }

    #[test]
    fn refusal_is_recorded_in_the_thread_and_seats_nobody() {
        let mut store = seeded("refuse");
        let _ = request_pull_in(
            &mut store,
            &ask_settings(),
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            "Extra hands.",
            10,
        );
        let (outcome, _) = settle_pull_in(&mut store, &roster(), "c1", "t1", "sarge", false, 20);
        let PullInOutcome::RefusalRecorded(event) = outcome else {
            panic!("expected refusal recorded, got {outcome:?}");
        };
        assert_eq!(event.kind, KIND_REFUSED);
        assert!(
            event.text.contains("was not pulled into the crew"),
            "{}",
            event.text
        );
        assert!(!store.crew("c1").0.expect("crew").is_member("sarge"));
        assert!(pending_requests(&store.events("t1").0).is_empty());
        // A refused target can be asked for again.
        let (again, _) = request_pull_in(
            &mut store,
            &ask_settings(),
            &roster(),
            "c1",
            "t1",
            "penny",
            "sarge",
            "Trying again with a better reason.",
            30,
        );
        assert!(matches!(again, PullInOutcome::Pending(_)), "{again:?}");
    }

    #[test]
    fn auto_mode_joins_at_once_and_notes_the_join() {
        let mut store = seeded("auto");
        let (outcome, _) = request_pull_in(
            &mut store,
            &auto_settings(),
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            "Needed now.",
            10,
        );
        let PullInOutcome::Joined(join) = outcome else {
            panic!("expected joined, got {outcome:?}");
        };
        assert_eq!(join.seq, 0);
        assert!(store.crew("c1").0.expect("crew").is_member("sarge"));
        let events = store.events("t1").0;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, KIND_JOIN);
    }

    #[test]
    fn settle_without_a_waiting_request_answers_plainly() {
        let mut store = seeded("nopending");
        let (outcome, _) = settle_pull_in(&mut store, &roster(), "c1", "t1", "sarge", true, 10);
        assert!(
            matches!(outcome, PullInOutcome::NoPending(_)),
            "{outcome:?}"
        );
        assert!(store.events("t1").0.is_empty());
    }

    #[test]
    fn invalid_requests_refuse_and_record_nothing() {
        let mut store = seeded("invalid");
        let settings = ask_settings();
        let cases: Vec<(&str, &str, &str, &str)> = vec![
            // (requester, target, reason, label)
            ("sarge", "penny", "x", "requester outside the crew"),
            ("rusty", "ghost", "x", "target not on the roster"),
            ("rusty", "penny", "x", "target already in the crew"),
            ("rusty", "sarge", "  ", "blank reason"),
            ("rusty", "sarge", "", "empty reason"),
        ];
        for (requester, target, reason, label) in cases {
            let (outcome, _) = request_pull_in(
                &mut store,
                &settings,
                &roster(),
                "c1",
                "t1",
                requester,
                target,
                reason,
                10,
            );
            assert!(
                matches!(outcome, PullInOutcome::Refused(_)),
                "{label}: {outcome:?}"
            );
        }
        let long = "r".repeat(501);
        let (outcome, _) = request_pull_in(
            &mut store,
            &settings,
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            &long,
            10,
        );
        assert!(matches!(outcome, PullInOutcome::Refused(_)), "{outcome:?}");
        let (outcome, _) = request_pull_in(
            &mut store,
            &settings,
            &roster(),
            "no-such-crew",
            "t1",
            "rusty",
            "sarge",
            "x",
            10,
        );
        assert!(matches!(outcome, PullInOutcome::Refused(_)), "{outcome:?}");
        assert!(store.events("t1").0.is_empty());
        assert_eq!(store.crew("c1").0.expect("crew").member_ids.len(), 2);
    }

    #[test]
    fn duplicate_and_over_cap_requests_refuse() {
        let mut store = seeded("caps");
        let settings = Settings {
            crew_pull_in_pending_max_per_crew: 1,
            ..Settings::default()
        };
        let (first, _) = request_pull_in(
            &mut store,
            &settings,
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            "First.",
            10,
        );
        assert!(matches!(first, PullInOutcome::Pending(_)));
        let (dup, _) = request_pull_in(
            &mut store,
            &settings,
            &roster(),
            "c1",
            "t1",
            "penny",
            "sarge",
            "Duplicate.",
            11,
        );
        assert!(matches!(dup, PullInOutcome::Refused(_)), "{dup:?}");
        // The pending cap is 1 and one is waiting, so even a
        // fresh target refuses. (The roster has only sarge
        // outside; use a second crew thread target by way of
        // a bigger roster.)
        let mut big_roster = roster();
        big_roster.push(RosterEntry {
            id: "extra".to_owned(),
            name: "extra".to_owned(),
            avatar: "spark".to_owned(),
            description: String::new(),
        });
        let (capped, _) = request_pull_in(
            &mut store,
            &settings,
            &big_roster,
            "c1",
            "t1",
            "rusty",
            "extra",
            "Over the cap.",
            12,
        );
        assert!(matches!(capped, PullInOutcome::Refused(_)), "{capped:?}");
        assert_eq!(store.events("t1").0.len(), 1);
    }

    #[test]
    fn roster_switch_off_refuses_requests() {
        let mut store = seeded("off");
        let settings = Settings {
            crew_roster_enabled: false,
            ..Settings::default()
        };
        let (outcome, _) = request_pull_in(
            &mut store,
            &settings,
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            "x",
            10,
        );
        assert!(matches!(outcome, PullInOutcome::Refused(_)), "{outcome:?}");
        assert!(store.events("t1").0.is_empty());
    }
}

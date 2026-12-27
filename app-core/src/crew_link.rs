//! The crew seam adapter (Phase 22 landing join,
//! 0.36.56): pa-crew-roster's `CrewStore` and
//! `CrewThreadLog` traits implemented over the crews
//! core's real stores, so the pull-in machinery runs
//! against the records the crew surface itself uses.
//!
//! - Crews ride pa-crews' store file (`crews.json`
//!   beside `pals.json`): a seam read maps a `Crew` to
//!   the trimmed `CrewRecord` (id, name, member ids),
//!   and a seam write upserts one crew into the full
//!   state, preserving its join records and creation
//!   stamp. A member the write seats for the first time
//!   gains a join record with source "pull_in" and the
//!   seating time, which is the join point the crews
//!   core's memory rule reads. Writes go through
//!   pa-crews' validated save, so a record the crew
//!   rules reject (too few or too many members, an
//!   over-long name) is refused here with its reason,
//!   never written.
//! - Thread events ride the real thread store
//!   (`crate::threads`, one JSON file per thread under
//!   the files dir's `threads` folder). A pull-in event
//!   is a note message in the crew thread: role "system"
//!   (the crew surface renders it as a plain line with
//!   no speaker label), the event kind under `kind`, the
//!   actor Pro under `speaker`, the second Pro under
//!   `targetId`, the reason under `reason`, and the text
//!   and time in the ordinary `text` and `tsMs` fields.
//!   An event's `seq` is its position among the thread's
//!   event messages, assigned at append time; crew talk
//!   messages carry no `kind` and never enter the event
//!   numbering. The shell's ChatStore round-trips the
//!   three event fields, so a Java-side thread save
//!   keeps the record whole.
//!
//! Diagnostics: every refusal and store problem is a
//! plain words note returned beside the result, and the
//! JNI wire logs each note through the app diag channel.
//! Telemetry: none here; the pull-in outcomes name their
//! own Beacon pulse events in pa-crew-roster.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use pa_crew_roster::{
    CrewEvent, CrewRecord, CrewStore, CrewThreadLog, KIND_JOIN, KIND_REFUSED, KIND_REQUEST,
};

/// The pull-in event kinds a thread message may carry.
const EVENT_KINDS: [&str; 3] = [KIND_REQUEST, KIND_REFUSED, KIND_JOIN];

/// The seam store over the crews core's stores. One
/// value is built per JNI call from the loaded settings,
/// the same discipline as `crate::crews_jni`.
pub struct CrewLinkStore {
    /// The pa-crews store file (`crews.json`).
    crews_path: PathBuf,
    /// The thread store root (the `threads` folder).
    threads_root: PathBuf,
    /// The crew limits from the named settings.
    limits: pa_crews::Limits,
    /// The crew store cap from the named settings.
    max_crews: usize,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl CrewLinkStore {
    /// Build the adapter from the store locations and
    /// the crew limits in force.
    pub fn new(
        crews_path: PathBuf,
        threads_root: PathBuf,
        limits: pa_crews::Limits,
        max_crews: usize,
    ) -> CrewLinkStore {
        CrewLinkStore {
            crews_path,
            threads_root,
            limits,
            max_crews,
        }
    }

    /// Every stored crew, with the load notes.
    fn load_crews(&self) -> (Vec<pa_crews::Crew>, Vec<String>) {
        let loaded = pa_crews::load(&self.crews_path, self.limits);
        (loaded.crews, loaded.notes)
    }

    /// The thread record for `thread_id` as a JSON
    /// object, or `None` when the thread is missing or
    /// unreadable.
    fn load_thread(&self, thread_id: &str) -> Option<Value> {
        let text = crate::threads::load(&self.threads_root, thread_id);
        if text.is_empty() {
            return None;
        }
        let value: Value = serde_json::from_str(&text).ok()?;
        value.is_object().then_some(value)
    }

    /// The event messages inside one thread record, in
    /// append order, as seam events with their sequence
    /// numbers assigned by position.
    fn events_of(thread: &Value) -> Vec<CrewEvent> {
        let mut events = Vec::new();
        let Some(messages) = thread.get("messages").and_then(Value::as_array) else {
            return events;
        };
        for message in messages {
            let kind = message.get("kind").and_then(Value::as_str).unwrap_or("");
            if !EVENT_KINDS.contains(&kind) {
                continue;
            }
            let text = |key: &str| {
                message
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            // The actor rides `speaker` (the crew thread's
            // own field); `actorId` is read as a fallback
            // for records written by another road.
            let actor = {
                let speaker = text("speaker");
                if speaker.is_empty() {
                    text("actorId")
                } else {
                    speaker
                }
            };
            events.push(CrewEvent {
                seq: events.len() as u64,
                kind: kind.to_owned(),
                actor_id: actor,
                target_id: text("targetId"),
                text: text("text"),
                reason: text("reason"),
                at_ms: message.get("tsMs").and_then(Value::as_i64).unwrap_or(0),
            });
        }
        events
    }
}

impl CrewStore for CrewLinkStore {
    fn crew(&self, crew_id: &str) -> (Option<CrewRecord>, Vec<String>) {
        let (crews, notes) = self.load_crews();
        let found = crews.iter().find(|c| c.id == crew_id).map(|c| CrewRecord {
            id: c.id.clone(),
            name: c.name.clone(),
            member_ids: c.member_ids.clone(),
        });
        (found, notes)
    }

    fn save_crew(&mut self, crew: &CrewRecord) -> (bool, Vec<String>) {
        let (mut crews, mut notes) = self.load_crews();
        let now = now_ms();
        match crews.iter().position(|c| c.id == crew.id) {
            Some(index) => {
                let existing = crews[index].clone();
                let mut updated = existing.clone();
                updated.name = crew.name.clone();
                updated.member_ids = crew.member_ids.clone();
                // A member seated by this write who was
                // not at the table before gains the
                // pull-in join record; a member already
                // recorded keeps its record untouched.
                for member in &crew.member_ids {
                    if updated.joins.iter().any(|j| &j.pro_id == member) {
                        continue;
                    }
                    let (joined_ms, source) = if existing.member_ids.contains(member) {
                        (existing.created_ms, "editor")
                    } else {
                        (now, "pull_in")
                    };
                    updated.joins.push(pa_crews::Join {
                        pro_id: member.clone(),
                        joined_ms,
                        source: source.to_owned(),
                    });
                }
                updated.updated_ms = now;
                crews[index] = updated;
            }
            None => {
                crews.push(pa_crews::Crew {
                    id: crew.id.clone(),
                    name: crew.name.clone(),
                    member_ids: crew.member_ids.clone(),
                    joins: crew
                        .member_ids
                        .iter()
                        .map(|member| pa_crews::Join {
                            pro_id: member.clone(),
                            joined_ms: 0,
                            source: "editor".to_owned(),
                        })
                        .collect(),
                    created_ms: now,
                    updated_ms: now,
                });
            }
        }
        let state = json!({
            "crews": crews.iter().map(pa_crews::Crew::to_json).collect::<Vec<_>>(),
        })
        .to_string();
        let (ok, mut save_notes) =
            pa_crews::save(&self.crews_path, &state, self.limits, self.max_crews);
        notes.append(&mut save_notes);
        if !ok {
            return (false, notes);
        }
        // The validated save may have dropped this crew
        // (its own rules refuse it); the write counts
        // only when the record reads back whole.
        let (check, _check_notes) = self.load_crews();
        let landed = check
            .iter()
            .find(|c| c.id == crew.id)
            .map(|c| c.member_ids == crew.member_ids && c.name == crew.name)
            .unwrap_or(false);
        if !landed {
            notes.push(format!(
                "crew roster: the crew {:?} did not survive the crew store's own rules, so the save counts as refused",
                crew.id
            ));
        }
        (landed, notes)
    }
}

impl CrewThreadLog for CrewLinkStore {
    fn events(&self, thread_id: &str) -> (Vec<CrewEvent>, Vec<String>) {
        match self.load_thread(thread_id) {
            Some(thread) => (CrewLinkStore::events_of(&thread), Vec::new()),
            None => (Vec::new(), Vec::new()),
        }
    }

    fn append_event(
        &mut self,
        thread_id: &str,
        event: &CrewEvent,
    ) -> (Option<CrewEvent>, Vec<String>) {
        let mut thread = match self.load_thread(thread_id) {
            Some(thread) => thread,
            None => json!({
                "id": thread_id,
                "title": "",
                "createdMs": event.at_ms,
                "updatedMs": event.at_ms,
                "messages": [],
            }),
        };
        let seq = CrewLinkStore::events_of(&thread).len() as u64;
        let note = json!({
            "role": "system",
            "kind": event.kind,
            "text": event.text,
            "tsMs": event.at_ms,
            "speaker": event.actor_id,
            "targetId": event.target_id,
            "reason": event.reason,
        });
        let Some(messages) = thread.get_mut("messages").and_then(Value::as_array_mut) else {
            return (
                None,
                vec![format!(
                    "crew roster: thread {thread_id:?} carries no message list, so the event was not recorded"
                )],
            );
        };
        messages.push(note);
        if event.at_ms > thread.get("updatedMs").and_then(Value::as_i64).unwrap_or(0) {
            thread["updatedMs"] = json!(event.at_ms);
        }
        if !crate::threads::save(&self.threads_root, &thread.to_string()) {
            return (
                None,
                vec![format!(
                    "crew roster: the event for thread {thread_id:?} did not save"
                )],
            );
        }
        let mut stored = event.clone();
        stored.seq = seq;
        (Some(stored), Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_crew_roster::{
        pending_requests, recall_floor, request_pull_in, settle_pull_in, PullInOutcome,
    };
    use pa_pals::RosterEntry;

    fn temp_root(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pa-crew-link-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn store_at(root: &PathBuf) -> CrewLinkStore {
        CrewLinkStore::new(
            root.join("crews.json"),
            root.join("threads"),
            pa_crews::Limits::default(),
            32,
        )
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

    fn seed_crew(root: &PathBuf) {
        let state = json!({
            "crews": [{
                "id": "c1", "name": "Code Table",
                "memberIds": ["rusty", "penny"],
                "joins": [
                    {"proId": "rusty", "joinedMs": 0, "source": "editor"},
                    {"proId": "penny", "joinedMs": 0, "source": "editor"},
                ],
                "createdMs": 100, "updatedMs": 100,
            }],
        })
        .to_string();
        let (ok, notes) = pa_crews::save(
            &root.join("crews.json"),
            &state,
            pa_crews::Limits::default(),
            32,
        );
        assert!(ok, "seed notes: {notes:?}");
        // One crew thread with a line of David talk in it.
        let thread = json!({
            "id": "t1", "title": "Code Table", "kind": "crew", "crewId": "c1",
            "createdMs": 100, "updatedMs": 110,
            "messages": [
                {"role": "user", "text": "Morning, table.", "tsMs": 110, "speaker": "david"},
            ],
        })
        .to_string();
        assert!(crate::threads::save(&root.join("threads"), &thread));
    }

    #[test]
    fn crew_reads_and_writes_ride_the_real_crew_store() {
        let root = temp_root("crews");
        let mut store = store_at(&root);
        let crew = CrewRecord {
            id: "c9".to_owned(),
            name: "New Table".to_owned(),
            member_ids: vec!["rusty".to_owned(), "penny".to_owned()],
        };
        let (ok, notes) = store.save_crew(&crew);
        assert!(ok, "save notes: {notes:?}");
        let (read, _) = store.crew("c9");
        assert_eq!(read, Some(crew));
        // The record is a real pa-crews record on disk.
        let loaded = pa_crews::load(&root.join("crews.json"), pa_crews::Limits::default());
        assert_eq!(loaded.crews.len(), 1);
        assert_eq!(loaded.crews[0].joins.len(), 2);
        // A thin crew is refused by the crew rules, in
        // plain words, and never lands.
        let thin = CrewRecord {
            id: "c10".to_owned(),
            name: "Thin".to_owned(),
            member_ids: vec!["rusty".to_owned()],
        };
        let (ok, notes) = store.save_crew(&thin);
        assert!(!ok);
        assert!(notes.iter().any(|n| n.contains("minimum of 2")));
        assert_eq!(store.crew("c10").0, None);
    }

    #[test]
    fn pull_in_flow_runs_end_to_end_on_the_landed_stores() {
        let root = temp_root("flow");
        seed_crew(&root);
        let mut store = store_at(&root);
        let settings = pa_config::Settings::default();
        assert_eq!(settings.crew_pull_in_mode, "ask");
        let (outcome, notes) = request_pull_in(
            &mut store,
            &settings,
            &roster(),
            "c1",
            "t1",
            "rusty",
            "sarge",
            "We need a driver.",
            200,
        );
        assert!(
            matches!(outcome, PullInOutcome::Pending(_)),
            "outcome {outcome:?}, notes {notes:?}"
        );
        // The request is a note message in the real
        // thread; the talk message is not an event.
        let (events, _) = store.events("t1");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, KIND_REQUEST);
        assert_eq!(pending_requests(&events).len(), 1);
        // David's tap seats Sarge.
        let (outcome, _) = settle_pull_in(&mut store, &roster(), "c1", "t1", "sarge", true, 300);
        let PullInOutcome::Seated(join) = outcome else {
            panic!("expected seated, got {outcome:?}");
        };
        assert_eq!(join.seq, 1);
        // Membership landed on the real crew record, with
        // a pull_in join record the memory rule reads.
        let loaded = pa_crews::load(&root.join("crews.json"), pa_crews::Limits::default());
        let crew = &loaded.crews[0];
        assert!(crew.is_member("sarge"));
        let join_record = crew
            .joins
            .iter()
            .find(|j| j.pro_id == "sarge")
            .expect("join record");
        assert_eq!(join_record.source, "pull_in");
        assert!(join_record.joined_ms > 0);
        // The join point: Sarge's recall floor is the
        // join event; a founding member reaches from 0.
        let (crew_record, _) = store.crew("c1");
        let crew_record = crew_record.expect("crew record");
        let (events, _) = store.events("t1");
        assert_eq!(recall_floor(&crew_record, &events, "sarge"), Some(1));
        assert_eq!(recall_floor(&crew_record, &events, "rusty"), Some(0));
        // A fresh adapter over the same files reads the
        // same record back (the relaunch shape).
        let fresh = store_at(&root);
        let (events, _) = fresh.events("t1");
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].kind, KIND_JOIN);
    }
}

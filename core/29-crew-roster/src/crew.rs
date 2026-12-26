//! The crew seam: the crew record and crew thread shapes
//! the pull-in machinery runs against (Phase 22 addendum
//! two).
//!
//! The crews core (Phase 22 Steps 2 and 3, release
//! 0.36.55) owns the real crew store and the real crew
//! thread store. That release is on its own branch and is
//! not in this tree, so this module defines the seam as
//! data shapes plus two small traits, and the pull-in
//! module is written against the traits only. At landing,
//! the landing finisher implements these traits over the
//! crews core's store and thread types and the pull-in
//! module runs unchanged: that implementation is the one
//! join point between the two releases, named in
//! docs/DRIFT-0.36.56.md.
//!
//! The shapes here carry only what pull-ins and the
//! join-point memory rule need:
//!
//! - A crew record: its id, its name, and its member Pro
//!   ids in listed order (the Step 2 record, trimmed to
//!   the fields this release reads).
//! - A crew thread event: one recorded line in a crew
//!   thread, in append order. Pull-ins record three kinds
//!   (see `crate::pullin`); crew talk itself records under
//!   the crews core's own kinds. Every event carries a
//!   sequence number assigned by the thread store in
//!   append order, starting at 0. The sequence is what the
//!   join-point memory rule counts from, so a pulled-in
//!   Pro's view of the thread is "events at or after my
//!   join event", never a timestamp guess.
//!
//! Diagnostics: the traits return plain words notes for
//! every refusal and store problem; nothing here panics
//! on bad data, and a corrupt store reads as empty plus a
//! note, the house discipline.

use serde_json::{json, Value};

/// One crew, as the pull-in machinery sees it: the Step 2
/// crew record trimmed to id, name, and members in listed
/// order. Membership edits change this record only; they
/// never open, copy, or alter a Pro.
#[derive(Debug, Clone, PartialEq)]
pub struct CrewRecord {
    /// Stable crew id.
    pub id: String,
    /// Crew display name.
    pub name: String,
    /// Member Pro ids, in the crew's listed order.
    pub member_ids: Vec<String>,
}

impl CrewRecord {
    /// True when `pro_id` sits at this crew's table.
    pub fn is_member(&self, pro_id: &str) -> bool {
        self.member_ids.iter().any(|id| id == pro_id)
    }

    /// This record in its JSON shape: `{"id", "name",
    /// "members"}`.
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "members": self.member_ids,
        })
    }

    /// Parse one crew record from its JSON shape. `None`
    /// when the value is not an object with a readable id;
    /// a missing name reads as empty and a missing member
    /// list as no members, the lenient store discipline.
    pub fn from_json(value: &Value) -> Option<CrewRecord> {
        let obj = value.as_object()?;
        let id = obj.get("id").and_then(Value::as_str)?.to_owned();
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let member_ids = obj
            .get("members")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Some(CrewRecord {
            id,
            name,
            member_ids,
        })
    }
}

/// One recorded line in a crew thread, in append order.
///
/// `seq` is assigned by the thread store when the event
/// is appended, counting from 0 per thread, and never
/// changes afterwards. `kind` is the event kind: the
/// pull-in kinds are named in `crate::pullin`; crew talk
/// rides the crews core's own kinds and this module does
/// not interpret them. `actor_id` is the Pro the event is
/// about or by (the requester on a request, the joined
/// Pro on a join); `target_id` is the second Pro where
/// the kind has one (the requested Pro on a request, the
/// requester on a join or refusal), empty otherwise.
/// `text` is the plain words line the thread shows.
#[derive(Debug, Clone, PartialEq)]
pub struct CrewEvent {
    /// Append order position in the thread, from 0.
    pub seq: u64,
    /// Event kind, for example `pull_in_request`.
    pub kind: String,
    /// The Pro the event is by or about.
    pub actor_id: String,
    /// The second Pro the event names, or empty.
    pub target_id: String,
    /// The plain words line recorded in the thread.
    pub text: String,
    /// The reason carried by a pull-in request (and echoed
    /// on its join or refusal), empty for other kinds. It
    /// rides as its own field, not folded into `text`, so
    /// the pending request scan can rebuild the request
    /// exactly as it was made.
    pub reason: String,
    /// When the event was recorded, milliseconds; 0 when
    /// the caller names none. Ordering never rides this;
    /// `seq` is the order.
    pub at_ms: i64,
}

impl CrewEvent {
    /// This event in its JSON shape.
    pub fn to_json(&self) -> Value {
        json!({
            "seq": self.seq,
            "kind": self.kind,
            "actorId": self.actor_id,
            "targetId": self.target_id,
            "text": self.text,
            "reason": self.reason,
            "atMs": self.at_ms,
        })
    }

    /// Parse one event from its JSON shape. `None` when
    /// the value is not an object.
    pub fn from_json(value: &Value) -> Option<CrewEvent> {
        let obj = value.as_object()?;
        let text = |key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        Some(CrewEvent {
            seq: obj.get("seq").and_then(Value::as_u64).unwrap_or(0),
            kind: text("kind"),
            actor_id: text("actorId"),
            target_id: text("targetId"),
            text: text("text"),
            reason: text("reason"),
            at_ms: obj.get("atMs").and_then(Value::as_i64).unwrap_or(0),
        })
    }
}

/// The crew store half of the seam: read one crew, write
/// one crew back. The crews core's store implements this
/// at landing; `crate::json_store::JsonCrewStore`
/// implements it on this branch so the pull-in machinery
/// is provable end to end at the store level here.
///
/// Every method returns plain words notes beside its
/// result; an empty notes vector is a clean run.
pub trait CrewStore {
    /// The crew with this id, or `None` when no crew
    /// carries it.
    fn crew(&self, crew_id: &str) -> (Option<CrewRecord>, Vec<String>);

    /// Persist this crew record, replacing any record
    /// with the same id. True when the write landed.
    fn save_crew(&mut self, crew: &CrewRecord) -> (bool, Vec<String>);
}

/// The crew thread half of the seam: the recorded events
/// of one crew thread, in append order, and the append
/// that records a new one. The crews core's thread store
/// implements this at landing over its speaker-carrying
/// message records (a pull-in event rides as a thread
/// note message under the kind names in
/// `crate::pullin`); `crate::json_store::JsonCrewStore`
/// implements it on this branch.
///
/// Appending assigns the event's `seq` (the count of
/// events already in the thread) and returns the stored
/// event, so the caller learns the join point it just
/// wrote.
pub trait CrewThreadLog {
    /// Every event recorded in this thread, oldest first.
    fn events(&self, thread_id: &str) -> (Vec<CrewEvent>, Vec<String>);

    /// Record one event at the end of this thread. The
    /// stored event (with its assigned `seq`) comes back,
    /// or `None` when the write did not land.
    fn append_event(
        &mut self,
        thread_id: &str,
        event: &CrewEvent,
    ) -> (Option<CrewEvent>, Vec<String>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crew_record_round_trips_and_answers_membership() {
        let crew = CrewRecord {
            id: "crew1".to_owned(),
            name: "Code Table".to_owned(),
            member_ids: vec!["rusty".to_owned(), "penny".to_owned()],
        };
        let parsed = CrewRecord::from_json(&crew.to_json()).expect("record parses");
        assert_eq!(parsed, crew);
        assert!(crew.is_member("penny"));
        assert!(!crew.is_member("sarge"));
    }

    #[test]
    fn crew_record_leniency_and_refusal() {
        assert!(CrewRecord::from_json(&json!({"name": "No id"})).is_none());
        assert!(CrewRecord::from_json(&json!("junk")).is_none());
        let bare = CrewRecord::from_json(&json!({"id": "c"})).expect("bare parses");
        assert_eq!(bare.name, "");
        assert!(bare.member_ids.is_empty());
    }

    #[test]
    fn event_round_trips() {
        let event = CrewEvent {
            seq: 7,
            kind: "crew_join".to_owned(),
            actor_id: "sarge".to_owned(),
            target_id: "rusty".to_owned(),
            text: "Sarge joined the crew.".to_owned(),
            reason: "The table needs a driver.".to_owned(),
            at_ms: 123,
        };
        let parsed = CrewEvent::from_json(&event.to_json()).expect("event parses");
        assert_eq!(parsed, event);
        assert!(CrewEvent::from_json(&json!(3)).is_none());
    }
}

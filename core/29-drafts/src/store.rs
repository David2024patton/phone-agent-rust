//! The drafts store: every held draft in one JSON
//! file the caller roots under the app files dir.
//!
//! ```json
//! {"next_number": 3, "drafts": [Draft]}
//! ```
//!
//! The store pattern follows core/12-approvals: a
//! missing or corrupt file reads as empty plus plain
//! words notes, saves write a temp file and rename it
//! over the store, and a record that cannot be read
//! back is dropped on load with a note, never a panic.
//! Discarded and executed drafts stay in the file:
//! the discard record (by him, with the time) and the
//! execution record are part of the audit trail.

use std::path::Path;

use serde_json::{json, Value};

use crate::record::{Draft, DraftStatus, HoldReason};

/// The named limits the store enforces, built by the
/// caller from core/01-config settings. This crate
/// takes plain values instead of depending on the
/// config crate, the approvals crate pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftLimits {
    /// Cap on drafts held open at once. Executed and
    /// discarded records do not count against it.
    pub max_open: usize,
    /// Cap on a draft's content, in characters.
    pub content_max_chars: usize,
}

/// The in-memory drafts store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftStore {
    next_number: u64,
    drafts: Vec<Draft>,
}

impl DraftStore {
    /// An empty store.
    pub fn new() -> DraftStore {
        DraftStore::default()
    }

    /// Every draft, oldest first, in every status.
    pub fn all(&self) -> &[Draft] {
        &self.drafts
    }

    /// The drafts still waiting for a tap (held or
    /// stale), newest first, the Drafts list order.
    pub fn open(&self) -> Vec<&Draft> {
        self.drafts
            .iter()
            .filter(|draft| draft.status.is_open())
            .rev()
            .collect()
    }

    /// How many drafts are open.
    pub fn open_count(&self) -> usize {
        self.drafts
            .iter()
            .filter(|draft| draft.status.is_open())
            .count()
    }

    /// One draft by id.
    pub fn get(&self, id: &str) -> Option<&Draft> {
        self.drafts.iter().find(|draft| draft.id == id)
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut Draft> {
        self.drafts.iter_mut().find(|draft| draft.id == id)
    }

    /// Hold one prepared action as a draft. The id is
    /// assigned here. Refuses, with a plain reason, when
    /// the content is empty, when the content is over
    /// the cap, or when the open cap is already met:
    /// a refused hold loses nothing silently, the
    /// caller hears why and the prepared work stays
    /// with the run that made it.
    pub fn hold(&mut self, mut draft: Draft, limits: DraftLimits) -> Result<String, String> {
        if draft.content.trim().is_empty() {
            return Err("The draft was not held: it has no content to hold.".to_owned());
        }
        if draft.content.chars().count() > limits.content_max_chars {
            return Err(format!(
                "The draft was not held: its content is over the {} character cap.",
                limits.content_max_chars
            ));
        }
        if self.open_count() >= limits.max_open {
            return Err(format!(
                "The draft was not held: {} drafts are already waiting, which is the cap. Discard or approve one first.",
                limits.max_open
            ));
        }
        self.next_number += 1;
        draft.id = format!("draft-{}", self.next_number);
        draft.status = DraftStatus::Held;
        let id = draft.id.clone();
        self.drafts.push(draft);
        Ok(id)
    }

    /// Hold a draft from the parts an approval ask
    /// carries: the tool, its arguments, why it was
    /// held, and who prepared it. The content is the
    /// body field of the arguments when one is present
    /// (body, then text), else the arguments rendered
    /// as text; the target is the approvals recipient
    /// of the arguments.
    #[allow(clippy::too_many_arguments)]
    pub fn hold_from_ask(
        &mut self,
        tool: &str,
        arguments: &Value,
        reason: HoldReason,
        pal_id: &str,
        pal_name: &str,
        run_id: &str,
        now_unix: i64,
        limits: DraftLimits,
    ) -> Result<String, String> {
        let (_, recipient) = pa_approvals::payload_fingerprint(tool, arguments);
        // A present body key is the content, even when
        // blank (a blank body then refuses the hold in
        // `hold`, plainly). Only a call with no body
        // field at all falls back to the arguments
        // rendered as text.
        let content = ["body", "text", "content"]
            .iter()
            .find_map(|key| arguments.get(key).and_then(Value::as_str))
            .map(str::to_owned)
            .unwrap_or_else(|| arguments.to_string());
        let subject = arguments
            .get("subject")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let draft = Draft {
            id: String::new(),
            kind: crate::record::DraftKind::for_tool(tool),
            tool: tool.to_owned(),
            arguments: arguments.clone(),
            content,
            target: recipient,
            subject,
            pal_id: pal_id.to_owned(),
            pal_name: pal_name.to_owned(),
            run_id: run_id.to_owned(),
            hold_reason: reason,
            created_at_unix: now_unix,
            status: DraftStatus::Held,
            discarded_by: String::new(),
            discarded_at_unix: 0,
            executed_at_unix: 0,
            failure_note: String::new(),
            failed_at_unix: 0,
        };
        self.hold(draft, limits)
    }

    /// Edit an open draft's content. The same text is
    /// written back into the arguments body field the
    /// preparing tool used (body when present, else
    /// text, else body is added), so the call approval
    /// later runs carries the edited words, never the
    /// old ones beside them. A subject edit rides the
    /// same way for email drafts. Closed drafts refuse.
    pub fn edit(
        &mut self,
        id: &str,
        content: &str,
        subject: Option<&str>,
        limits: DraftLimits,
    ) -> Result<(), String> {
        if content.trim().is_empty() {
            return Err("The edit was not saved: a draft needs content.".to_owned());
        }
        if content.chars().count() > limits.content_max_chars {
            return Err(format!(
                "The edit was not saved: the content is over the {} character cap.",
                limits.content_max_chars
            ));
        }
        let Some(draft) = self.get_mut(id) else {
            return Err("That draft is not in the store, so nothing changed.".to_owned());
        };
        if !draft.status.is_open() {
            return Err("That draft is already closed, so it cannot be edited.".to_owned());
        }
        draft.content = content.to_owned();
        if let Some(subject) = subject {
            draft.subject = subject.to_owned();
        }
        if let Some(object) = draft.arguments.as_object_mut() {
            let key = if object.contains_key("body") {
                "body"
            } else if object.contains_key("text") {
                "text"
            } else {
                "body"
            };
            object.insert(key.to_owned(), Value::String(content.to_owned()));
            if let Some(subject) = subject {
                object.insert("subject".to_owned(), Value::String(subject.to_owned()));
            }
        }
        // An edit after a failed execution clears the
        // stale mark: the words changed, so the old
        // failure no longer describes this draft.
        if draft.status == DraftStatus::Stale {
            draft.status = DraftStatus::Held;
            draft.failure_note = String::new();
            draft.failed_at_unix = 0;
        }
        Ok(())
    }

    /// Discard an open draft, by the user, with the
    /// time. Final: a discarded draft cannot be
    /// edited, approved, or executed again, and the
    /// record stays in the store as discarded.
    pub fn discard(&mut self, id: &str, now_unix: i64) -> Result<(), String> {
        let Some(draft) = self.get_mut(id) else {
            return Err("That draft is not in the store, so nothing changed.".to_owned());
        };
        if !draft.status.is_open() {
            return Err("That draft is already closed, so it cannot be discarded.".to_owned());
        }
        draft.status = DraftStatus::Discarded;
        draft.discarded_by = "user".to_owned();
        draft.discarded_at_unix = now_unix;
        Ok(())
    }

    /// Mark a draft executed, with the time. Called by
    /// the execution path only after the preparing
    /// tool or connector call has run.
    pub fn mark_executed(&mut self, id: &str, now_unix: i64) -> Result<(), String> {
        let Some(draft) = self.get_mut(id) else {
            return Err("That draft is not in the store, so nothing changed.".to_owned());
        };
        if !draft.status.is_open() {
            return Err("That draft is already closed, so it cannot be executed.".to_owned());
        }
        draft.status = DraftStatus::Executed;
        draft.executed_at_unix = now_unix;
        draft.failure_note = String::new();
        draft.failed_at_unix = 0;
        Ok(())
    }

    /// Mark a draft stale after a failed execution:
    /// the draft is kept, still open, with what failed
    /// written on it in plain words.
    pub fn mark_stale(&mut self, id: &str, note: &str, now_unix: i64) -> Result<(), String> {
        let Some(draft) = self.get_mut(id) else {
            return Err("That draft is not in the store, so nothing changed.".to_owned());
        };
        if !draft.status.is_open() {
            return Err("That draft is already closed, so it cannot be marked.".to_owned());
        }
        draft.status = DraftStatus::Stale;
        draft.failure_note = note.to_owned();
        draft.failed_at_unix = now_unix;
        Ok(())
    }
}

/// A loaded store plus the plain words reasons
/// collected while loading.
pub struct LoadedStore {
    /// The loaded store.
    pub store: DraftStore,
    /// Plain words reasons to log; empty on a clean
    /// load of an existing file.
    pub notes: Vec<String>,
}

/// Load the drafts store at `path`. Never panics;
/// every failure reads as an empty store plus a note.
pub fn load(path: &Path) -> LoadedStore {
    let mut notes = Vec::new();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => {
            notes.push(
                "drafts: no drafts store file yet, so the drafts store counts as empty".to_owned(),
            );
            return LoadedStore {
                store: DraftStore::new(),
                notes,
            };
        }
    };
    let parsed: Value = match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            notes.push(
                "drafts: the drafts store file could not be read, so it counts as empty".to_owned(),
            );
            return LoadedStore {
                store: DraftStore::new(),
                notes,
            };
        }
    };
    let mut store = DraftStore::new();
    store.next_number = parsed
        .get("next_number")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if let Some(rows) = parsed.get("drafts").and_then(Value::as_array) {
        for row in rows {
            match serde_json::from_value::<Draft>(row.clone()) {
                Ok(draft) => store.drafts.push(draft),
                Err(_) => notes.push(
                    "drafts: one draft record could not be read, so it was dropped".to_owned(),
                ),
            }
        }
    }
    LoadedStore { store, notes }
}

/// Save the store at `path`, through a temp file and
/// a rename. Returns whether the file landed, with
/// plain words notes for the diag channel.
pub fn save(path: &Path, store: &DraftStore) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let body = json!({
        "next_number": store.next_number,
        "drafts": store.drafts,
    })
    .to_string();
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            notes.push(format!(
                "drafts: the save could not create the store folder: {e}"
            ));
            return (false, notes);
        }
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        notes.push(format!(
            "drafts: the save could not write the store file: {e}"
        ));
        return (false, notes);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        notes.push(format!(
            "drafts: the save could not move the store file into place: {e}"
        ));
        let _ = std::fs::remove_file(&tmp);
        return (false, notes);
    }
    (true, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::DraftKind;

    fn limits() -> DraftLimits {
        DraftLimits {
            max_open: 3,
            content_max_chars: 100,
        }
    }

    fn email_args() -> Value {
        json!({"to": "a@example.com", "subject": "Hi", "body": "Body text"})
    }

    #[test]
    fn refused_ask_holds_an_intact_draft() {
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "draft_email",
                &email_args(),
                HoldReason::Refused,
                "pal-1",
                "Default",
                "run-1",
                100,
                limits(),
            )
            .expect("hold");
        let draft = store.get(&id).expect("draft");
        assert_eq!(draft.kind, DraftKind::Email);
        assert_eq!(draft.content, "Body text");
        assert_eq!(draft.target, "a@example.com");
        assert_eq!(draft.subject, "Hi");
        assert_eq!(draft.pal_name, "Default");
        assert_eq!(draft.run_id, "run-1");
        assert_eq!(draft.hold_reason, HoldReason::Refused);
        assert_eq!(store.open_count(), 1);
    }

    #[test]
    fn hold_refuses_empty_and_over_cap() {
        let mut store = DraftStore::new();
        let empty = store.hold_from_ask(
            "draft_email",
            &json!({"to": "a@example.com", "body": "  "}),
            HoldReason::Expired,
            "p",
            "P",
            "r",
            1,
            limits(),
        );
        assert!(empty.is_err());
        let long = "x".repeat(101);
        let over = store.hold_from_ask(
            "draft_email",
            &json!({"to": "a@example.com", "body": long}),
            HoldReason::Expired,
            "p",
            "P",
            "r",
            1,
            limits(),
        );
        assert!(over.is_err());
        assert_eq!(store.open_count(), 0);
    }

    #[test]
    fn edit_writes_back_into_the_arguments() {
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "draft_email",
                &email_args(),
                HoldReason::Deferred,
                "p",
                "P",
                "r",
                1,
                limits(),
            )
            .expect("hold");
        store
            .edit(&id, "Edited body", Some("Edited subject"), limits())
            .expect("edit");
        let draft = store.get(&id).expect("draft");
        assert_eq!(draft.content, "Edited body");
        assert_eq!(draft.subject, "Edited subject");
        assert_eq!(draft.arguments["body"], json!("Edited body"));
        assert_eq!(draft.arguments["subject"], json!("Edited subject"));
    }

    #[test]
    fn discard_is_final_and_recorded() {
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "draft_sms",
                &json!({"to": "555", "body": "hey"}),
                HoldReason::Refused,
                "p",
                "P",
                "r",
                1,
                limits(),
            )
            .expect("hold");
        store.discard(&id, 200).expect("discard");
        let draft = store.get(&id).expect("draft");
        assert_eq!(draft.status, DraftStatus::Discarded);
        assert_eq!(draft.discarded_by, "user");
        assert_eq!(draft.discarded_at_unix, 200);
        assert_eq!(store.open_count(), 0);
        assert!(store.discard(&id, 201).is_err());
        assert!(store.edit(&id, "new", None, limits()).is_err());
        assert!(store.mark_executed(&id, 202).is_err());
    }

    #[test]
    fn stale_keeps_the_draft_open_with_the_failure() {
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "draft_email",
                &email_args(),
                HoldReason::Refused,
                "p",
                "P",
                "r",
                1,
                limits(),
            )
            .expect("hold");
        store
            .mark_stale(&id, "The thread was closed.", 300)
            .expect("stale");
        let draft = store.get(&id).expect("draft");
        assert_eq!(draft.status, DraftStatus::Stale);
        assert_eq!(draft.failure_note, "The thread was closed.");
        assert_eq!(store.open_count(), 1);
        store.edit(&id, "Fresh body", None, limits()).expect("edit");
        let draft = store.get(&id).expect("draft");
        assert_eq!(draft.status, DraftStatus::Held);
        assert!(draft.failure_note.is_empty());
    }

    #[test]
    fn store_round_trips_through_a_file() {
        let dir = std::env::temp_dir().join(format!("pa-drafts-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("drafts.json");
        let mut store = DraftStore::new();
        let id = store
            .hold_from_ask(
                "draft_email",
                &email_args(),
                HoldReason::Refused,
                "p",
                "P",
                "r",
                1,
                limits(),
            )
            .expect("hold");
        let (ok, notes) = save(&path, &store);
        assert!(ok, "{notes:?}");
        let loaded = load(&path);
        assert_eq!(loaded.store, store);
        assert_eq!(loaded.store.get(&id).expect("draft").id, id);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

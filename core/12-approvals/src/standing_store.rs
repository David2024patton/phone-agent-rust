//! Persistence for standing answers: one JSON file the
//! caller roots under the app files dir.
//!
//! ```json
//! {"answers": [StandingAnswer]}
//! ```
//!
//! An answer with an empty id or an empty tool cannot be
//! matched safely, so it is dropped on load with a note,
//! never a panic.

use std::path::Path;

use serde_json::{json, Value};

use crate::standing::{StandingAnswer, StandingAnswers};
use crate::store_io::{parse_object, read_text, write_atomic};

const TAG: &str = "standing answers";

/// Loaded standing answers plus the plain words reasons
/// collected while loading. The caller logs every reason
/// through the diag channel.
pub struct LoadedStanding {
    /// The loaded store.
    pub answers: StandingAnswers,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the standing answers at `path`. Never panics; every
/// failure reads as an empty store plus a note saying why.
pub fn load(path: &Path) -> LoadedStanding {
    let mut notes = Vec::new();
    let empty = |notes: Vec<String>| LoadedStanding {
        answers: StandingAnswers::new(),
        notes,
    };
    let Some(text) = read_text(path, TAG, &mut notes) else {
        return empty(notes);
    };
    let Some(parsed) = parse_object(&text, TAG, &mut notes) else {
        return empty(notes);
    };
    let raw = parsed
        .get("answers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut entries = Vec::new();
    for item in &raw {
        match serde_json::from_value::<StandingAnswer>(item.clone()) {
            Ok(entry) if !entry.id.is_empty() && !entry.tool.is_empty() => entries.push(entry),
            Ok(_) => notes.push(
                "approvals: one standing answer had an empty id or tool, so it was dropped"
                    .to_owned(),
            ),
            Err(_) => notes.push(
                "approvals: one standing answer could not be read, so it was dropped".to_owned(),
            ),
        }
    }
    LoadedStanding {
        answers: StandingAnswers::from_entries(entries),
        notes,
    }
}

/// The standing answers state JSON the settings sheet
/// renders: every answer, in the order given, so each one
/// can be reviewed and revoked on its own.
pub fn state_json(path: &Path) -> (String, Vec<String>) {
    let loaded = load(path);
    let state = json!({ "answers": loaded.answers.list() });
    (state.to_string(), loaded.notes)
}

/// Persist the whole store. Returns whether the file
/// landed, plus the reasons to log.
pub fn save(path: &Path, answers: &StandingAnswers) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let body = json!({ "answers": answers.list() }).to_string();
    let ok = write_atomic(path, &body, TAG, &mut notes);
    (ok, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Decision;
    use crate::store_io::temp_store;

    fn answer(id: &str) -> StandingAnswer {
        StandingAnswer {
            id: id.to_owned(),
            app_package: None,
            tool: "fetch_url".to_owned(),
            payload_hash: "hash1".to_owned(),
            recipient: "example.com".to_owned(),
            decision: Decision::Allow,
            created_at_unix: 100,
            expires_at_unix: Some(1_000),
        }
    }

    #[test]
    fn missing_store_reads_as_empty_with_a_note() {
        let path = temp_store("standing-missing", "standing.json");
        let loaded = load(&path);
        assert!(loaded.answers.list().is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn standing_answers_round_trip_through_save_load_and_state() {
        let path = temp_store("standing-roundtrip", "standing.json");
        let mut answers = StandingAnswers::new();
        answers.add(answer("a"));
        answers.add(answer("b"));
        let (ok, notes) = save(&path, &answers);
        assert!(ok, "save notes: {notes:?}");
        let loaded = load(&path);
        assert_eq!(loaded.answers.list().len(), 2);
        assert_eq!(
            loaded
                .answers
                .find(None, "fetch_url", "hash1", "example.com", 500),
            Some(Decision::Allow)
        );
        let (text, _) = state_json(&path);
        let v: Value = serde_json::from_str(&text).expect("state parses");
        assert_eq!(v["answers"].as_array().expect("answers").len(), 2);
        assert_eq!(v["answers"][0]["decision"], json!("allow"));
    }

    #[test]
    fn invalid_answers_are_dropped_with_notes() {
        let path = temp_store("standing-invalid", "standing.json");
        let mut bad = answer("");
        bad.tool = String::new();
        std::fs::write(
            &path,
            json!({"answers": [answer("good"), bad, {"id": 4}]}).to_string(),
        )
        .expect("write");
        let loaded = load(&path);
        assert_eq!(loaded.answers.list().len(), 1);
        assert_eq!(loaded.answers.list()[0].id, "good");
        assert_eq!(loaded.notes.len(), 2, "notes: {:?}", loaded.notes);
    }
}

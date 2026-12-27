//! The crew store file (Phase 22 Step 2): crew records
//! only, one JSON file beside the Pal store, in the
//! same format discipline.
//!
//! ```json
//! {"crews": [Crew]}
//! ```
//!
//! Deleting a crew deletes the crew record here; its
//! crew threads are deleted by the caller through the
//! thread store, and nothing else is touched: the Pros
//! and their solo threads are not this store's
//! business.
//!
//! A missing or corrupt store file reads as no crews,
//! with a plain words reason for the diag channel,
//! never a panic. Saves write a temp file and rename it
//! over the store, so a crash mid-save never leaves a
//! torn file.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};

use crate::crew::{keep_valid, Crew, Limits};

/// The loaded store: valid crews plus the plain words
/// reasons collected while loading.
pub struct Loaded {
    /// Valid crews, in stored order.
    pub crews: Vec<Crew>,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the crew store at `path` under `limits`. Never
/// panics; every failure reads as an empty store plus a
/// note saying why.
pub fn load(path: &Path, limits: Limits) -> Loaded {
    let mut notes = Vec::new();
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            notes.push("crews: no crew store file yet, so there are no crews".to_owned());
            return Loaded {
                crews: Vec::new(),
                notes,
            };
        }
    };
    let parsed: Value = match serde_json::from_str::<Value>(&text) {
        Ok(v) if v.is_object() => v,
        _ => {
            notes.push(
                "crews: the crew store file could not be read as crew data, so it counts as empty"
                    .to_owned(),
            );
            return Loaded {
                crews: Vec::new(),
                notes,
            };
        }
    };
    let raw = parsed
        .get("crews")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (crews, mut reasons) = keep_valid(&raw, limits, &mut HashSet::new());
    notes.append(&mut reasons);
    Loaded { crews, notes }
}

/// The full crews state JSON the shell renders, plus
/// the load notes.
pub fn state_json(path: &Path, limits: Limits) -> (String, Vec<String>) {
    let loaded = load(path, limits);
    let state = json!({
        "crews": loaded
            .crews
            .iter()
            .map(Crew::to_json)
            .collect::<Vec<_>>(),
    });
    (state.to_string(), loaded.notes)
}

/// Persist the crews from a full state JSON (the shape
/// `state_json` hands out). Invalid crews are rejected,
/// never written, and their reasons come back in the
/// result. At most `max_crews` records are kept, the
/// first ones in order, one note per dropped crew.
/// Returns whether the file landed, plus the reasons to
/// log.
pub fn save(
    path: &Path,
    state_text: &str,
    limits: Limits,
    max_crews: usize,
) -> (bool, Vec<String>) {
    let parsed: Value = match serde_json::from_str::<Value>(state_text) {
        Ok(v) if v.is_object() => v,
        _ => {
            return (
                false,
                vec!["crews: save refused, the crews state was not a JSON object".to_owned()],
            );
        }
    };
    let raw = parsed
        .get("crews")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (mut crews, mut notes) = keep_valid(&raw, limits, &mut HashSet::new());
    if crews.len() > max_crews {
        let dropped = crews.split_off(max_crews);
        for crew in &dropped {
            notes.push(format!(
                "crews: the Crew {:?} was dropped because the store keeps at most {max_crews} crews",
                crew.name
            ));
        }
    }
    let body = json!({
        "crews": crews.iter().map(Crew::to_json).collect::<Vec<_>>(),
    })
    .to_string();
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            notes.push(format!(
                "crews: save could not create the store folder: {e}"
            ));
            return (false, notes);
        }
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        notes.push(format!("crews: save could not write the store file: {e}"));
        return (false, notes);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        notes.push(format!(
            "crews: save could not move the store file into place: {e}"
        ));
        let _ = std::fs::remove_file(&tmp);
        return (false, notes);
    }
    (true, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pa-crews-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("crews.json")
    }

    fn crew_json(id: &str, name: &str, members: &[&str]) -> Value {
        json!({
            "id": id, "name": name,
            "memberIds": members,
            "createdMs": 1000, "updatedMs": 2000,
        })
    }

    #[test]
    fn missing_store_reads_as_empty_with_a_note() {
        let loaded = load(&temp_store("missing"), Limits::default());
        assert!(loaded.crews.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn save_then_load_round_trips_and_survives_relaunch_shape() {
        // The relaunch drive at core level: what save
        // wrote is what a fresh load reads back, member
        // order intact.
        let path = temp_store("roundtrip");
        let state = json!({
            "crews": [crew_json("c1", "Table", &["b", "a", "c"])],
        })
        .to_string();
        let (ok, notes) = save(&path, &state, Limits::default(), 32);
        assert!(ok, "save notes: {notes:?}");
        let loaded = load(&path, Limits::default());
        assert_eq!(loaded.crews.len(), 1);
        assert_eq!(loaded.crews[0].member_ids, vec!["b", "a", "c"]);
        let (text, _) = state_json(&path, Limits::default());
        let v: Value = serde_json::from_str(&text).expect("state parses");
        assert_eq!(v["crews"][0]["name"], json!("Table"));
    }

    #[test]
    fn save_rejects_thin_crews_and_caps_the_count() {
        let path = temp_store("reject");
        let many: Vec<Value> = (0..34)
            .map(|i| crew_json(&format!("c{i}"), &format!("Crew {i}"), &["a", "b"]))
            .collect();
        let state = json!({ "crews": many }).to_string();
        let (ok, notes) = save(&path, &state, Limits::default(), 32);
        assert!(ok, "save notes: {notes:?}");
        assert_eq!(load(&path, Limits::default()).crews.len(), 32);
        assert!(notes.iter().any(|n| n.contains("at most 32 crews")));
        let thin = json!({ "crews": [crew_json("c9", "Thin", &["a"])] }).to_string();
        let (ok, notes) = save(&path, &thin, Limits::default(), 32);
        assert!(ok);
        assert!(notes.iter().any(|n| n.contains("minimum of 2")));
        assert!(load(&path, Limits::default()).crews.is_empty());
    }

    #[test]
    fn corrupt_store_reads_as_empty_with_a_note() {
        let path = temp_store("corrupt");
        std::fs::write(&path, "not json").expect("write");
        let loaded = load(&path, Limits::default());
        assert!(loaded.crews.is_empty());
        assert!(!loaded.notes.is_empty());
    }
}

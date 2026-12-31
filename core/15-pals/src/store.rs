//! The user Pal store file and the full Pals state.
//!
//! The store is one JSON file (the caller passes its path; the
//! JNI wiring roots it at `pals.json` under the app files dir).
//! Only user Pals and the active Pal id are persisted:
//!
//! ```json
//! {"user": [Pal], "activeId": "..."}
//! ```
//!
//! Built-ins never touch the file; they always come from the
//! crate data (see `crate::builtins`). A missing or corrupt
//! store file reads as no user Pals and no active Pal, with a
//! plain words reason for the diag channel, never a panic. An
//! active id that names no known Pal (built-in or user) is
//! dropped the same way, so the state the shell renders always
//! points at a Pal that exists.
//!
//! Saves write a temp file and rename it over the store, so a
//! crash mid-save never leaves a torn file.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};

use crate::builtins::builtins;
use crate::pal::{keep_valid, Pal};

/// Max user Pals the store keeps. Saving more than this
/// keeps the first ones in order and drops the rest, one
/// plain words note per dropped Pal.
pub const MAX_USER_PALS: usize = 24;

/// The loaded store: user Pals and the active Pal id, plus the
/// plain words reasons collected while loading (missing file,
/// corrupt file, rejected Pals, a dangling active id). The
/// caller logs every reason through the diag channel.
pub struct Loaded {
    /// Valid user Pals, in stored order.
    pub user: Vec<Pal>,
    /// The active Pal id, or empty when none is active.
    pub active_id: String,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the user store at `path`. Never panics; every failure
/// reads as an empty store plus a note saying why.
pub fn load(path: &Path) -> Loaded {
    let mut notes = Vec::new();
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            notes.push(
                "pals: no user Pal store file yet, so there are no user Pals and no active Pal"
                    .to_owned(),
            );
            return Loaded {
                user: Vec::new(),
                active_id: String::new(),
                notes,
            };
        }
    };
    let parsed: Value = match serde_json::from_str::<Value>(&text) {
        Ok(v) if v.is_object() => v,
        _ => {
            notes.push(
                "pals: the user Pal store file could not be read as Pal data, so it counts as empty"
                    .to_owned(),
            );
            return Loaded {
                user: Vec::new(),
                active_id: String::new(),
                notes,
            };
        }
    };
    // Built-in parse notes are not collected here; `state_json`
    // gathers them once from its own builtins read.
    let (builtins_list, _builtin_notes) = builtins();
    let mut seen: HashSet<String> = builtins_list.iter().map(|p| p.id.clone()).collect();
    let raw_user = parsed
        .get("user")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (user, mut reasons) = keep_valid(&raw_user, &mut seen);
    notes.append(&mut reasons);
    let mut active_id = parsed
        .get("activeId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if !active_id.is_empty() && !seen.contains(&active_id) {
        notes.push(format!(
            "pals: the active Pal id {active_id:?} names no known Pal, so no Pal is active"
        ));
        active_id = String::new();
    }
    Loaded {
        user,
        active_id,
        notes,
    }
}

/// The full Pals state JSON the shell renders: built-ins, user
/// Pals, and the active id, with every Pal carrying its
/// `effectiveStrictness` under `ladder`. Plus the load notes.
pub fn state_json(path: &Path, ladder: i64) -> (String, Vec<String>) {
    let (builtins_list, mut notes) = builtins();
    let loaded = load(path);
    notes.extend(loaded.notes);
    let state = json!({
        "builtins": builtins_list
            .iter()
            .map(|p| p.to_json(Some(ladder)))
            .collect::<Vec<_>>(),
        "user": loaded
            .user
            .iter()
            .map(|p| p.to_json(Some(ladder)))
            .collect::<Vec<_>>(),
        "activeId": loaded.active_id,
    });
    (state.to_string(), notes)
}

/// Persist only the user Pals and the active id from a full
/// state JSON (the shape `state_json` hands out). Built-ins in
/// the input are ignored; they always come from crate data.
/// Invalid user Pals are rejected, never written, and their
/// reasons come back in the result. The active id is kept only
/// when it names a built-in or a kept user Pal. Returns whether
/// the file landed, plus the reasons to log.
pub fn save(path: &Path, state_text: &str) -> (bool, Vec<String>) {
    let parsed: Value = match serde_json::from_str::<Value>(state_text) {
        Ok(v) if v.is_object() => v,
        _ => {
            return (
                false,
                vec!["pals: save refused, the Pals state was not a JSON object".to_owned()],
            );
        }
    };
    let (builtins_list, mut notes) = builtins();
    let mut seen: HashSet<String> = builtins_list.iter().map(|p| p.id.clone()).collect();
    let raw_user = parsed
        .get("user")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (mut user, mut reasons) = keep_valid(&raw_user, &mut seen);
    notes.append(&mut reasons);
    if user.len() > MAX_USER_PALS {
        let dropped = user.split_off(MAX_USER_PALS);
        for pal in &dropped {
            seen.remove(&pal.id);
            notes.push(format!(
                "pals: the user Pal {:?} was dropped because the store keeps at most 24 user Pals",
                pal.name
            ));
        }
    }
    let mut active_id = parsed
        .get("activeId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if !active_id.is_empty() && !seen.contains(&active_id) {
        notes.push(format!(
            "pals: save dropped the active Pal id {active_id:?} because it names no known Pal"
        ));
        active_id = String::new();
    }
    let body = json!({
        "user": user.iter().map(|p| p.to_json(None)).collect::<Vec<_>>(),
        "activeId": active_id,
    })
    .to_string();
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            notes.push(format!("pals: save could not create the store folder: {e}"));
            return (false, notes);
        }
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        notes.push(format!("pals: save could not write the store file: {e}"));
        return (false, notes);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        notes.push(format!(
            "pals: save could not move the store file into place: {e}"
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
        let dir = std::env::temp_dir().join(format!("pa-pals-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("pals.json")
    }

    fn user_pal(id: &str, name: &str) -> Value {
        json!({
            "id": id, "name": name, "providerId": "", "modelId": "",
            "systemPrompt": "Hi.", "toolSet": "none", "strictness": 1,
        })
    }

    #[test]
    fn missing_store_reads_as_empty_with_a_note() {
        let path = temp_store("missing");
        let loaded = load(&path);
        assert!(loaded.user.is_empty());
        assert!(loaded.active_id.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn corrupt_store_reads_as_empty_with_a_note() {
        let path = temp_store("corrupt");
        std::fs::write(&path, "not json at all").expect("write");
        let loaded = load(&path);
        assert!(loaded.user.is_empty());
        assert!(loaded.active_id.is_empty());
        assert!(!loaded.notes.is_empty());
    }

    #[test]
    fn save_then_load_round_trips_user_pals_and_active() {
        let path = temp_store("roundtrip");
        let state = json!({
            "builtins": [user_pal("aide", "Forged Aide")],
            "user": [user_pal("mine", "Mine")],
            "activeId": "mine",
        })
        .to_string();
        let (ok, notes) = save(&path, &state);
        assert!(ok, "save notes: {notes:?}");
        let loaded = load(&path);
        assert_eq!(loaded.user.len(), 1);
        assert_eq!(loaded.user[0].id, "mine");
        assert_eq!(loaded.active_id, "mine");
        // The forged built-in in the input never reached disk:
        // the file holds only the user list and the active id.
        let raw = std::fs::read_to_string(&path).expect("read back");
        assert!(!raw.contains("Forged"), "{raw}");
        assert!(!raw.contains("builtins"), "{raw}");
    }

    #[test]
    fn save_rejects_bad_user_pals_and_dangling_active() {
        let path = temp_store("reject");
        let state = json!({
            "user": [
                user_pal("aide", "Clashes With Builtin"),
                user_pal("bad", ""),
                user_pal("ok", "Fine"),
            ],
            "activeId": "ghost",
        })
        .to_string();
        let (ok, notes) = save(&path, &state);
        assert!(ok, "save notes: {notes:?}");
        assert!(notes.len() >= 3, "notes: {notes:?}");
        let loaded = load(&path);
        assert_eq!(loaded.user.len(), 1);
        assert_eq!(loaded.user[0].id, "ok");
        assert!(loaded.active_id.is_empty());
    }

    #[test]
    fn state_json_merges_builtins_user_and_effective() {
        let path = temp_store("state");
        let state = json!({
            "user": [user_pal("mine", "Mine")],
            "activeId": "coder",
        })
        .to_string();
        assert!(save(&path, &state).0);
        let (text, _) = state_json(&path, 0);
        let v: Value = serde_json::from_str::<Value>(&text).expect("state parses");
        assert_eq!(v["builtins"].as_array().expect("builtins").len(), 4);
        assert_eq!(v["user"].as_array().expect("user").len(), 1);
        assert_eq!(v["activeId"], json!("coder"));
        // Ladder 0, the user Pal strictness 1: effective is 1.
        assert_eq!(v["user"][0]["effectiveStrictness"], json!(1));
        // The researcher built-in at strictness 0 stays 0.
        assert_eq!(v["builtins"][2]["effectiveStrictness"], json!(0));
        // The orchestrator built-in (0.36.138) rides last.
        assert_eq!(v["builtins"][3]["id"], json!("orchestrator"));
    }

    #[test]
    fn save_keeps_at_most_24_user_pals() {
        let path = temp_store("cap");
        let many: Vec<Value> = (0..26)
            .map(|i| user_pal(&format!("user{i}"), &format!("User {i}")))
            .collect();
        let state = json!({ "user": many, "activeId": "user25" }).to_string();
        let (ok, notes) = save(&path, &state);
        assert!(ok, "save notes: {notes:?}");
        let dropped_notes: Vec<&String> = notes
            .iter()
            .filter(|n| n.contains("at most 24 user Pals"))
            .collect();
        assert_eq!(dropped_notes.len(), 2, "notes: {notes:?}");
        assert_eq!(MAX_USER_PALS, 24);
        let loaded = load(&path);
        assert_eq!(loaded.user.len(), 24);
        assert_eq!(loaded.user[0].id, "user0");
        assert_eq!(loaded.user[23].id, "user23");
        assert!(loaded.active_id.is_empty());
    }

    #[test]
    fn save_refuses_non_object_state() {
        let path = temp_store("junk");
        let (ok, notes) = save(&path, "[1,2,3]");
        assert!(!ok);
        assert_eq!(notes.len(), 1);
    }
}

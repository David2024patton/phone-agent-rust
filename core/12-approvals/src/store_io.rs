//! Shared file plumbing for this crate's stores, following
//! the store pattern the Pals store set: a missing or corrupt
//! file reads as empty plus a plain words note, never a
//! panic, and saves write a temp file and rename it over the
//! store so a crash mid-save never leaves a torn file.

use std::path::Path;

use serde_json::Value;

/// Read a store file's text. On any failure the note says
/// why, in plain words, and the result is None.
pub fn read_text(path: &Path, tag: &str, notes: &mut Vec<String>) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(_) => {
            notes.push(format!(
                "approvals: no {tag} store file yet, so the {tag} store counts as empty"
            ));
            None
        }
    }
}

/// Parse store text as a JSON object. Anything else reads as
/// corrupt: a note says so and the result is None.
pub fn parse_object(text: &str, tag: &str, notes: &mut Vec<String>) -> Option<Value> {
    match serde_json::from_str::<Value>(text) {
        Ok(value) if value.is_object() => Some(value),
        _ => {
            notes.push(format!(
                "approvals: the {tag} store file could not be read as {tag} data, so it counts as empty"
            ));
            None
        }
    }
}

/// Write `body` over the store at `path`, through a temp
/// file and a rename. Returns whether the file landed; every
/// failure adds a plain words note.
pub fn write_atomic(path: &Path, body: &str, tag: &str, notes: &mut Vec<String>) -> bool {
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            notes.push(format!(
                "approvals: the {tag} save could not create the store folder: {e}"
            ));
            return false;
        }
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        notes.push(format!(
            "approvals: the {tag} save could not write the store file: {e}"
        ));
        return false;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        notes.push(format!(
            "approvals: the {tag} save could not move the store file into place: {e}"
        ));
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// A temp store path for tests, unique per process and tag.
#[cfg(test)]
pub fn temp_store(tag: &str, file: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pa-approvals-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join(file)
}

//! Persistence for the standing jobs store: one JSON
//! file the caller roots under the app files dir.
//!
//! ```json
//! {"jobs": [Job], "events": [JobEvent]}
//! ```
//!
//! The store follows the pattern the other stores use: a
//! missing or corrupt file reads as empty plus a plain
//! words note, never a panic, and saves write a temp file
//! and rename it over the store so a crash mid-save never
//! leaves a torn file. A job with an empty id, an empty
//! name, or an empty playbook reference cannot be run
//! safely, so it is dropped on load with a note.

use std::path::Path;

use serde_json::{json, Value};

use crate::model::JobStore;

const TAG: &str = "standing jobs";

/// The loaded store plus the plain words reasons
/// collected while loading. The caller logs every reason
/// through the diag channel.
pub struct LoadedJobs {
    /// The loaded store.
    pub store: JobStore,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the standing jobs store at `path`. Never panics;
/// every failure reads as an empty store plus a note
/// saying why.
pub fn load(path: &Path) -> LoadedJobs {
    let mut notes = Vec::new();
    let empty = |notes: Vec<String>| LoadedJobs {
        store: JobStore::default(),
        notes,
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => {
            notes.push(format!(
                "standing jobs: no {TAG} store file yet, so the store counts as empty"
            ));
            return empty(notes);
        }
    };
    let parsed: Value = match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            notes.push(format!(
                "standing jobs: the {TAG} store file could not be read, so it counts as empty"
            ));
            return empty(notes);
        }
    };
    let mut store = JobStore::default();
    if let Some(raw) = parsed.get("jobs").and_then(Value::as_array) {
        for item in raw {
            match serde_json::from_value::<crate::model::Job>(item.clone()) {
                Ok(job)
                    if !job.id.is_empty()
                        && !job.name.is_empty()
                        && !job.playbook_name.is_empty() =>
                {
                    store.jobs.push(job)
                }
                Ok(_) => notes.push(
                    "standing jobs: one job had an empty id, name, or playbook, so it was dropped"
                        .to_owned(),
                ),
                Err(_) => notes
                    .push("standing jobs: one job could not be read, so it was dropped".to_owned()),
            }
        }
    }
    if let Some(raw) = parsed.get("events").and_then(Value::as_array) {
        for item in raw {
            if let Ok(event) = serde_json::from_value::<crate::model::JobEvent>(item.clone()) {
                store.events.push(event);
            }
        }
    }
    LoadedJobs { store, notes }
}

/// Persist the whole store. Returns whether the file
/// landed, plus the reasons to log.
pub fn save(path: &Path, store: &JobStore) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let body = json!({ "jobs": store.jobs, "events": store.events }).to_string();
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            notes.push(format!(
                "standing jobs: the save could not create the store folder: {e}"
            ));
            return (false, notes);
        }
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        notes.push(format!(
            "standing jobs: the save could not write the store file: {e}"
        ));
        return (false, notes);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        notes.push(format!(
            "standing jobs: the save could not move the store file into place: {e}"
        ));
        let _ = std::fs::remove_file(&tmp);
        return (false, notes);
    }
    (true, notes)
}

/// A temp store path for tests, unique per call: tests
/// in one binary run in parallel threads, so a shared
/// per-process dir lets one test's cleanup delete
/// another test's store mid-save.
#[cfg(test)]
pub fn temp_store(file: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("pa-jobs-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Job, Schedule};

    fn one_job() -> Job {
        Job {
            id: "job-1".to_owned(),
            name: "Check my week".to_owned(),
            playbook_name: "check-my-week".to_owned(),
            playbook_source: "user".to_owned(),
            schedule: Schedule::Weekly {
                minute_of_day: 480,
                days: vec![0],
            },
            enabled: true,
            created_ms: 1000,
            armed_from_ms: 1000,
            last_run: None,
        }
    }

    #[test]
    fn round_trip_and_events() {
        let path = temp_store("jobs.json");
        let mut store = JobStore::default();
        store.jobs.push(one_job());
        store.record("job-1", "Check my week", "created", 1000);
        let (ok, notes) = save(&path, &store);
        assert!(ok, "{notes:?}");
        let loaded = load(&path);
        assert_eq!(loaded.store, store);
        assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
    }

    #[test]
    fn missing_and_corrupt_read_empty() {
        let path = temp_store("nope.json");
        let loaded = load(&path);
        assert!(loaded.store.jobs.is_empty());
        assert_eq!(loaded.notes.len(), 1);
        std::fs::write(&path, "not json").expect("write");
        let loaded = load(&path);
        assert!(loaded.store.jobs.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn bad_job_dropped_with_note() {
        let path = temp_store("jobs.json");
        std::fs::write(
            &path,
            r#"{"jobs":[{"id":"","name":"x","playbook_name":"y","playbook_source":"user","schedule":{"kind":"daily","minute_of_day":60},"enabled":true,"created_ms":1,"armed_from_ms":1}],"events":[]}"#,
        )
        .expect("write");
        let loaded = load(&path);
        assert!(loaded.store.jobs.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }
}

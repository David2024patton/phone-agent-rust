//! Persistence for the automations store: one JSON
//! file the caller roots under the app files dir.
//!
//! ```json
//! {"workflows": [Workflow], "history": [WorkflowRun],
//!  "events": [WorkflowEvent]}
//! ```
//!
//! The store follows the pattern the other stores use
//! (the standing jobs store is the closest sibling): a
//! missing or corrupt file reads as empty plus a plain
//! words note, never a panic, and saves write a temp
//! file and rename it over the store so a crash mid-save
//! never leaves a torn file. A workflow with an empty
//! id, an empty name, or no steps cannot be run safely,
//! so it is dropped on load with a note. A history entry
//! with an empty id or workflow id is dropped the same
//! way.

use std::path::Path;

use serde_json::{json, Value};

use crate::model::AutomationStore;

const TAG: &str = "automations";

/// The loaded store plus the plain words reasons
/// collected while loading. The caller logs every reason
/// through the diag channel.
pub struct LoadedAutomations {
    /// The loaded store.
    pub store: AutomationStore,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the automations store at `path`. Never panics;
/// every failure reads as an empty store plus a note
/// saying why.
pub fn load(path: &Path) -> LoadedAutomations {
    let mut notes = Vec::new();
    let empty = |notes: Vec<String>| LoadedAutomations {
        store: AutomationStore::default(),
        notes,
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => {
            notes.push(format!(
                "automations: no {TAG} store file yet, so the store counts as empty"
            ));
            return empty(notes);
        }
    };
    let parsed: Value = match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() => value,
        _ => {
            notes.push(format!(
                "automations: the {TAG} store file could not be read, so it counts as empty"
            ));
            return empty(notes);
        }
    };
    let mut store = AutomationStore::default();
    if let Some(raw) = parsed.get("workflows").and_then(Value::as_array) {
        for item in raw {
            match serde_json::from_value::<crate::model::Workflow>(item.clone()) {
                Ok(wf)
                    if !wf.id.is_empty() && !wf.name.is_empty() && !wf.steps.is_empty() =>
                {
                    store.workflows.push(wf)
                }
                Ok(_) => notes.push(
                    "automations: one workflow had an empty id, an empty name, or no steps, so it was dropped"
                        .to_owned(),
                ),
                Err(_) => notes.push(
                    "automations: one workflow could not be read, so it was dropped".to_owned(),
                ),
            }
        }
    }
    if let Some(raw) = parsed.get("history").and_then(Value::as_array) {
        for item in raw {
            match serde_json::from_value::<crate::model::WorkflowRun>(item.clone()) {
                Ok(run) if !run.id.is_empty() && !run.workflow_id.is_empty() => {
                    store.history.push(run)
                }
                Ok(_) => notes.push(
                    "automations: one history entry had an empty id, so it was dropped".to_owned(),
                ),
                Err(_) => notes.push(
                    "automations: one history entry could not be read, so it was dropped"
                        .to_owned(),
                ),
            }
        }
    }
    if let Some(raw) = parsed.get("events").and_then(Value::as_array) {
        for item in raw {
            if let Ok(event) = serde_json::from_value::<crate::model::WorkflowEvent>(item.clone()) {
                store.events.push(event);
            }
        }
    }
    LoadedAutomations { store, notes }
}

/// Persist the whole store. Returns whether the file
/// landed, plus the reasons to log.
pub fn save(path: &Path, store: &AutomationStore) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let body = json!({
        "workflows": store.workflows,
        "history": store.history,
        "events": store.events,
    })
    .to_string();
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            notes.push(format!(
                "automations: the save could not create the store folder: {e}"
            ));
            return (false, notes);
        }
    }
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, body) {
        notes.push(format!(
            "automations: the save could not write the store file: {e}"
        ));
        return (false, notes);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        notes.push(format!(
            "automations: the save could not move the store file into place: {e}"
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
    let dir = std::env::temp_dir().join(format!("pa-automations-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AutoSchedule, Step, Workflow};

    fn one_workflow() -> Workflow {
        Workflow {
            id: "wf-1".to_owned(),
            name: "Morning pass".to_owned(),
            steps: vec![Step::Prompt {
                text: "Check the inbox".to_owned(),
            }],
            schedule: AutoSchedule::Daily { minute_of_day: 480 },
            enabled: true,
            created_ms: 1000,
            armed_from_ms: 1000,
            last_covered_ms: None,
            last_run: None,
        }
    }

    #[test]
    fn round_trip() {
        let path = temp_store("automations.json");
        let mut store = AutomationStore::default();
        store.workflows.push(one_workflow());
        store.record("wf-1", "Morning pass", "created", 1000);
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
        assert!(loaded.store.workflows.is_empty());
        assert_eq!(loaded.notes.len(), 1);
        std::fs::write(&path, "not json").expect("write");
        let loaded = load(&path);
        assert!(loaded.store.workflows.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn bad_workflow_dropped_with_note() {
        let path = temp_store("automations.json");
        std::fs::write(
            &path,
            r#"{"workflows":[{"id":"","name":"x","steps":[{"kind":"prompt","text":"t"}],"schedule":{"kind":"manual"},"enabled":true,"created_ms":1,"armed_from_ms":1}],"history":[],"events":[]}"#,
        )
        .expect("write");
        let loaded = load(&path);
        assert!(loaded.store.workflows.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn daily_schedule_json_matches_standing_jobs_shape() {
        // The 0.36.53 join depends on this: a Daily or
        // Weekly attachment serializes exactly the way
        // pa-standing-jobs Schedule does.
        let wf = one_workflow();
        let value = serde_json::to_value(&wf.schedule).expect("json");
        assert_eq!(
            value,
            serde_json::json!({"kind": "daily", "minute_of_day": 480})
        );
        let weekly = AutoSchedule::Weekly {
            minute_of_day: 480,
            days: vec![0, 2],
        };
        assert_eq!(
            serde_json::to_value(&weekly).expect("json"),
            serde_json::json!({"kind": "weekly", "minute_of_day": 480, "days": [0, 2]})
        );
    }
}

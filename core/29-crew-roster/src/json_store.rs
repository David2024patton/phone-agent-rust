//! A JSON file store implementing the crew seam
//! (`crate::crew::CrewStore` and `crate::crew::CrewThreadLog`).
//!
//! This store exists so the pull-in machinery is real and
//! provable on this branch, before the crews core lands.
//! One JSON file holds crew records and crew thread event
//! logs:
//!
//! ```json
//! {"crews": [CrewRecord], "threads": {"<threadId>": [CrewEvent]}}
//! ```
//!
//! At landing, the crews core's own store takes over this
//! role and this file store is retired; the pull-in
//! module does not change, because it only ever speaks
//! the seam traits. The store discipline matches the Pal
//! store: a missing or corrupt file reads as empty plus a
//! plain words note, never a panic, and saves write a
//! temp file and rename it over the store so a crash
//! mid-save never leaves a torn file.
//!
//! Diagnostics: every load and save problem comes back as
//! a plain words note for the caller's diag channel.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::crew::{CrewEvent, CrewRecord, CrewStore, CrewThreadLog};

/// The seam traits over one JSON file at a caller named
/// path (the shell roots it at `crew-link.json` under the
/// app files dir, beside `pals.json`).
pub struct JsonCrewStore {
    path: PathBuf,
}

impl JsonCrewStore {
    /// A store rooted at `path`. The file is read fresh on
    /// every call, so two stores over one path never hold
    /// stale state between calls.
    pub fn new(path: PathBuf) -> JsonCrewStore {
        JsonCrewStore { path }
    }

    /// The file this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read the whole file as a JSON object. A missing
    /// file is an empty object with no note (the store
    /// simply has nothing yet); an unreadable or non-object
    /// file is an empty object plus a note.
    fn read_all(&self) -> (Map<String, Value>, Vec<String>) {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(_) => return (Map::new(), Vec::new()),
        };
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => (map, Vec::new()),
            _ => (
                Map::new(),
                vec![
                    "crew roster: the crew link store file could not be read as crew data, so it counts as empty"
                        .to_owned(),
                ],
            ),
        }
    }

    /// Write the whole object back, temp file then rename.
    fn write_all(&self, map: &Map<String, Value>) -> (bool, Vec<String>) {
        let body = Value::Object(map.clone()).to_string();
        if let Some(parent) = self.path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return (
                    false,
                    vec![format!(
                        "crew roster: save could not create the store folder: {e}"
                    )],
                );
            }
        }
        let tmp = self.path.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, body) {
            return (
                false,
                vec![format!(
                    "crew roster: save could not write the store file: {e}"
                )],
            );
        }
        if let Err(e) = std::fs::rename(&tmp, &self.path) {
            let _ = std::fs::remove_file(&tmp);
            return (
                false,
                vec![format!(
                    "crew roster: save could not move the store file into place: {e}"
                )],
            );
        }
        (true, Vec::new())
    }

    fn crews_in(map: &Map<String, Value>) -> Vec<CrewRecord> {
        map.get("crews")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(CrewRecord::from_json).collect())
            .unwrap_or_default()
    }

    fn threads_in(map: &Map<String, Value>) -> BTreeMap<String, Vec<CrewEvent>> {
        let mut out = BTreeMap::new();
        if let Some(threads) = map.get("threads").and_then(Value::as_object) {
            for (thread_id, events) in threads {
                let list = events
                    .as_array()
                    .map(|items| items.iter().filter_map(CrewEvent::from_json).collect())
                    .unwrap_or_default();
                out.insert(thread_id.clone(), list);
            }
        }
        out
    }

    fn put_crews(map: &mut Map<String, Value>, crews: &[CrewRecord]) {
        map.insert(
            "crews".to_owned(),
            Value::Array(crews.iter().map(CrewRecord::to_json).collect()),
        );
    }

    fn put_threads(map: &mut Map<String, Value>, threads: &BTreeMap<String, Vec<CrewEvent>>) {
        let obj: Map<String, Value> = threads
            .iter()
            .map(|(id, events)| {
                (
                    id.clone(),
                    Value::Array(events.iter().map(CrewEvent::to_json).collect()),
                )
            })
            .collect();
        map.insert("threads".to_owned(), Value::Object(obj));
    }
}

impl CrewStore for JsonCrewStore {
    fn crew(&self, crew_id: &str) -> (Option<CrewRecord>, Vec<String>) {
        let (map, notes) = self.read_all();
        let found = Self::crews_in(&map).into_iter().find(|c| c.id == crew_id);
        (found, notes)
    }

    fn save_crew(&mut self, crew: &CrewRecord) -> (bool, Vec<String>) {
        let (mut map, mut notes) = self.read_all();
        let mut crews = Self::crews_in(&map);
        match crews.iter_mut().find(|c| c.id == crew.id) {
            Some(slot) => *slot = crew.clone(),
            None => crews.push(crew.clone()),
        }
        Self::put_crews(&mut map, &crews);
        let (ok, mut write_notes) = self.write_all(&map);
        notes.append(&mut write_notes);
        if ok {
            notes.push(format!(
                "crew_roster: crew {:?} saved with {} member(s)",
                crew.id,
                crew.member_ids.len()
            ));
        }
        (ok, notes)
    }
}

impl CrewThreadLog for JsonCrewStore {
    fn events(&self, thread_id: &str) -> (Vec<CrewEvent>, Vec<String>) {
        let (map, notes) = self.read_all();
        let threads = Self::threads_in(&map);
        (threads.get(thread_id).cloned().unwrap_or_default(), notes)
    }

    fn append_event(
        &mut self,
        thread_id: &str,
        event: &CrewEvent,
    ) -> (Option<CrewEvent>, Vec<String>) {
        let (mut map, mut notes) = self.read_all();
        let mut threads = Self::threads_in(&map);
        let list = threads.entry(thread_id.to_owned()).or_default();
        let mut stored = event.clone();
        stored.seq = list.len() as u64;
        list.push(stored.clone());
        Self::put_threads(&mut map, &threads);
        // Crews already in the file stay untouched: the map
        // still carries them, only "threads" changed.
        let (ok, mut write_notes) = self.write_all(&map);
        notes.append(&mut write_notes);
        if ok {
            (Some(stored), notes)
        } else {
            (None, notes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pa-crew-roster-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("crew-link.json")
    }

    fn crew(id: &str, members: &[&str]) -> CrewRecord {
        CrewRecord {
            id: id.to_owned(),
            name: format!("Crew {id}"),
            member_ids: members.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn event(kind: &str, actor: &str) -> CrewEvent {
        CrewEvent {
            seq: 999,
            kind: kind.to_owned(),
            actor_id: actor.to_owned(),
            target_id: String::new(),
            text: format!("{kind} by {actor}"),
            reason: String::new(),
            at_ms: 0,
        }
    }

    #[test]
    fn missing_file_reads_as_empty_without_a_note() {
        let store = JsonCrewStore::new(temp_store("missing"));
        let (found, notes) = store.crew("nope");
        assert!(found.is_none());
        assert!(notes.is_empty(), "{notes:?}");
        let (events, notes) = store.events("t1");
        assert!(events.is_empty());
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn corrupt_file_reads_as_empty_with_a_note() {
        let path = temp_store("corrupt");
        std::fs::write(&path, "not json").expect("write");
        let store = JsonCrewStore::new(path);
        let (found, notes) = store.crew("c1");
        assert!(found.is_none());
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn crew_save_and_read_back_round_trip() {
        let path = temp_store("crews");
        let mut store = JsonCrewStore::new(path.clone());
        let (ok, _) = store.save_crew(&crew("c1", &["rusty", "penny"]));
        assert!(ok);
        let (ok, _) = store.save_crew(&crew("c2", &["sarge"]));
        assert!(ok);
        // Replace in place, no duplicate record.
        let (ok, _) = store.save_crew(&crew("c1", &["rusty", "penny", "sarge"]));
        assert!(ok);
        let fresh = JsonCrewStore::new(path);
        let (found, _) = fresh.crew("c1");
        let found = found.expect("crew found");
        assert_eq!(found.member_ids.len(), 3);
        let (found2, _) = fresh.crew("c2");
        assert_eq!(found2.expect("crew2").member_ids, vec!["sarge".to_owned()]);
    }

    #[test]
    fn append_assigns_sequence_in_order_and_persists() {
        let path = temp_store("events");
        let mut store = JsonCrewStore::new(path.clone());
        let (first, _) = store.append_event("t1", &event("crew_join", "sarge"));
        let (second, _) = store.append_event("t1", &event("pull_in_request", "rusty"));
        let (other, _) = store.append_event("t2", &event("crew_join", "penny"));
        assert_eq!(first.expect("first").seq, 0);
        assert_eq!(second.expect("second").seq, 1);
        assert_eq!(other.expect("other thread").seq, 0);
        let fresh = JsonCrewStore::new(path);
        let (events, _) = fresh.events("t1");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, "crew_join");
        assert_eq!(events[1].seq, 1);
    }

    #[test]
    fn crews_and_threads_share_the_file_without_eating_each_other() {
        let path = temp_store("shared");
        let mut store = JsonCrewStore::new(path.clone());
        assert!(store.save_crew(&crew("c1", &["rusty"])).0);
        assert!(store
            .append_event("t1", &event("crew_join", "rusty"))
            .0
            .is_some());
        assert!(store.save_crew(&crew("c1", &["rusty", "penny"])).0);
        let fresh = JsonCrewStore::new(path);
        assert_eq!(fresh.events("t1").0.len(), 1);
        assert_eq!(
            fresh.crew("c1").0.expect("crew").member_ids,
            vec!["rusty".to_owned(), "penny".to_owned()]
        );
    }
}

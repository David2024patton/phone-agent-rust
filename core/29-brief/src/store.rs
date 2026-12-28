//! The brief store: one small JSON file holding the
//! last assembled brief and its date. This is the only
//! persistence the brief adds, and it exists for two of
//! the spec's rules: a brief is assembled once per day
//! (the stored date is the proof), and "since the last
//! brief" needs a watermark (the stored brief's assembly
//! time). Reassembly is a named action: the shell calls
//! the assembly again on purpose and saves over the
//! store; nothing here refreshes anything on its own.
//!
//! The store takes its file path from the caller, like
//! every store in the core. A missing file is a fresh
//! store. A corrupt file reads as a fresh store with a
//! note on the log callback, never a panic. Writes go to
//! a temp file and rename over the store, the pattern
//! the other on-disk stores in this app use.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Brief;

/// The stored state: the last assembled brief, or none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefStore {
    /// The last assembled brief, with its date and its
    /// assembly time as the next brief's watermark.
    #[serde(default)]
    pub last: Option<Brief>,
}

impl BriefStore {
    /// The watermark for "since the last brief": the
    /// last brief's assembly time, or 0 when no brief
    /// has ever been assembled.
    pub fn watermark_ms(&self) -> i64 {
        self.last.as_ref().map(|b| b.assembled_ms).unwrap_or(0)
    }

    /// The stored brief for one date, when the store
    /// holds a brief assembled for exactly that date.
    pub fn brief_for(&self, date: &str) -> Option<&Brief> {
        self.last.as_ref().filter(|b| b.date == date)
    }
}

/// Load the store from `path`. A missing or unreadable
/// file is a fresh store; a corrupt file is a fresh
/// store with a note on the log.
pub fn load_store(path: &Path, log: &dyn Fn(&str)) -> BriefStore {
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<BriefStore>(&text) {
            Ok(store) => store,
            Err(e) => {
                log(&format!(
                    "brief store: the store file did not parse ({e}), treating it as empty"
                ));
                BriefStore::default()
            }
        },
        Err(_) => BriefStore::default(),
    }
}

/// Save the store to `path`, through a temp file renamed
/// over it. Returns false with a note on the log when the
/// write fails; the in-memory state is the caller's to
/// keep either way.
pub fn save_store(path: &Path, store: &BriefStore, log: &dyn Fn(&str)) -> bool {
    let text = match serde_json::to_string(store) {
        Ok(text) => text,
        Err(e) => {
            log(&format!("brief store: the store did not serialize ({e})"));
            return false;
        }
    };
    let tmp: PathBuf = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, text) {
        log(&format!("brief store: the temp write failed ({e})"));
        return false;
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => true,
        Err(e) => {
            log(&format!("brief store: the rename into place failed ({e})"));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Brief;

    fn no_log(_: &str) {}

    fn sample_brief() -> Brief {
        Brief {
            date: "2026-12-26".to_owned(),
            pal_name: "Scout".to_owned(),
            lines: vec!["Nothing new since the last brief, and nothing is waiting.".to_owned()],
            speech_text: "Morning brief for 2026-12-26, from Scout.".to_owned(),
            starters: Vec::new(),
            empty: true,
            assembled_ms: 3_000,
        }
    }

    fn temp_store(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pa-brief-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        dir.join("brief.json")
    }

    #[test]
    fn store_round_trip_and_watermark() {
        let path = temp_store("roundtrip");
        let missing = load_store(&path, &no_log);
        assert_eq!(missing, BriefStore::default());
        assert_eq!(missing.watermark_ms(), 0);
        let store = BriefStore {
            last: Some(sample_brief()),
        };
        assert!(save_store(&path, &store, &no_log));
        let back = load_store(&path, &no_log);
        assert_eq!(back, store);
        assert_eq!(back.watermark_ms(), 3_000);
        assert!(back.brief_for("2026-12-26").is_some());
        assert!(back.brief_for("2026-12-27").is_none());
    }

    #[test]
    fn corrupt_store_reads_as_fresh() {
        let path = temp_store("corrupt");
        std::fs::write(&path, "{not json").expect("write");
        let store = load_store(&path, &no_log);
        assert_eq!(store, BriefStore::default());
    }
}

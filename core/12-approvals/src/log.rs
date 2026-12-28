//! The approval log: an append-only store of approval
//! records in one JSON file the caller roots under the app
//! files dir.
//!
//! ```json
//! {"records": [ApprovalRecord]}
//! ```
//!
//! Records are only ever appended. A record that cannot be
//! read back is dropped on load with a note, never a panic.

use std::path::Path;

use serde_json::{json, Value};

use crate::record::ApprovalRecord;
use crate::store_io::{parse_object, read_text, write_atomic};

const TAG: &str = "approval log";

/// The append-only in-memory log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApprovalLog {
    records: Vec<ApprovalRecord>,
}

impl ApprovalLog {
    /// An empty log.
    pub fn new() -> ApprovalLog {
        ApprovalLog {
            records: Vec::new(),
        }
    }

    /// A log carrying the given records, in order.
    pub fn from_records(records: Vec<ApprovalRecord>) -> ApprovalLog {
        ApprovalLog { records }
    }

    /// Append one record. The log never edits or removes.
    pub fn append(&mut self, record: ApprovalRecord) {
        self.records.push(record);
    }

    /// Every record, oldest first.
    pub fn records(&self) -> &[ApprovalRecord] {
        &self.records
    }

    /// How many records the log holds.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// True when the log holds nothing.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

/// A loaded log plus the plain words reasons collected while
/// loading. The caller logs every reason through the diag
/// channel.
pub struct LoadedLog {
    /// The loaded log.
    pub log: ApprovalLog,
    /// Plain words reasons to log; empty on a clean load.
    pub notes: Vec<String>,
}

/// Load the approval log at `path`. Never panics; every
/// failure reads as an empty log plus a note saying why.
pub fn load(path: &Path) -> LoadedLog {
    let mut notes = Vec::new();
    let empty = |notes: Vec<String>| LoadedLog {
        log: ApprovalLog::new(),
        notes,
    };
    let Some(text) = read_text(path, TAG, &mut notes) else {
        return empty(notes);
    };
    let Some(parsed) = parse_object(&text, TAG, &mut notes) else {
        return empty(notes);
    };
    let raw = parsed
        .get("records")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut records = Vec::new();
    for item in &raw {
        match serde_json::from_value::<ApprovalRecord>(item.clone()) {
            Ok(record) => records.push(record),
            Err(_) => notes.push(
                "approvals: one approval log record could not be read, so it was dropped"
                    .to_owned(),
            ),
        }
    }
    LoadedLog {
        log: ApprovalLog::from_records(records),
        notes,
    }
}

/// The approval log state JSON the shell renders: every
/// record, oldest first.
pub fn state_json(path: &Path) -> (String, Vec<String>) {
    let loaded = load(path);
    let state = json!({ "records": loaded.log.records() });
    (state.to_string(), loaded.notes)
}

/// Persist the whole log. Returns whether the file landed,
/// plus the reasons to log.
pub fn save(path: &Path, log: &ApprovalLog) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let body = json!({ "records": log.records() }).to_string();
    let ok = write_atomic(path, &body, TAG, &mut notes);
    (ok, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Decision;
    use crate::store_io::temp_store;

    fn record(id: &str) -> ApprovalRecord {
        ApprovalRecord {
            id: id.to_owned(),
            tool: "send_message".to_owned(),
            stage: 1,
            payload_hash: "0123456789abcdef".to_owned(),
            recipient: "mom@example.com".to_owned(),
            decision: Decision::Allow,
            rung: 1,
            at_unix: 1_700_000_000,
        }
    }

    #[test]
    fn missing_store_reads_as_empty_with_a_note() {
        let path = temp_store("log-missing", "approvals.json");
        let loaded = load(&path);
        assert!(loaded.log.is_empty());
        assert_eq!(loaded.notes.len(), 1);
    }

    #[test]
    fn log_round_trips_through_save_load_and_state() {
        let path = temp_store("log-roundtrip", "approvals.json");
        let mut log = ApprovalLog::new();
        log.append(record("r1"));
        log.append(record("r2"));
        let (ok, notes) = save(&path, &log);
        assert!(ok, "save notes: {notes:?}");
        let loaded = load(&path);
        assert_eq!(loaded.log.len(), 2);
        assert_eq!(loaded.log.records()[1].id, "r2");
        let (text, _) = state_json(&path);
        let v: Value = serde_json::from_str(&text).expect("state parses");
        assert_eq!(v["records"].as_array().expect("records").len(), 2);
        assert_eq!(v["records"][0]["decision"], json!("allow"));
    }

    #[test]
    fn corrupt_store_and_bad_records_degrade_with_notes() {
        let path = temp_store("log-corrupt", "approvals.json");
        std::fs::write(&path, "not json").expect("write");
        let loaded = load(&path);
        assert!(loaded.log.is_empty());
        assert!(!loaded.notes.is_empty());
        std::fs::write(
            &path,
            json!({"records": [record("good"), {"id": 3}]}).to_string(),
        )
        .expect("write");
        let loaded = load(&path);
        assert_eq!(loaded.log.len(), 1);
        assert_eq!(loaded.notes.len(), 1);
    }
}

//! Answer versions persistence (KG3, 0.36.65): one JSON file
//! per stored version of one turn's answer.
//!
//! Regenerating a reply keeps the answer it replaces. The
//! store is pure logic over a root directory (the caller
//! passes the app files dir joined with "versions"; the JNI
//! wiring in `crate::versions_jni` does that join). Each
//! record lives at `<root>/<id>.json` with the shape:
//!
//! ```json
//! {"id": "...", "threadId": "...", "groupKey": 0,
//!  "text": "...", "stamp": "...", "answeredMs": 0,
//!  "current": false}
//! ```
//!
//! A turn's versions share a group: `groupKey` is the
//! timestamp of the user message that asked the question
//! (the turn's identity in the thread store). `id` is
//! caller-built from the thread id and the answer's own
//! timestamp (`<threadId>-<answeredMs>`), so storing the
//! same answer twice upserts one record. Ids obey the same
//! safety rule as saved-answer ids: non-empty, at most 64
//! chars, only `[A-Za-z0-9_-]`.
//!
//! The `stamp` is the per-reply model stamp captured when
//! that version was produced (the 0.36.61 ServedStamp law):
//! the line that names the model that actually answered.
//! It is stored with the version, never recomputed, so a
//! version produced by a different model keeps its own
//! stamp when the switcher renders it later. A version
//! archived from a reply stored before stamps existed
//! carries an empty stamp and renders no model line, the
//! same honest rule the thread render follows.
//!
//! Exactly one record per group may carry `current: true`:
//! the version the thread itself currently holds. Archiving
//! moves the old current record into the archived set; a
//! fresh reply becomes the new current through
//! `set_current`. `list` hands back one group's records,
//! oldest first, current included, so the shell can build
//! the switcher order from one read. A corrupt or
//! unreadable record file is skipped by `list`, never
//! fatal, and the skip is logged through the app
//! diagnostics channel (`crate::state::diag_log`), the
//! same pattern `crate::saved` uses. A missing root reads
//! as an empty list.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Longest version id the store accepts.
const MAX_ID_LEN: usize = 64;
/// File suffix for a stored record.
const RECORD_SUFFIX: &str = ".json";
/// Suffix of the temp file a save writes before the rename.
const TMP_SUFFIX: &str = ".json.tmp";

/// Whether `id` is safe to use as a file name: non-empty, at
/// most `MAX_ID_LEN` chars, only `[A-Za-z0-9_-]`. Anything
/// else (path separators, dots, spaces) is rejected by
/// every entry point, so a record id can never escape the
/// root directory.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The path of record `id` inside `root`.
fn record_path(root: &Path, id: &str) -> PathBuf {
    root.join(format!("{id}{RECORD_SUFFIX}"))
}

/// Read and parse one record file. `None` when the file is
/// unreadable or its contents are not a JSON object.
fn read_record(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.is_object().then_some(value)
}

/// Every readable record under `root`, in file order.
/// Corrupt files are skipped and each skip is logged.
fn read_all(root: &Path) -> Vec<Value> {
    let mut records: Vec<Value> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(RECORD_SUFFIX) {
                continue;
            }
            match read_record(&path) {
                Some(record) => records.push(record),
                None => crate::state::diag_log(&format!(
                    "versions: skipping unreadable version file {name}"
                )),
            }
        }
    }
    records
}

/// Write one record atomically: `<id>.json.tmp` first, then
/// a rename over `<id>.json`, so a crash mid-save never
/// leaves a torn record file. False when the write failed,
/// with the reason logged.
fn write_record(root: &Path, record: &Value) -> bool {
    let Some(id) = record.get("id").and_then(Value::as_str) else {
        crate::state::diag_log("versions: write refused a record with no string id");
        return false;
    };
    if !valid_id(id) {
        crate::state::diag_log(&format!("versions: write refused invalid id {id:?}"));
        return false;
    }
    if let Err(e) = std::fs::create_dir_all(root) {
        crate::state::diag_log(&format!("versions: root create failed: {e}"));
        return false;
    }
    let tmp = root.join(format!("{id}{TMP_SUFFIX}"));
    let body = record.to_string();
    if let Err(e) = std::fs::write(&tmp, body.as_bytes()) {
        crate::state::diag_log(&format!("versions: write failed for {id}: {e}"));
        return false;
    }
    if let Err(e) = std::fs::rename(&tmp, record_path(root, id)) {
        crate::state::diag_log(&format!("versions: rename failed for {id}: {e}"));
        return false;
    }
    true
}

/// The records of one group (one thread, one turn), oldest
/// first by `answeredMs`, as a JSON array string. The
/// current version is included, flagged `current: true`.
/// A missing root or an unknown group reads as an empty
/// array.
pub fn list(root: &Path, thread_id: &str, group_key: i64) -> String {
    let mut records: Vec<Value> = read_all(root)
        .into_iter()
        .filter(|r| {
            r.get("threadId").and_then(Value::as_str) == Some(thread_id)
                && r.get("groupKey").and_then(Value::as_i64) == Some(group_key)
        })
        .collect();
    records.sort_by_key(|r| r.get("answeredMs").and_then(Value::as_i64).unwrap_or(0));
    Value::Array(records).to_string()
}

/// Store one version record from its full JSON text (upsert
/// by `id`). Validates that the text parses to an object
/// with a safe string `id`, a string `threadId`, a numeric
/// `groupKey`, and a string `text`. A record stored with
/// `current: true` clears the flag on every other record
/// of its group first, so a group never holds two currents.
pub fn save(root: &Path, json_text: &str) -> bool {
    let parsed: Value = match serde_json::from_str(json_text) {
        Ok(v) => v,
        Err(e) => {
            crate::state::diag_log(&format!("versions: save rejected unparseable JSON: {e}"));
            return false;
        }
    };
    let Some(id) = parsed.get("id").and_then(Value::as_str) else {
        crate::state::diag_log("versions: save rejected JSON with no string id");
        return false;
    };
    if !valid_id(id) {
        crate::state::diag_log(&format!("versions: save rejected invalid id {id:?}"));
        return false;
    }
    if parsed.get("threadId").and_then(Value::as_str).is_none() {
        crate::state::diag_log(&format!(
            "versions: save rejected record {id} with no string threadId"
        ));
        return false;
    }
    if parsed.get("groupKey").and_then(Value::as_i64).is_none() {
        crate::state::diag_log(&format!(
            "versions: save rejected record {id} with no numeric groupKey"
        ));
        return false;
    }
    if parsed.get("text").and_then(Value::as_str).is_none() {
        crate::state::diag_log(&format!(
            "versions: save rejected record {id} with no string text"
        ));
        return false;
    }
    if parsed.get("current").and_then(Value::as_bool) == Some(true) {
        clear_current(
            root,
            parsed.get("threadId").and_then(Value::as_str).unwrap_or(""),
            parsed.get("groupKey").and_then(Value::as_i64).unwrap_or(0),
            id,
        );
    }
    write_record(root, &parsed)
}

/// Clear the `current` flag on every record of one group
/// except `keep_id`. Each changed record is rewritten; a
/// record that cannot be rewritten is logged and left, so
/// the failure is visible instead of silent.
fn clear_current(root: &Path, thread_id: &str, group_key: i64, keep_id: &str) {
    for mut record in read_all(root) {
        let same_group = record.get("threadId").and_then(Value::as_str) == Some(thread_id)
            && record.get("groupKey").and_then(Value::as_i64) == Some(group_key);
        let is_other = record.get("id").and_then(Value::as_str) != Some(keep_id);
        let is_current = record.get("current").and_then(Value::as_bool) == Some(true);
        if same_group && is_other && is_current {
            record["current"] = Value::Bool(false);
            write_record(root, &record);
        }
    }
}

/// Mark one stored version as its group's current version
/// (the switcher picked it, so the thread now holds it),
/// clearing the flag everywhere else in the group. False
/// when the record does not exist.
pub fn set_current(root: &Path, id: &str) -> bool {
    if !valid_id(id) {
        crate::state::diag_log(&format!("versions: set_current refused invalid id {id:?}"));
        return false;
    }
    let Some(mut record) = read_record(&record_path(root, id)) else {
        crate::state::diag_log(&format!("versions: set_current found no record {id}"));
        return false;
    };
    record["current"] = Value::Bool(true);
    let thread_id = record
        .get("threadId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let group_key = record.get("groupKey").and_then(Value::as_i64).unwrap_or(0);
    clear_current(root, &thread_id, group_key, id);
    write_record(root, &record)
}

/// Archive one answer that is about to be replaced: store
/// it as a non-current record of its group, then prune the
/// group to `max_per_turn` records (the caller's current
/// version counts toward the cap), dropping the oldest
/// archived records first. The current record is never
/// pruned. A `max_per_turn` of 0 keeps nothing archived.
/// False when the record itself could not be stored.
pub fn archive(root: &Path, json_text: &str, max_per_turn: u64) -> bool {
    let mut parsed: Value = match serde_json::from_str(json_text) {
        Ok(v) => v,
        Err(e) => {
            crate::state::diag_log(&format!("versions: archive rejected unparseable JSON: {e}"));
            return false;
        }
    };
    // An archived record is by definition not the current
    // one anymore, whatever the caller passed.
    parsed["current"] = Value::Bool(false);
    if !save(root, &parsed.to_string()) {
        return false;
    }
    let thread_id = parsed
        .get("threadId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let group_key = parsed.get("groupKey").and_then(Value::as_i64).unwrap_or(0);
    prune(root, &thread_id, group_key, max_per_turn);
    true
}

/// Drop a group's oldest archived records until the group
/// holds at most `max_per_turn` records. The current
/// record always survives.
fn prune(root: &Path, thread_id: &str, group_key: i64, max_per_turn: u64) {
    let listed = list(root, thread_id, group_key);
    let Ok(Value::Array(records)) = serde_json::from_str::<Value>(&listed) else {
        return;
    };
    let mut excess = records.len().saturating_sub(max_per_turn as usize);
    for record in &records {
        if excess == 0 {
            break;
        }
        if record.get("current").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(id) = record.get("id").and_then(Value::as_str) {
            if delete(root, id) {
                excess -= 1;
            }
        }
    }
    if excess > 0 {
        crate::state::diag_log(&format!(
            "versions: prune left {excess} record(s) over the cap for thread {thread_id}"
        ));
    }
}

/// Remove one version record; true when a file was removed.
pub fn delete(root: &Path, id: &str) -> bool {
    if !valid_id(id) {
        crate::state::diag_log(&format!("versions: delete refused invalid id {id:?}"));
        return false;
    }
    match std::fs::remove_file(record_path(root, id)) {
        Ok(()) => true,
        Err(e) => {
            crate::state::diag_log(&format!("versions: delete failed for {id}: {e}"));
            false
        }
    }
}

/// Remove every version record of one thread (the thread
/// itself was deleted). Returns how many records went.
pub fn delete_thread(root: &Path, thread_id: &str) -> u64 {
    let mut removed = 0u64;
    for record in read_all(root) {
        if record.get("threadId").and_then(Value::as_str) == Some(thread_id) {
            if let Some(id) = record.get("id").and_then(Value::as_str) {
                if delete(root, id) {
                    removed += 1;
                }
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("pa-versions-test-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn record(id: &str, group: i64, text: &str, stamp: &str, ms: i64, current: bool) -> String {
        json!({
            "id": id, "threadId": "t100", "groupKey": group,
            "text": text, "stamp": stamp, "answeredMs": ms,
            "current": current
        })
        .to_string()
    }

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).expect("store output parses")
    }

    #[test]
    fn save_list_round_trip_keeps_each_versions_own_stamp() {
        let root = unique_temp_dir("stamps");
        assert!(save(
            &root,
            &record(
                "t100-2000",
                1000,
                "from the api",
                "AlphaSi · API",
                2000,
                false
            )
        ));
        assert!(save(
            &root,
            &record(
                "t100-3000",
                1000,
                "from the phone",
                "Qwen3.5-0.8B Q4_K_M · Local",
                3000,
                true
            )
        ));
        let listed = parse(&list(&root, "t100", 1000));
        assert_eq!(listed.as_array().map(Vec::len), Some(2));
        assert_eq!(listed[0]["stamp"], "AlphaSi · API");
        assert_eq!(listed[1]["stamp"], "Qwen3.5-0.8B Q4_K_M · Local");
        assert_eq!(listed[1]["current"], true);
        // Another turn's group and another thread read empty.
        assert_eq!(
            parse(&list(&root, "t100", 9999)).as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(
            parse(&list(&root, "t200", 1000)).as_array().map(Vec::len),
            Some(0)
        );
    }

    #[test]
    fn saving_a_new_current_clears_the_old_one() {
        let root = unique_temp_dir("current");
        assert!(save(
            &root,
            &record("t100-2000", 1000, "one", "A", 2000, true)
        ));
        assert!(save(
            &root,
            &record("t100-3000", 1000, "two", "B", 3000, true)
        ));
        let listed = parse(&list(&root, "t100", 1000));
        assert_eq!(listed[0]["current"], false);
        assert_eq!(listed[1]["current"], true);
    }

    #[test]
    fn set_current_moves_the_flag_to_the_picked_version() {
        let root = unique_temp_dir("setcurrent");
        assert!(save(
            &root,
            &record("t100-2000", 1000, "one", "A", 2000, false)
        ));
        assert!(save(
            &root,
            &record("t100-3000", 1000, "two", "B", 3000, true)
        ));
        assert!(set_current(&root, "t100-2000"));
        let listed = parse(&list(&root, "t100", 1000));
        assert_eq!(listed[0]["current"], true);
        assert_eq!(listed[1]["current"], false);
        assert!(!set_current(&root, "t100-9999"));
    }

    #[test]
    fn archive_prunes_oldest_archived_and_never_the_current() {
        let root = unique_temp_dir("prune");
        assert!(save(
            &root,
            &record("t100-4000", 1000, "live", "C", 4000, true)
        ));
        for ms in [1000_i64, 2000, 3000] {
            assert!(archive(
                &root,
                &record(&format!("t100-{ms}"), 1000, "old", "A", ms, true),
                3
            ));
        }
        let listed = parse(&list(&root, "t100", 1000));
        let kept: Vec<i64> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["answeredMs"].as_i64().unwrap())
            .collect();
        // Cap 3 with the current at 4000: the two newest
        // archived survive, the oldest (1000) is dropped.
        assert_eq!(kept, vec![2000, 3000, 4000]);
    }

    #[test]
    fn archive_with_zero_cap_keeps_only_the_current() {
        let root = unique_temp_dir("zerocap");
        assert!(save(
            &root,
            &record("t100-2000", 1000, "live", "C", 2000, true)
        ));
        assert!(archive(
            &root,
            &record("t100-1000", 1000, "old", "A", 1000, false),
            0
        ));
        let listed = parse(&list(&root, "t100", 1000));
        assert_eq!(listed.as_array().map(Vec::len), Some(1));
        assert_eq!(listed[0]["current"], true);
    }

    #[test]
    fn save_rejects_unsafe_ids_and_missing_fields() {
        let root = unique_temp_dir("reject");
        assert!(!save(&root, &record("../escape", 1000, "x", "A", 1, false)));
        assert!(!save(
            &root,
            &record("t100-1", 1000, "x", "A", 1, false).replace("\"text\"", "\"nope\"")
        ));
        assert!(!save(&root, "not json"));
        assert!(!delete(&root, "../escape"));
    }

    #[test]
    fn delete_thread_removes_only_that_threads_records() {
        let root = unique_temp_dir("delthread");
        assert!(save(
            &root,
            &record("t100-2000", 1000, "one", "A", 2000, false)
        ));
        let other = json!({
            "id": "t200-2000", "threadId": "t200", "groupKey": 1000,
            "text": "two", "stamp": "B", "answeredMs": 2000,
            "current": false
        })
        .to_string();
        assert!(save(&root, &other));
        assert_eq!(delete_thread(&root, "t100"), 1);
        assert_eq!(
            parse(&list(&root, "t100", 1000)).as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(
            parse(&list(&root, "t200", 1000)).as_array().map(Vec::len),
            Some(1)
        );
    }
}

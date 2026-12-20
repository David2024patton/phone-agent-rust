//! Saved answers persistence: one JSON file per saved answer.
//!
//! The store is pure logic over a root directory (the caller
//! passes the app files dir joined with "saved"; the JNI
//! wiring in `crate::saved_jni` does that join). Each record
//! lives at `<root>/<id>.json` with the shape:
//!
//! ```json
//! {"id": "...", "threadId": "...", "threadTitle": "...",
//!  "text": "...", "answeredMs": 0, "savedMs": 0}
//! ```
//!
//! The `id` is caller-built from the thread id and the
//! message timestamp (`<threadId>-<answeredMs>`), so saving
//! the same answer twice upserts one record instead of
//! duplicating it. Ids obey the same safety rule as thread
//! ids: non-empty, at most 64 chars, only `[A-Za-z0-9_-]`.
//!
//! Records are small, so `list` hands back the full records
//! (there is no separate summary shape), sorted by `savedMs`
//! descending. A corrupt or unreadable record file is skipped
//! by `list`, never fatal, and the skip is logged through the
//! app diagnostics channel (`crate::state::diag_log`), the
//! same pattern `crate::threads` uses. A missing root reads
//! as an empty list.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Longest saved-answer id the store accepts.
const MAX_ID_LEN: usize = 64;
/// File suffix for a stored record.
const RECORD_SUFFIX: &str = ".json";
/// Suffix of the temp file a save writes before the rename.
const TMP_SUFFIX: &str = ".json.tmp";

/// Whether `id` is safe to use as a file name: non-empty, at
/// most `MAX_ID_LEN` chars, only `[A-Za-z0-9_-]`. Anything else
/// (path separators, dots, spaces) is rejected by every entry
/// point, so a record id can never escape the root directory.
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

/// The full records of every readable saved answer under
/// `root`, as a JSON array string sorted by `savedMs`
/// descending. A missing root reads as an empty array.
/// Corrupt or unreadable record files are skipped, and each
/// skip is logged.
pub fn list(root: &Path) -> String {
    let mut records: Vec<Value> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(RECORD_SUFFIX) {
                continue;
            }
            match read_record(&path) {
                Some(record) => records.push(record),
                None => skipped.push(name),
            }
        }
    }
    for name in &skipped {
        crate::state::diag_log(&format!("saved: skipping unreadable saved file {name}"));
    }
    records
        .sort_by_key(|r| std::cmp::Reverse(r.get("savedMs").and_then(Value::as_i64).unwrap_or(0)));
    Value::Array(records).to_string()
}

/// Store one saved answer from its full JSON text (upsert by
/// `id`). Validates that the text parses to an object with a
/// safe string `id`, a string `text`, and a `threadId`
/// present, creates `root` when absent, and writes atomically:
/// `<id>.json.tmp` first, then a rename over `<id>.json`, so a
/// crash mid-save never leaves a torn record file.
pub fn save(root: &Path, json_text: &str) -> bool {
    let parsed: Value = match serde_json::from_str(json_text) {
        Ok(v) => v,
        Err(e) => {
            crate::state::diag_log(&format!("saved: save rejected unparseable JSON: {e}"));
            return false;
        }
    };
    let Some(id) = parsed.get("id").and_then(Value::as_str) else {
        crate::state::diag_log("saved: save rejected JSON with no string id");
        return false;
    };
    if !valid_id(id) {
        crate::state::diag_log(&format!("saved: save rejected invalid id {id:?}"));
        return false;
    }
    if parsed.get("text").and_then(Value::as_str).is_none() {
        crate::state::diag_log(&format!(
            "saved: save rejected record {id} with no string text"
        ));
        return false;
    }
    if parsed.get("threadId").and_then(Value::as_str).is_none() {
        crate::state::diag_log(&format!(
            "saved: save rejected record {id} with no threadId"
        ));
        return false;
    }
    if let Err(e) = std::fs::create_dir_all(root) {
        crate::state::diag_log(&format!("saved: save could not create root dir: {e}"));
        return false;
    }
    let tmp_path = root.join(format!("{id}{TMP_SUFFIX}"));
    if let Err(e) = std::fs::write(&tmp_path, json_text) {
        crate::state::diag_log(&format!("saved: save could not write {id}: {e}"));
        return false;
    }
    if let Err(e) = std::fs::rename(&tmp_path, record_path(root, id)) {
        crate::state::diag_log(&format!("saved: save could not rename {id}: {e}"));
        let _ = std::fs::remove_file(&tmp_path);
        return false;
    }
    true
}

/// Delete the saved answer `id`. True when a file was
/// removed; false for an invalid id or a record that is not
/// there.
pub fn delete(root: &Path, id: &str) -> bool {
    if !valid_id(id) {
        crate::state::diag_log(&format!("saved: delete rejected invalid id {id:?}"));
        return false;
    }
    match std::fs::remove_file(record_path(root, id)) {
        Ok(()) => true,
        Err(e) => {
            crate::state::diag_log(&format!("saved: delete of {id} failed: {e}"));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A unique empty subdirectory of the system temp dir, made
    /// with std only, following the threads test pattern. Each
    /// test gets its own so they can run in parallel.
    fn unique_temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pa-saved-test-{}-{tag}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create unique temp dir");
        dir
    }

    fn record_json(id: &str, text: &str, saved_ms: i64) -> String {
        json!({
            "id": id,
            "threadId": "t100",
            "threadTitle": "Chat t100",
            "text": text,
            "answeredMs": 4000,
            "savedMs": saved_ms,
        })
        .to_string()
    }

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).expect("store output is valid JSON")
    }

    #[test]
    fn save_list_round_trip() {
        let root = unique_temp_dir("roundtrip");
        assert!(save(&root, &record_json("t100-4000", "the answer", 5000)));
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], "t100-4000");
        assert_eq!(items[0]["threadId"], "t100");
        assert_eq!(items[0]["threadTitle"], "Chat t100");
        assert_eq!(items[0]["text"], "the answer");
        assert_eq!(items[0]["answeredMs"], 4000);
        assert_eq!(items[0]["savedMs"], 5000);
        // The temp file is gone after the rename.
        assert!(!root.join("t100-4000.json.tmp").exists());
        assert!(root.join("t100-4000.json").exists());
    }

    #[test]
    fn save_creates_a_missing_root() {
        let base = unique_temp_dir("createroot");
        let root = base.join("saved");
        assert!(save(&root, &record_json("s1", "x", 1)));
        assert_eq!(parse(&list(&root)).as_array().expect("array").len(), 1);
    }

    #[test]
    fn upsert_same_id_keeps_one_record_and_updates_it() {
        let root = unique_temp_dir("upsert");
        assert!(save(&root, &record_json("t100-4000", "first text", 5000)));
        assert!(save(&root, &record_json("t100-4000", "second text", 9000)));
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["text"], "second text");
        assert_eq!(items[0]["savedMs"], 9000);
    }

    #[test]
    fn list_orders_by_saved_ms_desc() {
        let root = unique_temp_dir("listorder");
        assert!(save(&root, &record_json("a-1", "oldest", 100)));
        assert!(save(&root, &record_json("b-2", "newest", 300)));
        assert!(save(&root, &record_json("c-3", "middle", 200)));
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["id"], "b-2");
        assert_eq!(items[1]["id"], "c-3");
        assert_eq!(items[2]["id"], "a-1");
    }

    #[test]
    fn list_of_a_missing_root_is_an_empty_array() {
        let base = unique_temp_dir("listmissing");
        assert_eq!(list(&base.join("no-such-dir")), "[]");
    }

    #[test]
    fn delete_removes_the_record() {
        let root = unique_temp_dir("delete");
        assert!(save(&root, &record_json("s9", "x", 9)));
        assert!(delete(&root, "s9"));
        assert_eq!(list(&root), "[]");
        assert!(!delete(&root, "s9"), "second delete finds nothing");
    }

    #[test]
    fn invalid_ids_are_rejected_everywhere() {
        let root = unique_temp_dir("badids");
        for bad in ["../x", "..", "a/b", "a b", "", "a.json", &"x".repeat(65)] {
            assert!(!delete(&root, bad), "delete must reject {bad:?}");
            let body = record_json(bad, "x", 1);
            assert!(!save(&root, &body), "save must reject {bad:?}");
        }
        assert_eq!(list(&root), "[]");
        // Nothing escaped the root: no file landed beside it.
        assert!(!root
            .parent()
            .expect("temp root has a parent")
            .join("x.json")
            .exists());
    }

    #[test]
    fn save_rejects_bad_shapes() {
        let root = unique_temp_dir("badshapes");
        assert!(!save(&root, "not json"));
        assert!(!save(&root, r#"{"text":"no id","threadId":"t1"}"#));
        assert!(!save(&root, r#"{"id":"ok","threadId":"t1"}"#));
        assert!(!save(&root, r#"{"id":"ok","text":"hi"}"#));
        assert!(!save(&root, r#"{"id":"ok","text":7,"threadId":"t1"}"#));
        assert_eq!(list(&root), "[]");
    }

    #[test]
    fn corrupt_file_is_skipped_by_list_but_good_files_still_list() {
        let root = unique_temp_dir("corrupt");
        assert!(save(&root, &record_json("good-1", "hey", 42)));
        std::fs::write(root.join("broken.json"), "{not json").expect("plant corrupt file");
        std::fs::write(root.join("array.json"), "[1,2,3]").expect("plant non-object file");
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], "good-1");
        assert_eq!(items[0]["text"], "hey");
    }
}

//! Conversation persistence: one JSON file per chat thread.
//!
//! The store is pure logic over a root directory (the caller
//! passes the app files dir joined with "threads"; the JNI
//! wiring in `crate::threads_jni` does that join). Each thread
//! lives at `<root>/<id>.json` with the shape:
//!
//! ```json
//! {"id": "...", "title": "...", "createdMs": 0, "updatedMs": 0,
//!  "modelFile": "...", "archived": false,
//!  "messages": [{"role": "user", "text": "...", "tsMs": 0}]}
//! ```
//!
//! `archived` is part of the record from the archive feature on:
//! summaries carry it so the Java face can split the main lists
//! from the archived list without loading message bodies. A
//! thread file written before the flag existed has no `archived`
//! key and reads as not archived.
//!
//! The same rule covers the fields added with the organization
//! pass: `pinned` (bool, default false), `providerId` and
//! `modelId` (strings, default empty; a per-thread model
//! override, empty meaning the app default). Summaries carry
//! all three with those defaults when the keys are absent; the
//! full record round-trips them untouched through save/load,
//! as it does any other field.
//!
//! `list` hands back summaries only (no message bodies beyond
//! the last text), sorted newest first. A corrupt or unreadable
//! thread file is skipped by `list`, never fatal, and the skip
//! is logged through the app diagnostics channel
//! (`crate::state::diag_log`, the channel every app-core module
//! uses) so the loss is diagnosable from the diag log.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// Longest thread id the store accepts.
const MAX_ID_LEN: usize = 64;
/// File suffix for a stored thread.
const THREAD_SUFFIX: &str = ".json";
/// Suffix of the temp file a save writes before the rename.
const TMP_SUFFIX: &str = ".json.tmp";

/// Whether `id` is safe to use as a file name: non-empty, at
/// most `MAX_ID_LEN` chars, only `[A-Za-z0-9_-]`. Anything else
/// (path separators, dots, spaces) is rejected by every entry
/// point, so a thread id can never escape the root directory.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The path of thread `id` inside `root`.
fn thread_path(root: &Path, id: &str) -> PathBuf {
    root.join(format!("{id}{THREAD_SUFFIX}"))
}

/// Read and parse one thread file. `None` when the file is
/// unreadable or its contents are not a JSON object; the caller
/// decides whether that is a skip (list) or a miss (load).
fn read_thread(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.is_object().then_some(value)
}

/// One summary object for `list`, from a parsed thread.
fn summary(thread: &Value) -> Value {
    let messages = thread
        .get("messages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let last_text = messages
        .last()
        .and_then(|m| m.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("");
    json!({
        "id": thread.get("id").and_then(Value::as_str).unwrap_or(""),
        "title": thread.get("title").and_then(Value::as_str).unwrap_or(""),
        "createdMs": thread.get("createdMs").and_then(Value::as_i64).unwrap_or(0),
        "updatedMs": thread.get("updatedMs").and_then(Value::as_i64).unwrap_or(0),
        "modelFile": thread.get("modelFile").and_then(Value::as_str).unwrap_or(""),
        "archived": thread.get("archived").and_then(Value::as_bool).unwrap_or(false),
        "pinned": thread.get("pinned").and_then(Value::as_bool).unwrap_or(false),
        "providerId": thread.get("providerId").and_then(Value::as_str).unwrap_or(""),
        "modelId": thread.get("modelId").and_then(Value::as_str).unwrap_or(""),
        "messageCount": messages.len(),
        "lastText": last_text,
    })
}

/// The summaries of every readable thread under `root`, as a
/// JSON array string sorted by `updatedMs` descending. A
/// missing root reads as an empty array. Corrupt or unreadable
/// thread files are skipped, and each skip is logged.
pub fn list(root: &Path) -> String {
    let mut summaries: Vec<Value> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(THREAD_SUFFIX) {
                continue;
            }
            match read_thread(&path) {
                Some(thread) => summaries.push(summary(&thread)),
                None => skipped.push(name),
            }
        }
    }
    for name in &skipped {
        crate::state::diag_log(&format!("threads: skipping unreadable thread file {name}"));
    }
    summaries.sort_by_key(|s| {
        std::cmp::Reverse(s.get("updatedMs").and_then(Value::as_i64).unwrap_or(0))
    });
    Value::Array(summaries).to_string()
}

/// The full JSON of thread `id`, or "" when the id is invalid,
/// the thread is missing, or its file does not parse.
pub fn load(root: &Path, id: &str) -> String {
    if !valid_id(id) {
        crate::state::diag_log(&format!("threads: load rejected invalid id {id:?}"));
        return String::new();
    }
    let path = thread_path(root, id);
    match std::fs::read_to_string(&path) {
        Ok(text) if serde_json::from_str::<Value>(&text).is_ok() => text,
        Ok(_) => {
            crate::state::diag_log(&format!(
                "threads: load found unparseable thread file {}",
                path.display()
            ));
            String::new()
        }
        Err(_) => String::new(),
    }
}

/// Store one thread from its full JSON text. Validates that the
/// text parses to an object with a safe `id` and a `messages`
/// array, creates `root` when absent, and writes atomically:
/// `<id>.json.tmp` first, then a rename over `<id>.json`, so a
/// crash mid-save never leaves a torn thread file.
pub fn save(root: &Path, json_text: &str) -> bool {
    let parsed: Value = match serde_json::from_str(json_text) {
        Ok(v) => v,
        Err(e) => {
            crate::state::diag_log(&format!("threads: save rejected unparseable JSON: {e}"));
            return false;
        }
    };
    let Some(id) = parsed.get("id").and_then(Value::as_str) else {
        crate::state::diag_log("threads: save rejected JSON with no string id");
        return false;
    };
    if !valid_id(id) {
        crate::state::diag_log(&format!("threads: save rejected invalid id {id:?}"));
        return false;
    }
    if parsed.get("messages").and_then(Value::as_array).is_none() {
        crate::state::diag_log(&format!(
            "threads: save rejected thread {id} with no messages array"
        ));
        return false;
    }
    if let Err(e) = std::fs::create_dir_all(root) {
        crate::state::diag_log(&format!("threads: save could not create root dir: {e}"));
        return false;
    }
    let tmp_path = root.join(format!("{id}{TMP_SUFFIX}"));
    if let Err(e) = std::fs::write(&tmp_path, json_text) {
        crate::state::diag_log(&format!("threads: save could not write {id}: {e}"));
        return false;
    }
    if let Err(e) = std::fs::rename(&tmp_path, thread_path(root, id)) {
        crate::state::diag_log(&format!("threads: save could not rename {id}: {e}"));
        let _ = std::fs::remove_file(&tmp_path);
        return false;
    }
    true
}

/// Delete thread `id`. True when a file was removed; false for
/// an invalid id or a thread that is not there.
pub fn delete(root: &Path, id: &str) -> bool {
    if !valid_id(id) {
        crate::state::diag_log(&format!("threads: delete rejected invalid id {id:?}"));
        return false;
    }
    match std::fs::remove_file(thread_path(root, id)) {
        Ok(()) => true,
        Err(e) => {
            crate::state::diag_log(&format!("threads: delete of {id} failed: {e}"));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A unique empty subdirectory of the system temp dir, made
    /// with std only, following the pa-diagnostics test pattern.
    /// Each test gets its own so they can run in parallel.
    fn unique_temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pa-threads-test-{}-{tag}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create unique temp dir");
        dir
    }

    fn thread_json(id: &str, updated_ms: i64, texts: &[&str]) -> String {
        let messages: Vec<Value> = texts
            .iter()
            .enumerate()
            .map(|(i, text)| {
                json!({
                    "role": if i % 2 == 0 { "user" } else { "assistant" },
                    "text": text,
                    "tsMs": updated_ms + i as i64,
                })
            })
            .collect();
        json!({
            "id": id,
            "title": format!("Chat {id}"),
            "createdMs": 1000,
            "updatedMs": updated_ms,
            "modelFile": "model.gguf",
            "messages": messages,
        })
        .to_string()
    }

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).expect("store output is valid JSON")
    }

    #[test]
    fn save_load_round_trip() {
        let root = unique_temp_dir("roundtrip");
        let body = thread_json("t100", 5000, &["hello", "hi there"]);
        assert!(save(&root, &body));
        let loaded = parse(&load(&root, "t100"));
        assert_eq!(loaded["id"], "t100");
        assert_eq!(loaded["title"], "Chat t100");
        assert_eq!(loaded["createdMs"], 1000);
        assert_eq!(loaded["updatedMs"], 5000);
        assert_eq!(loaded["modelFile"], "model.gguf");
        assert_eq!(loaded["messages"][0]["role"], "user");
        assert_eq!(loaded["messages"][0]["text"], "hello");
        assert_eq!(loaded["messages"][1]["role"], "assistant");
        assert_eq!(loaded["messages"][1]["text"], "hi there");
        // The temp file is gone after the rename.
        assert!(!root.join("t100.json.tmp").exists());
        assert!(root.join("t100.json").exists());
    }

    #[test]
    fn save_creates_a_missing_root() {
        let base = unique_temp_dir("createroot");
        let root = base.join("threads");
        assert!(save(&root, &thread_json("t1", 1, &[])));
        assert_eq!(parse(&load(&root, "t1"))["id"], "t1");
    }

    #[test]
    fn load_of_a_missing_thread_is_empty() {
        let root = unique_temp_dir("missing");
        assert_eq!(load(&root, "nope"), "");
    }

    #[test]
    fn list_orders_by_updated_desc_and_summarizes() {
        let root = unique_temp_dir("list");
        assert!(save(&root, &thread_json("old", 100, &["first", "second"])));
        assert!(save(&root, &thread_json("new", 300, &["only"])));
        assert!(save(&root, &thread_json("mid", 200, &[])));
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["id"], "new");
        assert_eq!(items[1]["id"], "mid");
        assert_eq!(items[2]["id"], "old");
        assert_eq!(items[0]["messageCount"], 1);
        assert_eq!(items[0]["lastText"], "only");
        assert_eq!(items[1]["messageCount"], 0);
        assert_eq!(items[1]["lastText"], "");
        assert_eq!(items[2]["messageCount"], 2);
        assert_eq!(items[2]["lastText"], "second");
        assert_eq!(items[2]["title"], "Chat old");
        assert_eq!(items[2]["createdMs"], 1000);
        assert_eq!(items[2]["updatedMs"], 100);
        assert_eq!(items[2]["modelFile"], "model.gguf");
    }

    fn thread_json_archived(id: &str, updated_ms: i64, archived: bool) -> String {
        json!({
            "id": id,
            "title": format!("Chat {id}"),
            "createdMs": 1000,
            "updatedMs": updated_ms,
            "modelFile": "model.gguf",
            "archived": archived,
            "messages": [],
        })
        .to_string()
    }

    #[test]
    fn archived_flag_round_trips_and_summarizes() {
        let root = unique_temp_dir("archived");
        assert!(save(&root, &thread_json_archived("arc", 700, true)));
        assert!(save(&root, &thread_json_archived("live", 800, false)));
        // The full record keeps the flag for load.
        assert_eq!(parse(&load(&root, "arc"))["archived"], true);
        assert_eq!(parse(&load(&root, "live"))["archived"], false);
        // And the summaries carry it, so the Java face can split
        // the main lists from the archived list.
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["id"], "live");
        assert_eq!(items[0]["archived"], false);
        assert_eq!(items[1]["id"], "arc");
        assert_eq!(items[1]["archived"], true);
    }

    fn thread_json_scoped(
        id: &str,
        updated_ms: i64,
        pinned: bool,
        provider_id: &str,
        model_id: &str,
    ) -> String {
        json!({
            "id": id,
            "title": format!("Chat {id}"),
            "createdMs": 1000,
            "updatedMs": updated_ms,
            "modelFile": "model.gguf",
            "pinned": pinned,
            "providerId": provider_id,
            "modelId": model_id,
            "messages": [],
        })
        .to_string()
    }

    #[test]
    fn scoped_fields_round_trip_and_summarize() {
        let root = unique_temp_dir("scoped");
        assert!(save(
            &root,
            &thread_json_scoped("scoped", 700, true, "prov-a", "model-a")
        ));
        // The full record keeps the new fields for load.
        let loaded = parse(&load(&root, "scoped"));
        assert_eq!(loaded["pinned"], true);
        assert_eq!(loaded["providerId"], "prov-a");
        assert_eq!(loaded["modelId"], "model-a");
        // And the summary carries them, so the Java face can
        // sort pinned threads and show the model override
        // without loading message bodies.
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["pinned"], true);
        assert_eq!(items[0]["providerId"], "prov-a");
        assert_eq!(items[0]["modelId"], "model-a");
    }

    #[test]
    fn missing_scoped_keys_summarize_the_defaults() {
        // Thread files written before the organization pass
        // carry none of the new keys; they summarize as not
        // pinned with no model override.
        let root = unique_temp_dir("legacyscoped");
        assert!(save(&root, &thread_json("legacy", 100, &["hey"])));
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["pinned"], false);
        assert_eq!(items[0]["providerId"], "");
        assert_eq!(items[0]["modelId"], "");
    }

    #[test]
    fn missing_archived_key_reads_as_not_archived() {
        // Thread files written before the flag existed carry no
        // "archived" key at all; they are live chats.
        let root = unique_temp_dir("legacyarchived");
        assert!(save(&root, &thread_json("legacy", 100, &["hey"])));
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["archived"], false);
    }

    #[test]
    fn list_of_a_missing_root_is_an_empty_array() {
        let base = unique_temp_dir("listmissing");
        assert_eq!(list(&base.join("no-such-dir")), "[]");
    }

    #[test]
    fn delete_removes_the_thread() {
        let root = unique_temp_dir("delete");
        assert!(save(&root, &thread_json("t9", 9, &["x"])));
        assert!(delete(&root, "t9"));
        assert_eq!(load(&root, "t9"), "");
        assert!(!delete(&root, "t9"), "second delete finds nothing");
    }

    #[test]
    fn invalid_ids_are_rejected_everywhere() {
        let root = unique_temp_dir("badids");
        for bad in ["../x", "..", "a/b", "a b", "", "a.json", &"x".repeat(65)] {
            assert_eq!(load(&root, bad), "", "load must reject {bad:?}");
            assert!(!delete(&root, bad), "delete must reject {bad:?}");
            let body = thread_json(bad, 1, &[]);
            assert!(!save(&root, &body), "save must reject {bad:?}");
        }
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
        assert!(!save(&root, r#"{"title":"no id","messages":[]}"#));
        assert!(!save(&root, r#"{"id":"ok","messages":"nope"}"#));
        assert!(!save(&root, r#"{"id":"ok"}"#));
        assert_eq!(list(&root), "[]");
    }

    #[test]
    fn corrupt_file_is_skipped_by_list_but_good_files_still_list() {
        let root = unique_temp_dir("corrupt");
        assert!(save(&root, &thread_json("good", 42, &["hey"])));
        std::fs::write(root.join("broken.json"), "{not json").expect("plant corrupt file");
        std::fs::write(root.join("array.json"), "[1,2,3]").expect("plant non-object file");
        let out = parse(&list(&root));
        let items = out.as_array().expect("list returns an array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], "good");
        assert_eq!(items[0]["lastText"], "hey");
        // And the corrupt file loads as missing, not as a panic.
        assert_eq!(load(&root, "broken"), "");
    }
}

//! Fork a turn into a new session (KG5).
//!
//! The original (SessionRepository.forkSession) forks from an
//! assistant message: a fresh session titled with the fork
//! prefix, the parent left untouched, and the conversation up
//! to the fork turn carried into the new session. Our thread
//! store is one JSON file per thread (see `crate::threads`), so
//! the fork is a pure copy: load the parent record, keep the
//! messages up to and including the target index, copy every
//! other thread field, and save under a new id. The parent file
//! is never written.
//!
//! Deliberate difference, recorded in DRIFT-0.36.67: the
//! original folds the earlier history into a compaction summary
//! and shows only the fork turn; this build carries the history
//! up to the target turn as visible messages, per the KG5 task
//! brief.
//!
//! Diagnostics: every outcome emits through
//! `crate::state::diag_log` (the channel that feeds the Beacon
//! collector) with event names and counts only, never message
//! text or titles.

use std::path::Path;

use serde_json::{json, Value};

use crate::threads;

/// The outcome of a fork attempt, so the JNI wire can hand the
/// Java face a plain result and tests can assert the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForkOutcome {
    /// The fork landed; carries the new thread id.
    Created(String),
    /// The fork switch is off in settings.
    Disabled,
    /// The parent id or the new id is not a safe thread id.
    InvalidId,
    /// The parent thread is missing or unreadable.
    ParentMissing,
    /// The target index is outside the parent's messages, or
    /// the target message is not an assistant reply.
    BadTarget,
    /// The new thread could not be written.
    SaveFailed,
}

/// The title a fork carries: the settings prefix plus the
/// parent title, unless the parent already starts with the
/// prefix (a fork of a fork keeps one prefix, as the original
/// does).
pub fn fork_title(parent_title: &str, prefix: &str) -> String {
    if prefix.is_empty() || parent_title.starts_with(prefix) {
        parent_title.to_string()
    } else {
        format!("{prefix}{parent_title}")
    }
}

/// Fork the thread `parent_id` at message `target_index` into a
/// new thread `new_id` stamped at `now_ms`. `prefix` and
/// `enabled` come from the named settings in core/01-config;
/// this function holds no literals of its own for them.
pub fn fork_thread(
    root: &Path,
    parent_id: &str,
    target_index: usize,
    new_id: &str,
    now_ms: i64,
    prefix: &str,
    enabled: bool,
) -> ForkOutcome {
    if !enabled {
        crate::state::diag_log("thread_fork.refused_disabled");
        return ForkOutcome::Disabled;
    }
    if parent_id.is_empty() || new_id.is_empty() {
        crate::state::diag_log("thread_fork.refused_invalid_id");
        return ForkOutcome::InvalidId;
    }
    let parent_text = threads::load(root, parent_id);
    if parent_text.is_empty() {
        crate::state::diag_log("thread_fork.refused_parent_missing");
        return ForkOutcome::ParentMissing;
    }
    let mut record: Value = match serde_json::from_str(&parent_text) {
        Ok(v) => v,
        Err(_) => {
            crate::state::diag_log("thread_fork.refused_parent_missing");
            return ForkOutcome::ParentMissing;
        }
    };
    let Some(messages) = record.get("messages").and_then(Value::as_array) else {
        crate::state::diag_log("thread_fork.refused_bad_target");
        return ForkOutcome::BadTarget;
    };
    let Some(target) = messages.get(target_index) else {
        crate::state::diag_log("thread_fork.refused_bad_target");
        return ForkOutcome::BadTarget;
    };
    if target.get("role").and_then(Value::as_str) != Some("assistant") {
        crate::state::diag_log("thread_fork.refused_bad_target");
        return ForkOutcome::BadTarget;
    }
    let kept: Vec<Value> = messages.iter().take(target_index + 1).cloned().collect();
    let kept_count = kept.len();
    let parent_title = record
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let Some(object) = record.as_object_mut() else {
        crate::state::diag_log("thread_fork.refused_parent_missing");
        return ForkOutcome::ParentMissing;
    };
    object.insert("id".to_string(), json!(new_id));
    object.insert(
        "title".to_string(),
        json!(fork_title(&parent_title, prefix)),
    );
    object.insert("createdMs".to_string(), json!(now_ms));
    object.insert("updatedMs".to_string(), json!(now_ms));
    object.insert("archived".to_string(), json!(false));
    object.insert("pinned".to_string(), json!(false));
    object.insert("forkedFrom".to_string(), json!(parent_id));
    object.insert("forkedFromIndex".to_string(), json!(target_index));
    object.insert("messages".to_string(), Value::Array(kept));
    let text = record.to_string();
    if !threads::save(root, &text) {
        crate::state::diag_log("thread_fork.refused_save_failed");
        return ForkOutcome::SaveFailed;
    }
    crate::state::diag_log(&format!("thread_fork.created messages_kept={kept_count}"));
    ForkOutcome::Created(new_id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pa-thread-fork-test-{}-{tag}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create unique temp dir");
        dir
    }

    fn seed(root: &Path) {
        let body = json!({
            "id": "parent1",
            "title": "Trip plan",
            "createdMs": 1000,
            "updatedMs": 5000,
            "modelFile": "model.gguf",
            "archived": true,
            "pinned": true,
            "providerId": "p1",
            "modelId": "m1",
            "messages": [
                {"role": "user", "text": "q1", "tsMs": 1001},
                {"role": "assistant", "text": "a1", "tsMs": 1002},
                {"role": "user", "text": "q2", "tsMs": 1003},
                {"role": "assistant", "text": "a2", "tsMs": 1004}
            ]
        })
        .to_string();
        assert!(threads::save(root, &body));
    }

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).expect("valid JSON")
    }

    #[test]
    fn fork_carries_history_up_to_target_and_leaves_parent() {
        let root = unique_temp_dir("basic");
        seed(&root);
        let before = threads::load(&root, "parent1");
        let out = fork_thread(&root, "parent1", 1, "fork1", 9000, "Fork of ", true);
        assert_eq!(out, ForkOutcome::Created("fork1".to_string()));
        let fork = parse(&threads::load(&root, "fork1"));
        assert_eq!(fork["title"], "Fork of Trip plan");
        assert_eq!(fork["createdMs"], 9000);
        assert_eq!(fork["updatedMs"], 9000);
        assert_eq!(fork["archived"], false);
        assert_eq!(fork["pinned"], false);
        assert_eq!(fork["providerId"], "p1");
        assert_eq!(fork["modelId"], "m1");
        assert_eq!(fork["forkedFrom"], "parent1");
        assert_eq!(fork["forkedFromIndex"], 1);
        let msgs = fork["messages"].as_array().expect("messages");
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1]["text"], "a1");
        assert_eq!(threads::load(&root, "parent1"), before);
    }

    #[test]
    fn fork_of_fork_keeps_one_prefix() {
        assert_eq!(
            fork_title("Fork of Trip plan", "Fork of "),
            "Fork of Trip plan"
        );
        assert_eq!(fork_title("Trip plan", "Fork of "), "Fork of Trip plan");
        assert_eq!(fork_title("Trip plan", ""), "Trip plan");
    }

    #[test]
    fn fork_refuses_user_target_and_out_of_range() {
        let root = unique_temp_dir("badtarget");
        seed(&root);
        assert_eq!(
            fork_thread(&root, "parent1", 0, "f1", 1, "Fork of ", true),
            ForkOutcome::BadTarget
        );
        assert_eq!(
            fork_thread(&root, "parent1", 9, "f1", 1, "Fork of ", true),
            ForkOutcome::BadTarget
        );
        assert!(threads::load(&root, "f1").is_empty());
    }

    #[test]
    fn fork_refuses_missing_parent_and_disabled() {
        let root = unique_temp_dir("missing");
        seed(&root);
        assert_eq!(
            fork_thread(&root, "nope", 1, "f1", 1, "Fork of ", true),
            ForkOutcome::ParentMissing
        );
        assert_eq!(
            fork_thread(&root, "parent1", 1, "f1", 1, "Fork of ", false),
            ForkOutcome::Disabled
        );
    }

    #[test]
    fn fork_at_last_message_copies_everything() {
        let root = unique_temp_dir("last");
        seed(&root);
        assert_eq!(
            fork_thread(&root, "parent1", 3, "forkfull", 42, "Fork of ", true),
            ForkOutcome::Created("forkfull".to_string())
        );
        let fork = parse(&threads::load(&root, "forkfull"));
        assert_eq!(fork["messages"].as_array().expect("messages").len(), 4);
    }
}

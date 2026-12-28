//! The server return `Core` JNI export (Phase 14
//! step 3): `nativeServerReturnSettleJson` hands one
//! return package in its wire form to pa-server-return
//! (core/30-server-return) and settles it into the
//! originating phone thread.
//!
//! The sink below is the point of the wiring: settlement
//! appends through `crate::threads`, the same thread
//! store every local turn is saved through (one store,
//! one writer shape). A returned message lands as an
//! assistant message carrying the fields the store
//! round-trips untouched: `model` (the brain that
//! actually produced the reply, the tree's truthfulness
//! pattern), `placement` when the named setting shows
//! it, `returnRunId` (the idempotency record the sink
//! reads back), and `returnFailed` on a failure note.
//!
//! The answer is a small JSON receipt: the outcome name,
//! the reason name when the settlement failed, the
//! artifact and byte counts, and the telemetry event
//! name the shell pulses (event names and counts only).
//! Every diag line the settlement produced is written to
//! the diag log here; no line carries content, by the
//! return crate's construction.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_server_return::{
    settle_return, AppendMessage, ReturnConfig, ReturnSink, SettleOutcome, ThreadState,
};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::threads;

/// Milliseconds since the epoch, for the appended
/// message's timestamp and the thread's updated stamp.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The return sink over the thread store: state reads
/// and appends go through `crate::threads` load and
/// save, the store's own doors, never a second file
/// shape.
struct ThreadStoreSink {
    root: PathBuf,
}

impl ThreadStoreSink {
    fn load_thread(&self, thread_id: &str) -> Option<Value> {
        let text = threads::load(&self.root, thread_id);
        if text.is_empty() {
            return None;
        }
        serde_json::from_str(&text).ok()
    }
}

impl ReturnSink for ThreadStoreSink {
    fn thread_state(&self, thread_id: &str) -> ThreadState {
        let Some(thread) = self.load_thread(thread_id) else {
            return ThreadState::Missing;
        };
        let returned_run_ids = thread
            .get("messages")
            .and_then(Value::as_array)
            .map(|messages| {
                messages
                    .iter()
                    .filter(|m| m.get("returnFailed").and_then(Value::as_bool) != Some(true))
                    .filter_map(|m| {
                        m.get("returnRunId")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        ThreadState::Present { returned_run_ids }
    }

    fn append_message(&mut self, thread_id: &str, message: &AppendMessage) -> Result<(), String> {
        let mut thread = self
            .load_thread(thread_id)
            .ok_or_else(|| "the thread is gone".to_owned())?;
        let stamp = now_ms();
        let mut entry = json!({
            "role": "assistant",
            "text": message.text,
            "tsMs": stamp,
            "returnRunId": message.return_run_id,
        });
        if !message.model.is_empty() {
            entry["model"] = json!(message.model);
        }
        if let Some(placement) = &message.placement {
            entry["placement"] = json!(placement);
        }
        if message.failed {
            entry["returnFailed"] = json!(true);
        }
        let messages = thread
            .get_mut("messages")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| "the thread has no message list".to_owned())?;
        messages.push(entry);
        thread["updatedMs"] = json!(stamp);
        if threads::save(&self.root, &thread.to_string()) {
            Ok(())
        } else {
            Err("the thread store refused the save".to_owned())
        }
    }
}

/// The outcome word the receipt and the pulse carry.
fn outcome_name(outcome: &SettleOutcome) -> &'static str {
    match outcome {
        SettleOutcome::Appended => "appended",
        SettleOutcome::AlreadyAppended => "already_appended",
        SettleOutcome::ThreadMissing => "thread_missing",
        SettleOutcome::Failed { .. } => "failed",
        SettleOutcome::Partial { .. } => "partial",
    }
}

/// The reason name the receipt carries, or empty.
fn reason_name(outcome: &SettleOutcome) -> &'static str {
    match outcome {
        SettleOutcome::Failed { reason_name } => reason_name,
        SettleOutcome::Partial { reason_name } => reason_name,
        _ => "",
    }
}

/// Settle one return package wire string and render the
/// receipt. Split from the JNI export so the wiring is
/// testable without a JVM.
fn settle_wire(wire: &str) -> String {
    let settings = state::settings_or_default();
    let config = ReturnConfig::from_settings(&settings);
    let Some(root) = state::with_state(|s| s.files_dir.join("threads")) else {
        state::diag_log("server return: settlement before setup, no threads root");
        return json!({
            "outcome": "failed",
            "reason": "not_set_up",
            "event": pa_server_return::settle::TELEMETRY_EVENT_SETTLED,
        })
        .to_string();
    };
    let mut sink = ThreadStoreSink { root };
    let report = settle_return(&config, wire, &mut sink);
    for line in &report.diag_lines {
        state::diag_log(line);
    }
    json!({
        "outcome": outcome_name(&report.outcome),
        "reason": reason_name(&report.outcome),
        "artifacts": report.artifact_count,
        "artifactBytes": report.artifact_bytes,
        "wireBytes": report.wire_bytes,
        "event": pa_server_return::settle::TELEMETRY_EVENT_SETTLED,
    })
    .to_string()
}

/// `nativeServerReturnSettleJson(String wireJson)`:
/// settle one return package from the user's computer
/// into the phone thread that started its run, and
/// answer the receipt described in this module's header.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeServerReturnSettleJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    wire_json: JString<'local>,
) -> JString<'local> {
    let wire = jstring_to_string(&mut env, &wire_json);
    string_to_jstring(&mut env, &settle_wire(&wire))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_server_return::{ArtifactRef, ReturnPackage};

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "phoneagent-return-jni-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        root
    }

    fn seed_thread(root: &std::path::Path, id: &str) {
        let text = json!({
            "id": id,
            "title": "Job",
            "createdMs": 1,
            "updatedMs": 1,
            "messages": [{"role": "user", "text": "run it", "tsMs": 1}],
        })
        .to_string();
        assert!(threads::save(root, &text));
    }

    #[test]
    fn sink_appends_once_and_reports_the_run_settled() {
        let root = temp_root("append");
        seed_thread(&root, "thread-1");
        let mut sink = ThreadStoreSink { root: root.clone() };
        let mut pkg = ReturnPackage::new("run-1", "thread-1", "AlphaSi", "done", 5);
        pkg.artifacts.push(ArtifactRef::from_bytes("a.txt", b"abc"));
        let wire = pkg.to_wire();

        // First settle through the raw sink doors: the
        // state must show the run after one append, which
        // is what makes the crate level idempotency real
        // against the actual store.
        let config = ReturnConfig {
            enabled: true,
            max_package_bytes: 8_388_608,
            max_inline_artifact_bytes: 1_048_576,
            max_artifacts: 64,
            max_reply_chars: 200_000,
            show_placement: true,
        };
        let first = settle_return(&config, &wire, &mut sink);
        assert_eq!(first.outcome, SettleOutcome::Appended);
        let second = settle_return(&config, &wire, &mut sink);
        assert_eq!(second.outcome, SettleOutcome::AlreadyAppended);

        let loaded: Value =
            serde_json::from_str(&threads::load(&root, "thread-1")).expect("thread parses");
        let messages = loaded["messages"].as_array().expect("messages");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1]["role"], "assistant");
        assert_eq!(messages[1]["text"], "done");
        assert_eq!(messages[1]["model"], "AlphaSi");
        assert_eq!(messages[1]["placement"], "server");
        assert_eq!(messages[1]["returnRunId"], "run-1");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sink_reports_a_missing_thread() {
        let root = temp_root("missing");
        let sink = ThreadStoreSink { root: root.clone() };
        assert_eq!(sink.thread_state("nope"), ThreadState::Missing);
        let _ = std::fs::remove_dir_all(&root);
    }
}

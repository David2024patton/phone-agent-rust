//! Settlement: a verified return lands in the thread
//! that started the job, and every other ending is an
//! honest, recorded outcome.
//!
//! Settlement speaks to the thread store through the
//! [`ReturnSink`] trait, so the rule set is testable
//! without a phone: app-core implements the sink over
//! the same thread store local turns use (one store, one
//! writer shape), and this module never learns where the
//! store lives.
//!
//! The rules, in the order settlement applies them:
//!
//! 1. A package that does not parse, or fails
//!    verification, never appends a turn. When it still
//!    names a thread that exists, the run settles with a
//!    plain words failure note through the same sink, so
//!    the user sees why nothing came back instead of a
//!    bare marker or a silent stall.
//! 2. A return addressed to a thread that no longer
//!    exists settles as [`SettleOutcome::ThreadMissing`]:
//!    recorded in diagnostics, appended nowhere. It is
//!    never written into a different thread and never
//!    crashes the settlement.
//! 3. Settlement is idempotent per run: a re-delivered
//!    package for a run whose turn is already in the
//!    thread is recognized and not appended twice.
//! 4. A partial return (the connection dropped mid
//!    return, reported through [`settle_partial`])
//!    settles the same honest way: a plain words note in
//!    the originating thread, unless the run's real turn
//!    already landed, in which case the note would be a
//!    lie and is not appended.

use crate::package::{ReturnPackage, PLACEMENT_SERVER};
use crate::verify::{verify, ReturnConfig};

/// The Beacon pulse event name for one settlement. The
/// caller emits it with the report's counts (outcome
/// name, artifact count, byte counts, reason name) and
/// nothing else: event names, counts, sizes, and reason
/// names only, never content.
pub const TELEMETRY_EVENT_SETTLED: &str = "server_return_settled";

/// What the sink knows about one thread, read before any
/// append is attempted.
#[derive(Debug, Clone, PartialEq)]
pub enum ThreadState {
    /// No thread with this id exists.
    Missing,
    /// The thread exists; `returned_run_ids` lists the
    /// runs whose returned turns are already in it (the
    /// idempotency record), successful returns only.
    Present {
        /// Run ids already settled into this thread.
        returned_run_ids: Vec<String>,
    },
}

/// One message settlement asks the sink to append. The
/// sink renders it into the store's own message shape;
/// this struct is the whole ask, so no second writer
/// shape can grow beside the store's.
#[derive(Debug, Clone, PartialEq)]
pub struct AppendMessage {
    /// Message text: the reply, or the failure note.
    pub text: String,
    /// The model that produced the reply, named on the
    /// message. Empty for a failure note, which no model
    /// produced.
    pub model: String,
    /// The placement marker to stamp on the message, or
    /// `None` when the placement setting hides the
    /// visible mark. Diagnostics carry the marker either
    /// way.
    pub placement: Option<String>,
    /// The run this message settles, for the store's
    /// idempotency record.
    pub return_run_id: String,
    /// Whether this message is a failure note rather
    /// than a returned turn. Failure notes never count
    /// as a settled return: a later whole package for
    /// the same run still lands.
    pub failed: bool,
}

/// The thread store door settlement uses. Implemented by
/// app-core over the thread store; tests implement it
/// over memory.
pub trait ReturnSink {
    /// Read one thread's state.
    fn thread_state(&self, thread_id: &str) -> ThreadState;
    /// Append one message to a thread that exists.
    /// `Err` carries a plain words store problem.
    fn append_message(&mut self, thread_id: &str, message: &AppendMessage) -> Result<(), String>;
}

/// How one settlement ended.
#[derive(Debug, Clone, PartialEq)]
pub enum SettleOutcome {
    /// The returned turn is in the originating thread.
    Appended,
    /// The run's turn was already in the thread; the
    /// re-delivery was recognized and appended nothing.
    AlreadyAppended,
    /// The originating thread no longer exists; the
    /// return was recorded and appended nowhere.
    ThreadMissing,
    /// The package was refused before settlement
    /// (disabled, unparseable, or failed verification),
    /// and a failure note was appended where a thread
    /// could be named and found.
    Failed {
        /// Machine reason name.
        reason_name: &'static str,
    },
    /// A partial return settled with a failure note.
    Partial {
        /// Machine reason name.
        reason_name: &'static str,
    },
}

/// One settlement's report: the outcome plus the diag
/// lines for the caller to log and the counts for the
/// caller's pulse. Lines carry the placement marker,
/// counts, sizes, and reason names only.
#[derive(Debug, Clone, PartialEq)]
pub struct SettleReport {
    /// How the settlement ended.
    pub outcome: SettleOutcome,
    /// Diag lines, in order.
    pub diag_lines: Vec<String>,
    /// Artifacts in the package (0 when unparseable).
    pub artifact_count: u32,
    /// Total artifact bytes in the package.
    pub artifact_bytes: u64,
    /// Wire bytes the package arrived in.
    pub wire_bytes: u64,
}

fn outcome_name(outcome: &SettleOutcome) -> &'static str {
    match outcome {
        SettleOutcome::Appended => "appended",
        SettleOutcome::AlreadyAppended => "already_appended",
        SettleOutcome::ThreadMissing => "thread_missing",
        SettleOutcome::Failed { .. } => "failed",
        SettleOutcome::Partial { .. } => "partial",
    }
}

fn reason_name(outcome: &SettleOutcome) -> &'static str {
    match outcome {
        SettleOutcome::Failed { reason_name } => reason_name,
        SettleOutcome::Partial { reason_name } => reason_name,
        _ => "",
    }
}

fn report(
    outcome: SettleOutcome,
    artifact_count: u32,
    artifact_bytes: u64,
    wire_bytes: u64,
) -> SettleReport {
    let mut line = format!(
        "server return: placement={PLACEMENT_SERVER} outcome={} artifacts={artifact_count} artifact_bytes={artifact_bytes} wire_bytes={wire_bytes}",
        outcome_name(&outcome)
    );
    let reason = reason_name(&outcome);
    if !reason.is_empty() {
        line.push_str(&format!(" reason={reason}"));
    }
    SettleReport {
        outcome,
        diag_lines: vec![line],
        artifact_count,
        artifact_bytes,
        wire_bytes,
    }
}

/// The plain words failure note text for a run whose
/// result could not be brought back. It names the reason
/// in the user's words and nothing else: no bare marker,
/// no stack shape, no payload.
fn failure_note(reason_plain: &str) -> String {
    format!(
        "The run on your computer did not come back. {reason_plain} The chat is unchanged apart from this note, and starting the job again is safe."
    )
}

/// Settle one failure against a named thread: append the
/// failure note when the thread exists and the run has
/// not already landed whole. Shared by the refusal path
/// and [`settle_partial`], so both settle identically.
fn settle_failure<S: ReturnSink>(
    sink: &mut S,
    thread_id: &str,
    run_id: &str,
    reason_name: &'static str,
    reason_plain: &str,
    partial: bool,
    artifact_count: u32,
    artifact_bytes: u64,
    wire_bytes: u64,
) -> SettleReport {
    let outcome = if partial {
        SettleOutcome::Partial { reason_name }
    } else {
        SettleOutcome::Failed { reason_name }
    };
    match sink.thread_state(thread_id) {
        ThreadState::Missing => {
            let mut r = report(outcome, artifact_count, artifact_bytes, wire_bytes);
            r.diag_lines.push(
                "server return: the failure note had no thread to land in; recorded only"
                    .to_owned(),
            );
            r.outcome = SettleOutcome::ThreadMissing;
            r
        }
        ThreadState::Present { returned_run_ids } => {
            if returned_run_ids.iter().any(|id| id == run_id) {
                // The whole turn already landed; a failure
                // note now would contradict the thread.
                return report(
                    SettleOutcome::AlreadyAppended,
                    artifact_count,
                    artifact_bytes,
                    wire_bytes,
                );
            }
            let message = AppendMessage {
                text: failure_note(reason_plain),
                model: String::new(),
                placement: Some(PLACEMENT_SERVER.to_owned()),
                return_run_id: run_id.to_owned(),
                failed: true,
            };
            match sink.append_message(thread_id, &message) {
                Ok(()) => report(outcome, artifact_count, artifact_bytes, wire_bytes),
                Err(_) => {
                    let mut r = report(
                        SettleOutcome::Failed {
                            reason_name: "store_write_failed",
                        },
                        artifact_count,
                        artifact_bytes,
                        wire_bytes,
                    );
                    r.diag_lines.push(
                        "server return: the thread store refused the failure note".to_owned(),
                    );
                    r
                }
            }
        }
    }
}

/// Settle one return package in its wire form. The whole
/// step 3 rule set, in one call: parse, verify, then land
/// in the originating thread or settle honestly.
pub fn settle_return<S: ReturnSink>(
    config: &ReturnConfig,
    wire: &str,
    sink: &mut S,
) -> SettleReport {
    let wire_bytes = wire.len() as u64;
    let Some(package) = ReturnPackage::from_wire(wire) else {
        // Unparseable: no thread can be named, so nothing
        // can be appended anywhere. The refusal is the
        // record.
        return report(
            SettleOutcome::Failed {
                reason_name: "package_unparseable",
            },
            0,
            0,
            wire_bytes,
        );
    };
    let artifact_count = package.artifacts.len() as u32;
    let artifact_bytes: u64 = package
        .artifacts
        .iter()
        .map(|a| a.size_bytes)
        .fold(0u64, u64::saturating_add);
    let verified = match verify(config, &package, wire_bytes) {
        Ok(v) => v,
        Err(refusal) => {
            if package.thread_id.trim().is_empty() || package.run_id.trim().is_empty() {
                return report(
                    SettleOutcome::Failed {
                        reason_name: refusal.reason_name,
                    },
                    artifact_count,
                    artifact_bytes,
                    wire_bytes,
                );
            }
            return settle_failure(
                sink,
                &package.thread_id,
                &package.run_id,
                refusal.reason_name,
                &refusal.plain,
                false,
                artifact_count,
                artifact_bytes,
                wire_bytes,
            );
        }
    };
    let pkg = verified.package;
    match sink.thread_state(&pkg.thread_id) {
        ThreadState::Missing => report(
            SettleOutcome::ThreadMissing,
            verified.artifact_count,
            verified.artifact_bytes,
            wire_bytes,
        ),
        ThreadState::Present { returned_run_ids } => {
            if returned_run_ids.iter().any(|id| id == &pkg.run_id) {
                return report(
                    SettleOutcome::AlreadyAppended,
                    verified.artifact_count,
                    verified.artifact_bytes,
                    wire_bytes,
                );
            }
            let message = AppendMessage {
                text: pkg.reply_text.clone(),
                model: pkg.model.clone(),
                placement: if config.show_placement {
                    Some(PLACEMENT_SERVER.to_owned())
                } else {
                    None
                },
                return_run_id: pkg.run_id.clone(),
                failed: false,
            };
            match sink.append_message(&pkg.thread_id, &message) {
                Ok(()) => report(
                    SettleOutcome::Appended,
                    verified.artifact_count,
                    verified.artifact_bytes,
                    wire_bytes,
                ),
                Err(_) => {
                    let mut r = report(
                        SettleOutcome::Failed {
                            reason_name: "store_write_failed",
                        },
                        verified.artifact_count,
                        verified.artifact_bytes,
                        wire_bytes,
                    );
                    r.diag_lines.push(
                        "server return: the thread store refused the returned turn".to_owned(),
                    );
                    r
                }
            }
        }
    }
}

/// Settle a partial return: the run's result started
/// coming back and the connection dropped (or the caller
/// otherwise knows the package will never complete).
/// The run settles in its thread with the reason in
/// plain words; nothing partial is appended as if whole.
pub fn settle_partial<S: ReturnSink>(
    sink: &mut S,
    thread_id: &str,
    run_id: &str,
    reason_name: &'static str,
    reason_plain: &str,
) -> SettleReport {
    settle_failure(
        sink,
        thread_id,
        run_id,
        reason_name,
        reason_plain,
        true,
        0,
        0,
        0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::ArtifactRef;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MemorySink {
        threads: HashMap<String, Vec<AppendMessage>>,
    }

    impl MemorySink {
        fn with_thread(id: &str) -> MemorySink {
            let mut sink = MemorySink::default();
            sink.threads.insert(id.to_owned(), Vec::new());
            sink
        }
    }

    impl ReturnSink for MemorySink {
        fn thread_state(&self, thread_id: &str) -> ThreadState {
            match self.threads.get(thread_id) {
                None => ThreadState::Missing,
                Some(messages) => ThreadState::Present {
                    returned_run_ids: messages
                        .iter()
                        .filter(|m| !m.failed)
                        .map(|m| m.return_run_id.clone())
                        .collect(),
                },
            }
        }

        fn append_message(
            &mut self,
            thread_id: &str,
            message: &AppendMessage,
        ) -> Result<(), String> {
            self.threads
                .get_mut(thread_id)
                .ok_or_else(|| "no such thread".to_owned())?
                .push(message.clone());
            Ok(())
        }
    }

    fn config() -> ReturnConfig {
        ReturnConfig {
            enabled: true,
            max_package_bytes: 8_388_608,
            max_inline_artifact_bytes: 1_048_576,
            max_artifacts: 64,
            max_reply_chars: 200_000,
            show_placement: true,
        }
    }

    fn wire() -> String {
        let mut pkg = ReturnPackage::new("run-1", "thread-1", "AlphaSi", "all done", 5);
        pkg.artifacts.push(ArtifactRef::from_bytes("a.txt", b"abc"));
        pkg.to_wire()
    }

    #[test]
    fn return_lands_in_the_originating_thread_only() {
        let mut sink = MemorySink::with_thread("thread-1");
        sink.threads.insert("thread-2".to_owned(), Vec::new());
        let r = settle_return(&config(), &wire(), &mut sink);
        assert_eq!(r.outcome, SettleOutcome::Appended);
        assert_eq!(sink.threads["thread-1"].len(), 1);
        assert_eq!(sink.threads["thread-2"].len(), 0);
        let message = &sink.threads["thread-1"][0];
        assert_eq!(message.text, "all done");
        assert_eq!(message.model, "AlphaSi");
        assert_eq!(message.placement.as_deref(), Some("server"));
        assert!(!message.failed);
        assert!(r.diag_lines[0].contains("placement=server"));
        assert!(r.diag_lines[0].contains("outcome=appended"));
        // Diagnostics carry no content.
        assert!(!r.diag_lines[0].contains("all done"));
    }

    #[test]
    fn redelivery_is_recognized_and_not_appended_twice() {
        // The idempotency proof: the same package twice
        // lands one turn.
        let mut sink = MemorySink::with_thread("thread-1");
        let first = settle_return(&config(), &wire(), &mut sink);
        let second = settle_return(&config(), &wire(), &mut sink);
        assert_eq!(first.outcome, SettleOutcome::Appended);
        assert_eq!(second.outcome, SettleOutcome::AlreadyAppended);
        assert_eq!(sink.threads["thread-1"].len(), 1);
    }

    #[test]
    fn missing_thread_settles_recorded_and_appends_nowhere() {
        let mut sink = MemorySink::default();
        let r = settle_return(&config(), &wire(), &mut sink);
        assert_eq!(r.outcome, SettleOutcome::ThreadMissing);
        assert!(sink.threads.is_empty());
        assert!(r.diag_lines[0].contains("outcome=thread_missing"));
    }

    #[test]
    fn failed_verification_settles_with_a_plain_words_note() {
        let mut pkg = ReturnPackage::new("run-9", "thread-1", "AlphaSi", "x", 5);
        pkg.artifacts.push(ArtifactRef::from_bytes("a.txt", b"abc"));
        // Tamper: same size, wrong bytes.
        pkg.artifacts[0].bytes_b64 = Some(crate::package::base64_encode(b"xyz"));
        let mut sink = MemorySink::with_thread("thread-1");
        let r = settle_return(&config(), &pkg.to_wire(), &mut sink);
        assert_eq!(
            r.outcome,
            SettleOutcome::Failed {
                reason_name: "artifact_hash_mismatch"
            }
        );
        assert_eq!(sink.threads["thread-1"].len(), 1);
        let note = &sink.threads["thread-1"][0];
        assert!(note.failed);
        assert!(note.text.contains("did not match the fingerprint"));
        assert!(!note.text.contains("[generation failed]"));
        // A failure note is not a settled return: the
        // whole package, fixed, still lands afterwards.
        let good = settle_return(&config(), &wire().replace("run-1", "run-9"), &mut sink);
        assert_eq!(good.outcome, SettleOutcome::Appended);
        assert_eq!(sink.threads["thread-1"].len(), 2);
    }

    #[test]
    fn partial_return_settles_honestly_and_never_after_success() {
        let mut sink = MemorySink::with_thread("thread-1");
        let r = settle_partial(
            &mut sink,
            "thread-1",
            "run-2",
            "connection_dropped",
            "The connection to your computer dropped while the result was coming back.",
        );
        assert_eq!(
            r.outcome,
            SettleOutcome::Partial {
                reason_name: "connection_dropped"
            }
        );
        assert_eq!(sink.threads["thread-1"].len(), 1);
        assert!(sink.threads["thread-1"][0]
            .text
            .contains("dropped while the result was coming back"));

        // After a whole return lands, a late partial
        // report for the same run appends nothing.
        let landed = settle_return(&config(), &wire(), &mut sink);
        assert_eq!(landed.outcome, SettleOutcome::Appended);
        let late = settle_partial(
            &mut sink,
            "thread-1",
            "run-1",
            "connection_dropped",
            "The connection dropped.",
        );
        assert_eq!(late.outcome, SettleOutcome::AlreadyAppended);
        assert_eq!(sink.threads["thread-1"].len(), 2);
    }

    #[test]
    fn placement_stamp_follows_the_named_setting() {
        let mut c = config();
        c.show_placement = false;
        let mut sink = MemorySink::with_thread("thread-1");
        let r = settle_return(&c, &wire(), &mut sink);
        assert_eq!(r.outcome, SettleOutcome::Appended);
        assert_eq!(sink.threads["thread-1"][0].placement, None);
        // The model name rides either way, and diagnostics
        // keep the marker either way.
        assert_eq!(sink.threads["thread-1"][0].model, "AlphaSi");
        assert!(r.diag_lines[0].contains("placement=server"));
    }

    #[test]
    fn unparseable_package_is_a_recorded_refusal_only() {
        let mut sink = MemorySink::with_thread("thread-1");
        let r = settle_return(&config(), "not json at all", &mut sink);
        assert_eq!(
            r.outcome,
            SettleOutcome::Failed {
                reason_name: "package_unparseable"
            }
        );
        assert_eq!(sink.threads["thread-1"].len(), 0);
    }
}

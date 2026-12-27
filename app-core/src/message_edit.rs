//! Edit a sent user message and resend it (parity KG4).
//!
//! The original's shape, from `SessionRepository.truncateFrom`
//! and `RunManager.rewindAndTruncate` in the study clone:
//! editing a past user message deletes that message and
//! everything after it, clears the compaction summary (it may
//! reference deleted history), and the edited text is then
//! resent as a fresh turn. Only user messages can be edited.
//!
//! This module owns the pure rule over one stored thread
//! record (the JSON shape `crate::threads` persists): given
//! the thread JSON, the index of the message to edit, and the
//! replacement text, it validates the edit and hands back the
//! truncated thread JSON plus the facts the shell needs to
//! resend (the edited message's stored media, and how many
//! messages were dropped). The shell (`ChatRunner`) saves the
//! truncated record and runs the resend through the shared
//! send path, so storage, filtering, and notices match a
//! plain turn.
//!
//! Two pieces of the original have no counterpart here yet,
//! recorded in DRIFT-0.36.66: file checkpoints (there are no
//! file tools to rewind, KG24) and answer versions (KG3), so
//! neither a rewind nor the unchanged-text archive applies.
//!
//! Diagnostics: every refusal and every landed edit logs one
//! line through `crate::state::diag_log` carrying the event
//! name and counts only, never message text. That channel is
//! the one that feeds the Beacon collector
//! (pulse.itak.live/pulse) for the rest of app-core.

use serde_json::{json, Value};

/// The outcome of a validated edit: the thread record with
/// the edited message and everything after it removed and
/// the compaction state cleared, ready to save and resend.
pub struct PreparedEdit {
    /// The truncated thread JSON, serialized.
    pub thread_json: String,
    /// The edited message's stored media JSON (`""` when it
    /// carried none), so the resend carries the same media.
    pub media_json: String,
    /// How many messages the truncation dropped, the edited
    /// message included.
    pub dropped: usize,
}

/// Why an edit was refused, in plain words for the shell to
/// show. The wording is the caller's to surface; this module
/// never invents a success it did not produce.
#[derive(Debug, PartialEq, Eq)]
pub enum EditRefusal {
    /// The master switch (`message_edit_enabled`) is off.
    Disabled,
    /// The thread record did not parse or has no messages.
    BadThread,
    /// No message sits at the given index.
    NoSuchMessage,
    /// The message at the index is not a user message.
    NotUserMessage,
    /// The replacement text is empty and the message
    /// carries no media, so there is nothing to resend.
    Empty,
}

impl EditRefusal {
    /// A short stable name for diagnostics and the JNI wire.
    pub fn name(&self) -> &'static str {
        match self {
            EditRefusal::Disabled => "disabled",
            EditRefusal::BadThread => "bad_thread",
            EditRefusal::NoSuchMessage => "no_such_message",
            EditRefusal::NotUserMessage => "not_user_message",
            EditRefusal::Empty => "empty",
        }
    }
}

/// Whether a stored message carries media the resend can
/// reuse: a non-empty `media` array in the thread shape.
fn media_json_of(message: &Value) -> String {
    match message.get("media") {
        Some(Value::Array(items)) if !items.is_empty() => Value::Array(items.clone()).to_string(),
        _ => String::new(),
    }
}

/// Validate and prepare one edit over a parsed thread record.
///
/// `index` is the message's position in the thread's
/// `messages` array (the shell's message order, the same
/// order `ChatStore` loads). The rules, in order:
///
/// 1. The `message_edit_enabled` switch must be on.
/// 2. The record must hold a messages array and a message
///    must sit at `index`.
/// 3. That message must be a user message.
/// 4. The replacement text must be non-empty, unless the
///    message carries media (a media-only resend is real,
///    matching the composer's media-only send).
///
/// On success the returned record keeps every message
/// before `index`, drops the rest, and clears the saved
/// summary and the context cutoff: both are this app's
/// compaction state, and the original clears its compaction
/// summary on the same truncation because it may reference
/// deleted history.
pub fn prepare_edit(
    thread: &Value,
    index: usize,
    new_text: &str,
    enabled: bool,
) -> Result<PreparedEdit, EditRefusal> {
    if !enabled {
        crate::state::diag_log("message_edit: refused disabled");
        return Err(EditRefusal::Disabled);
    }
    let Some(messages) = thread.get("messages").and_then(Value::as_array) else {
        crate::state::diag_log("message_edit: refused bad_thread");
        return Err(EditRefusal::BadThread);
    };
    let Some(target) = messages.get(index) else {
        crate::state::diag_log("message_edit: refused no_such_message");
        return Err(EditRefusal::NoSuchMessage);
    };
    if target.get("role").and_then(Value::as_str) != Some("user") {
        crate::state::diag_log("message_edit: refused not_user_message");
        return Err(EditRefusal::NotUserMessage);
    }
    let media_json = media_json_of(target);
    if new_text.trim().is_empty() && media_json.is_empty() {
        crate::state::diag_log("message_edit: refused empty");
        return Err(EditRefusal::Empty);
    }
    let dropped = messages.len() - index;
    let mut out = thread.clone();
    if let Some(obj) = out.as_object_mut() {
        obj.insert(
            "messages".to_string(),
            Value::Array(messages[..index].to_vec()),
        );
        // Compaction state cleared, the truncateFrom rule:
        // the saved summary and the context cutoff may both
        // reference the history just deleted.
        obj.insert("summaryOverride".to_string(), json!(""));
        obj.insert("contextAfterMs".to_string(), json!(0));
    }
    crate::state::diag_log(&format!(
        "message_edit: prepared dropped={dropped} kept={index}"
    ));
    Ok(PreparedEdit {
        thread_json: out.to_string(),
        media_json,
        dropped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread() -> Value {
        json!({
            "id": "t1",
            "title": "Chat",
            "summaryOverride": "old summary",
            "contextAfterMs": 42,
            "messages": [
                {"role": "user", "text": "first", "tsMs": 1},
                {"role": "assistant", "text": "answer one", "tsMs": 2},
                {"role": "user", "text": "second", "tsMs": 3,
                 "media": [{"kind": "image", "name": "a.png"}]},
                {"role": "assistant", "text": "answer two", "tsMs": 4}
            ]
        })
    }

    #[test]
    fn edit_truncates_from_the_edited_message() {
        let p = prepare_edit(&thread(), 2, "second, edited", true).unwrap();
        assert_eq!(p.dropped, 2);
        assert!(p.media_json.contains("a.png"));
        let out: Value = serde_json::from_str(&p.thread_json).unwrap();
        let msgs = out["messages"].as_array().unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1]["text"], "answer one");
    }

    #[test]
    fn edit_clears_compaction_state() {
        let p = prepare_edit(&thread(), 0, "restart", true).unwrap();
        let out: Value = serde_json::from_str(&p.thread_json).unwrap();
        assert_eq!(out["summaryOverride"], "");
        assert_eq!(out["contextAfterMs"], 0);
        assert_eq!(out["messages"].as_array().unwrap().len(), 0);
        assert_eq!(p.dropped, 4);
    }

    #[test]
    fn edit_of_the_last_message_drops_only_it() {
        let mut t = thread();
        t["messages"] = json!([
            {"role": "user", "text": "only", "tsMs": 1}
        ]);
        let p = prepare_edit(&t, 0, "only, edited", true).unwrap();
        assert_eq!(p.dropped, 1);
        assert_eq!(p.media_json, "");
    }

    #[test]
    fn assistant_message_cannot_be_edited() {
        assert_eq!(
            prepare_edit(&thread(), 1, "x", true).err(),
            Some(EditRefusal::NotUserMessage)
        );
    }

    #[test]
    fn missing_index_is_refused() {
        assert_eq!(
            prepare_edit(&thread(), 9, "x", true).err(),
            Some(EditRefusal::NoSuchMessage)
        );
    }

    #[test]
    fn disabled_switch_refuses() {
        assert_eq!(
            prepare_edit(&thread(), 0, "x", false).err(),
            Some(EditRefusal::Disabled)
        );
    }

    #[test]
    fn empty_text_without_media_is_refused() {
        assert_eq!(
            prepare_edit(&thread(), 0, "   ", true).err(),
            Some(EditRefusal::Empty)
        );
    }

    #[test]
    fn empty_text_with_media_resends_the_media() {
        let p = prepare_edit(&thread(), 2, "", true).unwrap();
        assert_eq!(p.dropped, 2);
        assert!(!p.media_json.is_empty());
    }

    #[test]
    fn bad_thread_is_refused() {
        assert_eq!(
            prepare_edit(&json!({"id": "t1"}), 0, "x", true).err(),
            Some(EditRefusal::BadThread)
        );
    }
}

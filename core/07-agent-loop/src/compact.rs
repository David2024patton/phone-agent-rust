//! Context compaction: when the conversation estimate
//! crosses the named trigger fraction of the window, the
//! older messages fold into a summary. System messages are
//! never folded. When a summary cannot be completed, the
//! fallback trims the oldest non-system messages and says
//! so plainly in a marker message; the newest work is
//! never dropped in silence (David's rule, 2026-12-19).

use pa_config::Settings;
use serde_json::Value;

/// The marker text inserted at the fold point when the
/// fallback trim runs.
pub const FOLDED_MARKER: &str = "[Earlier conversation was folded to make room. The oldest messages were dropped after a summary could not be completed; the newest work is untouched.]";

/// The instruction the summary call opens with.
pub const SUMMARY_INSTRUCTION: &str = "Summarize the conversation so far in plain words. Keep the facts, the decisions, and the open threads. Invent nothing: if something was not said, leave it out. The summary will stand in for the original messages, so anything dropped here is gone from the conversation.";

fn is_system(message: &Value) -> bool {
    message.get("role").and_then(|r| r.as_str()) == Some("system")
}

/// True when compaction is switched on and the estimated
/// conversation tokens pass the trigger fraction of the
/// window.
pub fn needs_compaction(conversation_tokens: u64, window_tokens: u64, settings: &Settings) -> bool {
    needs_compaction_scaled(conversation_tokens, window_tokens, 1.0, settings)
}

/// The scaled form (NG13): the trigger threshold is the
/// trigger fraction of the window, divided by the
/// overflow recovery's estimate scale. When a door's own
/// count of a rejected request ran ahead of the loop's
/// estimate, the scale is above 1 and compaction starts
/// earlier, matching the door's counting. A scale of
/// 1.0 is exactly the unscaled check above.
pub fn needs_compaction_scaled(
    conversation_tokens: u64,
    window_tokens: u64,
    estimate_scale: f64,
    settings: &Settings,
) -> bool {
    if !settings.compaction_enabled || window_tokens == 0 {
        return false;
    }
    let threshold = if estimate_scale > 1.0 {
        ((window_tokens as f64 / estimate_scale) as u64).max(1)
    } else {
        window_tokens
    };
    (conversation_tokens as f64) > settings.compaction_trigger_fraction * (threshold as f64)
}

/// Split stored messages into (to_summarize, kept_tail):
/// the oldest non-system messages fold; the newest
/// `keep_recent` non-system messages stay in the tail, and
/// system messages always stay in the tail (they are never
/// folded). Both halves keep their original order.
pub fn split_for_summary(messages: &[Value], keep_recent: usize) -> (Vec<Value>, Vec<Value>) {
    let non_system_total = messages.iter().filter(|m| !is_system(m)).count();
    let fold_count = non_system_total.saturating_sub(keep_recent);
    let mut to_summarize: Vec<Value> = Vec::new();
    let mut kept_tail: Vec<Value> = Vec::new();
    let mut seen_non_system = 0usize;
    for message in messages {
        if is_system(message) {
            kept_tail.push(message.clone());
        } else {
            seen_non_system += 1;
            if seen_non_system <= fold_count {
                to_summarize.push(message.clone());
            } else {
                kept_tail.push(message.clone());
            }
        }
    }
    (to_summarize, kept_tail)
}

/// The messages for one summary call: one system message
/// with the summary instruction, then the messages to
/// summarize.
pub fn summary_request_messages(to_summarize: &[Value]) -> Vec<Value> {
    let mut out = vec![serde_json::json!({
        "role": "system",
        "content": SUMMARY_INSTRUCTION,
    })];
    out.extend(to_summarize.iter().cloned());
    out
}

/// Whether a returned summary reads as complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryJudge {
    /// The summary text is present and the call did not
    /// stop on length.
    Complete,
    /// The summary is empty or was cut off at the length
    /// cap, so it cannot stand in for the folded messages.
    Incomplete,
}

/// Judge one summary outcome: incomplete when the text is
/// empty or whitespace, or the finish reason is "length".
pub fn judge_summary(text: &str, finish_reason: Option<&str>) -> SummaryJudge {
    if text.trim().is_empty() || finish_reason == Some("length") {
        SummaryJudge::Incomplete
    } else {
        SummaryJudge::Complete
    }
}

/// The folded summary as a stored system message.
pub fn summary_message(summary_text: &str) -> Value {
    serde_json::json!({
        "role": "system",
        "content": format!("[Summary of earlier conversation]\n{summary_text}"),
    })
}

/// The fallback when a summary cannot be completed: drop
/// the oldest non-system messages until only `keep_recent`
/// non-system messages remain. Returns the kept messages
/// and the marker text that names what happened, plainly.
pub fn fallback_trim(messages: &[Value], keep_recent: usize) -> (Vec<Value>, String) {
    let (_, kept_tail) = split_for_summary(messages, keep_recent);
    (kept_tail, FOLDED_MARKER.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: &str, content: &str) -> Value {
        serde_json::json!({ "role": role, "content": content })
    }

    fn conversation() -> Vec<Value> {
        vec![
            msg("system", "you are the pal"),
            msg("user", "one"),
            msg("assistant", "two"),
            msg("user", "three"),
            msg("assistant", "four"),
            msg("user", "five"),
        ]
    }

    #[test]
    fn trigger_uses_the_named_fraction_and_switch() {
        let settings = Settings {
            compaction_enabled: true,
            compaction_trigger_fraction: 0.8,
            ..Default::default()
        };
        assert!(!needs_compaction(800, 1000, &settings));
        assert!(needs_compaction(801, 1000, &settings));
        let off = Settings {
            compaction_enabled: false,
            ..settings.clone()
        };
        assert!(!needs_compaction(999, 1000, &off));
        assert!(!needs_compaction(999, 0, &settings));
    }

    #[test]
    fn scaled_trigger_compacts_earlier_when_the_scale_grows() {
        // NG13: with a scale of 2.0 the trigger threshold
        // halves, so a conversation that passed unscaled
        // compacts scaled; scale 1.0 is the plain check.
        let settings = Settings {
            compaction_enabled: true,
            compaction_trigger_fraction: 0.75,
            ..Default::default()
        };
        assert!(!needs_compaction(700, 1000, &settings));
        assert!(!needs_compaction_scaled(700, 1000, 1.0, &settings));
        assert!(needs_compaction_scaled(700, 1000, 2.0, &settings));
        assert!(!needs_compaction_scaled(300, 1000, 2.0, &settings));
    }

    #[test]
    fn split_keeps_system_and_the_newest_in_the_tail() {
        let (fold, tail) = split_for_summary(&conversation(), 2);
        assert_eq!(fold.len(), 3);
        assert_eq!(fold[0]["content"], "one");
        assert_eq!(fold[2]["content"], "three");
        assert_eq!(tail.len(), 3);
        assert_eq!(tail[0]["content"], "you are the pal");
        assert_eq!(tail[1]["content"], "four");
        assert_eq!(tail[2]["content"], "five");
    }

    #[test]
    fn summary_request_opens_with_the_instruction() {
        let (fold, _) = split_for_summary(&conversation(), 2);
        let request = summary_request_messages(&fold);
        assert_eq!(request.len(), 4);
        assert_eq!(request[0]["role"], "system");
        let instruction = request[0]["content"].as_str().unwrap();
        assert!(instruction.contains("Invent nothing"));
        assert!(instruction.contains("open threads"));
    }

    #[test]
    fn judge_marks_empty_and_length_cut_summaries_incomplete() {
        assert_eq!(judge_summary("", Some("stop")), SummaryJudge::Incomplete);
        assert_eq!(judge_summary("   ", Some("stop")), SummaryJudge::Incomplete);
        assert_eq!(
            judge_summary("a real summary", Some("length")),
            SummaryJudge::Incomplete
        );
        assert_eq!(
            judge_summary("a real summary", Some("stop")),
            SummaryJudge::Complete
        );
        assert_eq!(
            judge_summary("a real summary", None),
            SummaryJudge::Complete
        );
    }

    #[test]
    fn fallback_trim_keeps_the_newest_and_names_the_fold() {
        let (kept, marker) = fallback_trim(&conversation(), 2);
        assert_eq!(
            marker,
            "[Earlier conversation was folded to make room. The oldest messages were dropped after a summary could not be completed; the newest work is untouched.]"
        );
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[1]["content"], "four");
        assert_eq!(kept[2]["content"], "five");
    }

    #[test]
    fn summary_message_shape() {
        let m = summary_message("we decided X");
        assert_eq!(m["role"], "system");
        assert_eq!(
            m["content"],
            "[Summary of earlier conversation]\nwe decided X"
        );
    }
}

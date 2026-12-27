//! Plain-chat compaction (U9): the existing compaction
//! road, extended to the plain-chat path.
//!
//! The agent loop's session compacts its own messages
//! (session.rs, over compact.rs). The plain-chat path in
//! the shell (ChatRunner) has no session: it builds a
//! history, sends it in full to a remote provider, and a
//! local provider reduces that history to its last user
//! message, silently. This module is the plain path's seam
//! onto the same road: the same trigger check, the same
//! chunked CompactionPlan, the same summary judge, the
//! same landed rebuild and fallback trim the session uses,
//! sequenced here for a caller that drives the summary
//! calls itself, one step at a time. There is no second
//! compaction system and no second set of limits: every
//! value comes from the compaction settings in 01-config.
//!
//! The original runs one engine for chat and code, and its
//! chat path compacts through the same HistoryCompactor
//! before a request whenever the estimate crosses the
//! threshold; when the history still crosses it after
//! compaction, the chat turn stops with TOO_LARGE_LINE.
//! This module mirrors that: one compaction per plain turn
//! at most, and a still-over result is reported, never
//! looped on (the livelock guard's plain-chat form: a
//! compaction is never its own trigger twice in one turn).
//!
//! Nothing here touches stored history. The caller folds
//! only the model-facing history of one turn; the stored
//! thread keeps every message, so a fold can never drop
//! the user's unsent input or any in-flight state. The
//! fold set is summarized, the newest messages are kept
//! word for word, and the fallback trim names its drop in
//! a marker message, never in silence.

use pa_config::Settings;
use serde_json::Value;

use crate::compact::{
    fallback_trim, judge_summary, message_text, needs_compaction, split_for_summary,
    summary_message, CompactionPlan, CompactionStep, SummaryJudge, FOLDED_MARKER,
};
use crate::estimate::estimate_tokens;

/// The original chat line when a turn still does not fit
/// after compaction: the turn stops with these words.
pub const TOO_LARGE_LINE: &str = "The latest message is too large for the available context.";

/// The note riding a fallback-trimmed plain turn, the
/// session's compaction note word for word.
pub const FALLBACK_NOTE: &str =
    "Compaction failed, so the oldest messages were dropped and the newest kept.";

fn is_system(message: &Value) -> bool {
    message.get("role").and_then(|r| r.as_str()) == Some("system")
}

/// The estimated tokens of one history: the shared
/// estimator over every message's text, the same count
/// the agent loop judges its conversation by.
pub fn history_tokens(messages: &[Value]) -> u64 {
    messages
        .iter()
        .map(|m| estimate_tokens(&message_text(m)))
        .sum()
}

/// One step of a plain compaction, the caller's driving
/// shape: ask for one summary part, or the compaction is
/// settled.
#[derive(Debug, Clone, PartialEq)]
pub enum PlainStep {
    /// Run one summary call: its request messages, the
    /// output token budget for the call, and the progress
    /// line the plan gives it.
    Call {
        /// The two request messages (system prompt, chunk).
        messages: Vec<Value>,
        /// The summary call's own token budget.
        output_tokens: u32,
        /// The progress line: "Summarizing chat · part N"
        /// or "Combining summaries · part N".
        progress: String,
    },
    /// The compaction landed: the rebuilt model-facing
    /// history, whether it landed by fallback trim, the
    /// note riding a fallback (empty otherwise), and
    /// whether the rebuilt history still crosses the
    /// trigger (the caller then stops the turn with
    /// TOO_LARGE_LINE instead of sending or re-compacting).
    Done {
        /// The rebuilt history for this turn.
        history: Vec<Value>,
        /// True when the fallback trim landed it.
        fallback: bool,
        /// The user-facing note for a fallback, else empty.
        note: String,
        /// True when the rebuilt history still crosses
        /// the compaction trigger for the window.
        still_over: bool,
    },
    /// The compaction failed with this plain reason. The
    /// history is unchanged; the caller fails the turn
    /// with the reason, exactly as the session fails a run.
    Failed(String),
}

/// The start of a plain compaction check on one history.
#[derive(Debug)]
pub enum PlainStart {
    /// No compaction is due (switched off, no window, or
    /// the estimate is under the trigger). The count is
    /// the history's estimated tokens.
    NotNeeded(u64),
    /// A compaction is in flight; drive it with `report`.
    /// Boxed: a plan carries the whole history it folds.
    Started(Box<PlainCompaction>),
}

/// One plain compaction in flight: the chunked plan over
/// the fold set, the original history it folds, and the
/// per-part attempt count, mirroring the session's
/// compaction_attempt shape (a failed part call is asked
/// for once more; a second failure lands the fallback
/// trim; a content rejection fails plainly at once).
#[derive(Debug)]
pub struct PlainCompaction {
    plan: CompactionPlan,
    output_tokens: u32,
    history: Vec<Value>,
    window_tokens: u64,
    settings: Settings,
    attempt: u32,
}

impl PlainCompaction {
    /// Check one history against one window and, when the
    /// trigger is crossed, build the chunked plan over its
    /// fold set. A window of 0 means no window is published
    /// for the serving model: nothing can be judged, so no
    /// compaction starts. A plan that cannot start (the
    /// window too small to compact, nothing to summarize)
    /// is a Failed step, not a silent send: the original
    /// fails the turn the same way.
    pub fn start(
        messages: &[Value],
        window_tokens: u64,
        settings: &Settings,
    ) -> Result<PlainStart, PlainStep> {
        let tokens = history_tokens(messages);
        if window_tokens == 0 || !needs_compaction(tokens, window_tokens, settings) {
            return Ok(PlainStart::NotNeeded(tokens));
        }
        let keep = settings.compaction_keep_recent_messages as usize;
        let (to_summarize, _) = split_for_summary(messages, keep);
        let (plan, limits) = match CompactionPlan::start(&to_summarize, window_tokens, settings) {
            Ok(pair) => pair,
            Err(reason) => return Err(PlainStep::Failed(reason)),
        };
        let compaction = PlainCompaction {
            plan,
            output_tokens: limits.output_tokens,
            history: messages.to_vec(),
            window_tokens,
            settings: settings.clone(),
            attempt: 1,
        };
        Ok(PlainStart::Started(Box::new(compaction)))
    }

    /// The step to drive now: the plan's current part call.
    pub fn current(&self) -> PlainStep {
        match self.plan.current() {
            CompactionStep::Call {
                messages, progress, ..
            } => PlainStep::Call {
                messages,
                output_tokens: self.output_tokens,
                progress,
            },
            CompactionStep::Done(text) => self.land(&text, false),
            CompactionStep::Failed(reason) => PlainStep::Failed(reason),
        }
    }

    /// Report one summary call's outcome and get the next
    /// step, mirroring the session's report_compaction
    /// judging: an accepted summary advances the plan; a
    /// failed call (the door or transport failed, not a
    /// content rejection) retries the same part once, then
    /// lands the fallback trim; a content rejection (tool
    /// calls in the reply, an over-long, cut-off, filtered,
    /// or empty summary) fails the compaction plainly with
    /// the judge's line and the history unchanged.
    pub fn report(
        &mut self,
        ok: bool,
        text: &str,
        finish_reason: Option<&str>,
        has_tool_calls: bool,
    ) -> PlainStep {
        match judge_summary(ok, text, finish_reason, has_tool_calls, &self.settings) {
            SummaryJudge::Complete => {
                let step = self.plan.advance(text.trim().to_owned());
                match step {
                    CompactionStep::Call { .. } => {
                        self.attempt = 1;
                        self.current()
                    }
                    CompactionStep::Done(carried) => self.land(&carried, false),
                    CompactionStep::Failed(reason) => PlainStep::Failed(reason),
                }
            }
            SummaryJudge::Rejected(reason) => {
                if !ok && self.attempt <= 1 {
                    self.attempt = 2;
                    self.current()
                } else if !ok {
                    self.land_fallback()
                } else {
                    PlainStep::Failed(reason)
                }
            }
        }
    }

    /// Fold one landed summary into the history, the
    /// session's land_compaction rebuild: system messages
    /// first, then the summary message, then the kept
    /// non-system tail, word for word.
    fn land(&self, summary_text: &str, fallback: bool) -> PlainStep {
        let keep = self.settings.compaction_keep_recent_messages as usize;
        let (_, kept_tail) = split_for_summary(&self.history, keep);
        let mut rebuilt: Vec<Value> = Vec::new();
        for m in &kept_tail {
            if is_system(m) {
                rebuilt.push(m.clone());
            }
        }
        rebuilt.push(summary_message(summary_text));
        for m in &kept_tail {
            if !is_system(m) {
                rebuilt.push(m.clone());
            }
        }
        self.done(rebuilt, fallback, "")
    }

    /// Land the fallback trim: the oldest non-system
    /// messages drop, the marker names the drop ahead of
    /// the first kept non-system message, and the plain
    /// note rides the turn.
    fn land_fallback(&self) -> PlainStep {
        let keep = self.settings.compaction_keep_recent_messages as usize;
        let (kept, marker) = fallback_trim(&self.history, keep);
        let mut rebuilt: Vec<Value> = Vec::new();
        let mut marker_placed = false;
        for m in &kept {
            if !is_system(m) && !marker_placed {
                rebuilt.push(serde_json::json!({
                    "role": "system",
                    "content": marker,
                }));
                marker_placed = true;
            }
            rebuilt.push(m.clone());
        }
        if !marker_placed {
            rebuilt.push(serde_json::json!({
                "role": "system",
                "content": FOLDED_MARKER,
            }));
        }
        self.done(rebuilt, true, FALLBACK_NOTE)
    }

    fn done(&self, history: Vec<Value>, fallback: bool, note: &str) -> PlainStep {
        let tokens = history_tokens(&history);
        PlainStep::Done {
            still_over: needs_compaction(tokens, self.window_tokens, &self.settings),
            history,
            fallback,
            note: note.to_owned(),
        }
    }
}

/// The local provider's history packing (U9): a local
/// engine takes one system text and one prompt, so a
/// plain history packs into exactly those two. The system
/// is every system message's text joined, not only the
/// last one; the prompt is the last user message alone
/// when it is the only non-system message (the shape a
/// one-turn chat has always had), and otherwise a
/// role-labeled transcript of the non-system messages.
/// Past the named cap, the oldest non-system messages are
/// left out under the folded marker and counted in
/// `dropped`, never dropped in silence; the newest message
/// is never cut, even when it alone passes the cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPrompt {
    /// The joined system text (empty when none).
    pub system: String,
    /// The packed prompt text.
    pub prompt: String,
    /// How many oldest messages the cap left out.
    pub dropped: usize,
}

fn role_label(role: &str) -> &str {
    match role {
        "user" => "User",
        "assistant" => "Assistant",
        "tool" => "Tool",
        "system" => "System",
        _ => "Message",
    }
}

fn transcript(messages: &[&Value]) -> String {
    messages
        .iter()
        .map(|m| {
            let role = m.get("role").and_then(|r| r.as_str()).unwrap_or("");
            format!("{}: {}", role_label(role), message_text(m))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Pack one history for a local plain turn.
pub fn local_prompt(messages: &[Value], settings: &Settings) -> LocalPrompt {
    let system = messages
        .iter()
        .filter(|m| is_system(m))
        .map(message_text)
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    let non_system: Vec<&Value> = messages.iter().filter(|m| !is_system(m)).collect();
    if non_system.is_empty() {
        return LocalPrompt {
            system,
            prompt: String::new(),
            dropped: 0,
        };
    }
    if non_system.len() == 1 {
        return LocalPrompt {
            system,
            prompt: message_text(non_system[0]),
            dropped: 0,
        };
    }
    let cap = settings.plain_compaction_local_prompt_max_chars as usize;
    let mut kept: Vec<&Value> = non_system.clone();
    let mut dropped = 0usize;
    loop {
        let body = transcript(&kept);
        let prompt = if dropped == 0 {
            body
        } else {
            format!("{FOLDED_MARKER}\n\n{body}")
        };
        if prompt.chars().count() <= cap || kept.len() <= 1 {
            return LocalPrompt {
                system,
                prompt,
                dropped,
            };
        }
        kept.remove(0);
        dropped += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: &str, content: &str) -> Value {
        serde_json::json!({ "role": role, "content": content })
    }

    fn settings() -> Settings {
        Settings {
            compaction_enabled: true,
            compaction_trigger_fraction: 0.75,
            compaction_keep_recent_messages: 2,
            ..Default::default()
        }
    }

    fn long_history() -> Vec<Value> {
        let mut v = vec![msg("system", "you are the pal")];
        for i in 0..10 {
            v.push(msg("user", &format!("question {i} {}", "x".repeat(1600))));
            v.push(msg(
                "assistant",
                &format!("answer {i} {}", "y".repeat(1600)),
            ));
        }
        v
    }

    /// The window the compaction tests drive: large
    /// enough that the shared limit math can derive a
    /// summary input limit from it (a 4,096 window cannot,
    /// which the too-small test covers separately).
    const TEST_WINDOW: u64 = 8192;

    #[test]
    fn history_tokens_use_the_shared_estimator() {
        let h = vec![msg("user", "abcd"), msg("assistant", "abcdefgh")];
        assert_eq!(history_tokens(&h), 3);
        assert_eq!(history_tokens(&[]), 0);
    }

    #[test]
    fn no_compaction_under_the_trigger_or_without_a_window() {
        let s = settings();
        let h = vec![msg("user", "hello")];
        assert!(matches!(
            PlainCompaction::start(&h, 4096, &s),
            Ok(PlainStart::NotNeeded(_))
        ));
        let big = long_history();
        assert!(matches!(
            PlainCompaction::start(&big, 0, &s),
            Ok(PlainStart::NotNeeded(_))
        ));
        let off = Settings {
            compaction_enabled: false,
            ..s.clone()
        };
        assert!(matches!(
            PlainCompaction::start(&big, 4096, &off),
            Ok(PlainStart::NotNeeded(_))
        ));
    }

    #[test]
    fn a_crossing_history_compacts_and_lands_systems_summary_tail() {
        let s = settings();
        let h = long_history();
        let started = PlainCompaction::start(&h, TEST_WINDOW, &s).unwrap();
        let mut compaction = match started {
            PlainStart::Started(c) => c,
            other => panic!("expected started, got {other:?}"),
        };
        // Drive the plan: every part call is answered with
        // a short accepted summary until it lands.
        let mut landed = None;
        for _ in 0..64 {
            match compaction.current() {
                PlainStep::Call {
                    messages,
                    output_tokens,
                    ..
                } => {
                    assert_eq!(messages.len(), 2);
                    assert!(output_tokens > 0);
                    match compaction.report(true, "the folded summary", Some("stop"), false) {
                        PlainStep::Done {
                            history,
                            fallback,
                            still_over,
                            ..
                        } => {
                            landed = Some((history, fallback, still_over));
                            break;
                        }
                        PlainStep::Call { .. } => {}
                        other => panic!("expected call or done, got {other:?}"),
                    }
                }
                other => panic!("expected a call, got {other:?}"),
            }
        }
        let (history, fallback, still_over) = landed.expect("compaction landed");
        assert!(!fallback);
        assert!(!still_over);
        assert_eq!(history[0]["content"], "you are the pal");
        assert_eq!(
            history[1]["content"],
            "[Summary of earlier conversation]\nthe folded summary"
        );
        // The kept tail is the newest two non-system
        // messages, word for word, in order.
        let tail = &history[2..];
        assert_eq!(tail.len(), 2);
        assert!(tail[0]["content"]
            .as_str()
            .unwrap()
            .starts_with("question 9"));
        assert!(tail[1]["content"].as_str().unwrap().starts_with("answer 9"));
    }

    #[test]
    fn a_failed_call_retries_once_then_lands_the_fallback() {
        let s = settings();
        let started = PlainCompaction::start(&long_history(), TEST_WINDOW, &s).unwrap();
        let mut compaction = match started {
            PlainStart::Started(c) => c,
            other => panic!("expected started, got {other:?}"),
        };
        // First failure: the same part is asked for again.
        match compaction.report(false, "", None, false) {
            PlainStep::Call { .. } => {}
            other => panic!("expected a retry call, got {other:?}"),
        }
        // Second failure: the fallback trim lands, with the
        // marker ahead of the kept tail and the note set.
        match compaction.report(false, "", None, false) {
            PlainStep::Done {
                history,
                fallback,
                note,
                ..
            } => {
                assert!(fallback);
                assert_eq!(note, FALLBACK_NOTE);
                let texts: Vec<String> = history.iter().map(message_text).collect();
                assert!(texts.iter().any(|t| t == FOLDED_MARKER), "{texts:?}");
                assert!(texts.last().unwrap().starts_with("answer 9"));
            }
            other => panic!("expected the fallback done, got {other:?}"),
        }
    }

    #[test]
    fn a_content_rejection_fails_plainly_and_keeps_history() {
        let s = settings();
        let started = PlainCompaction::start(&long_history(), TEST_WINDOW, &s).unwrap();
        let mut compaction = match started {
            PlainStart::Started(c) => c,
            other => panic!("expected started, got {other:?}"),
        };
        match compaction.report(true, "x", Some("stop"), true) {
            PlainStep::Failed(reason) => {
                assert_eq!(
                    reason,
                    "The model returned tool calls instead of a summary."
                )
            }
            other => panic!("expected a plain failure, got {other:?}"),
        }
    }

    #[test]
    fn a_too_small_window_fails_with_the_original_line() {
        let s = settings();
        // A history that crosses the trigger of a window
        // too small to derive a summary input limit from:
        // at 4,096 the derived limit falls below the named
        // minimum, so the plan refuses with that line.
        let mut h = vec![msg("system", "you are the pal")];
        for i in 0..6 {
            h.push(msg("user", &format!("q{i} {}", "z".repeat(1200))));
            h.push(msg("assistant", &format!("a{i} {}", "z".repeat(1200))));
        }
        match PlainCompaction::start(&h, 4096, &s) {
            Err(PlainStep::Failed(reason)) => assert!(reason.contains("too small to compact")),
            other => panic!("expected the too-small failure, got {other:?}"),
        }
    }

    #[test]
    fn local_prompt_passes_a_single_user_message_through() {
        let s = Settings::default();
        let h = vec![msg("system", "be terse"), msg("user", "hello there")];
        let packed = local_prompt(&h, &s);
        assert_eq!(packed.system, "be terse");
        assert_eq!(packed.prompt, "hello there");
        assert_eq!(packed.dropped, 0);
    }

    #[test]
    fn local_prompt_joins_every_system_and_labels_the_transcript() {
        let s = Settings::default();
        let h = vec![
            msg("system", "first"),
            msg("user", "one"),
            msg("assistant", "two"),
            msg("system", "second"),
            msg("user", "three"),
        ];
        let packed = local_prompt(&h, &s);
        assert_eq!(packed.system, "first\n\nsecond");
        assert_eq!(packed.prompt, "User: one\n\nAssistant: two\n\nUser: three");
        assert_eq!(packed.dropped, 0);
    }

    #[test]
    fn local_prompt_cap_drops_oldest_under_the_marker_only() {
        let s = Settings {
            plain_compaction_local_prompt_max_chars: 60,
            ..Default::default()
        };
        let h = vec![
            msg("user", &"a".repeat(50)),
            msg("assistant", &"b".repeat(50)),
            msg("user", "the latest question"),
        ];
        let packed = local_prompt(&h, &s);
        assert!(packed.dropped >= 1, "{packed:?}");
        assert!(packed.prompt.starts_with(FOLDED_MARKER), "{packed:?}");
        assert!(packed.prompt.ends_with("the latest question"));
    }
}

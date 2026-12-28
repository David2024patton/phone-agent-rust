//! Side questions, the /btw family (KG19, extra 2).
//!
//! The original (agent/SideQuestions.kt): a side
//! question replays the main loop's latest request
//! prefix, appends the question wrapped in a
//! `<side_question>` block, and answers on the side.
//! The exchange is never persisted to the chat and never
//! touches the main task. Only read-only tools may run,
//! and a named exclusion list keeps even read-only tools
//! that act outside the request (prompts, cards, network
//! writes, subagent controls, the task tool itself) out.
//! Tool calls still executing in the main task get a
//! placeholder result so the request stays well formed.
//! A thread keeps its newest exchanges and replays them
//! as plain turns under the live prefix.
//!
//! This module is the transport-free core: the tool
//! gate, the prompt wrap, the pending-call closing, and
//! the request assembly over the session's stored
//! messages (JSON values, the loop's own shape). The
//! session builds the request; the shell runs the model
//! call and shows the answer in the side sheet. Caps
//! come from `pa_config::Settings`; the session emits
//! `agent_side_question` pulses (names only).

use crate::registry::ToolClass;
use pa_config::Settings;
use serde_json::Value;

/// The placeholder result for a main-task tool call that
/// has no result yet, the original's PENDING_RESULT.
pub const PENDING_RESULT: &str =
    "Still running in the main task when this side question was asked. The result is not available yet.";

/// The note appended when a side question's round
/// budget is spent, the original's ROUND_LIMIT_NOTE.
pub const ROUND_LIMIT_NOTE: &str =
    "The side question tool budget is used up. Answer now from what you already know, without calling tools.";

/// Tool names a side question never runs, however they
/// classify: they prompt, draw cards, write over the
/// network, or steer the main run's own machinery. The
/// original's exclusion set.
pub const EXCLUDED_TOOLS: &[&str] = &[
    "ask_user",
    "create_artifact",
    "offer_code_handoff",
    "visual_guide",
    "doctor",
    "http_request",
    "github_api",
    "codegraph_sync",
    "task",
    "todo_write",
    "subagent_status",
    "subagent_wait",
    "subagent_stop",
];

/// True when a tool may run inside a side question: its
/// class is read-only (device reads and phone reads
/// included), it is not on the exclusion list, and it is
/// not a browser or MCP tool (those are scoped to the
/// main run).
pub fn allows(name: &str, class: Option<ToolClass>) -> bool {
    if EXCLUDED_TOOLS.contains(&name) || name.starts_with("browser_") || name.starts_with("mcp__") {
        return false;
    }
    matches!(
        class,
        Some(ToolClass::ReadOnly) | Some(ToolClass::PhoneRead)
    )
}

/// Why a tool is refused in a side question, in the
/// original's words, for the model to read.
pub fn refusal(name: &str) -> String {
    format!("{name} is not available in a side question. Only read-only tools run here, while the main task keeps working. Answer from the context you already have, and suggest asking in the main chat if it needs changes.")
}

/// The wrapped question text, the original's prompt.
pub fn prompt(question: &str) -> String {
    format!(
        "<side_question>\nThe user is asking a quick side question while the main task continues separately. The main task will never see this exchange. Answer from the conversation and tool results above. Do not continue, change or report progress on the main task, and do not modify anything. Read-only tools are available if you truly need a fact you do not have, but prefer answering directly. Keep the answer short and to the point.\n\n{}\n</side_question>",
        question.trim()
    )
}

/// The follow-up form of the prompt: same wrap, with
/// the thread note the original sends.
pub fn follow_up_prompt(question: &str) -> String {
    prompt(&format!(
        "(Follow-up in the same side thread. The main task context above is its latest state, so prefer it over older side answers when they disagree.)\n\n{}",
        question.trim()
    ))
}

/// One finished exchange of a side thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideTurn {
    /// The question as asked.
    pub question: String,
    /// The answer the side call gave.
    pub answer: String,
}

/// Close pending tool calls in a copy of the main
/// task's messages: the last assistant message's calls
/// that have no tool result yet get the placeholder
/// result, in call order. The prefix before them is
/// untouched. Messages here are the loop's JSON shape:
/// assistant tool calls ride as `tool_calls` entries
/// with `id` and `name`, results as role `tool` with
/// `tool_call_id`.
pub fn close_pending_calls(messages: &[Value]) -> Vec<Value> {
    let Some(index) = messages.iter().rposition(|m| {
        m.get("role").and_then(Value::as_str) == Some("assistant")
            && m.get("tool_calls")
                .and_then(Value::as_array)
                .is_some_and(|calls| !calls.is_empty())
    }) else {
        return messages.to_vec();
    };
    let tail = &messages[index + 1..];
    if tail
        .iter()
        .any(|m| m.get("role").and_then(Value::as_str) != Some("tool"))
    {
        return messages.to_vec();
    }
    let calls = messages[index]
        .get("tool_calls")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out: Vec<Value> = messages[..=index].to_vec();
    for call in &calls {
        let id = call.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some(found) = tail
            .iter()
            .find(|m| m.get("tool_call_id").and_then(Value::as_str) == Some(id))
        {
            out.push(found.clone());
        } else {
            out.push(serde_json::json!({
                "role": "tool",
                "content": PENDING_RESULT,
                "tool_call_id": id,
                "tool_name": call.get("name").and_then(Value::as_str).unwrap_or(""),
            }));
        }
    }
    out
}

/// Build the request messages for one side question:
/// the main task's messages with pending calls closed,
/// then the thread's kept exchanges as plain turns, then
/// the new question wrapped. With no thread history the
/// request is the prefix plus the wrapped question.
pub fn request_messages(
    main_messages: &[Value],
    question: &str,
    history: &[SideTurn],
    settings: &Settings,
) -> Vec<Value> {
    let cap = settings.loop_side_thread_max_turns.max(0) as usize;
    let turns: Vec<&SideTurn> = history.iter().rev().take(cap).collect();
    let mut out = close_pending_calls(main_messages);
    // Oldest first, the order the thread happened in.
    for turn in turns.iter().rev() {
        out.push(serde_json::json!({"role": "assistant", "content": turn.answer}));
        out.push(serde_json::json!({"role": "user", "content": follow_up_prompt(&turn.question)}));
    }
    out.push(serde_json::json!({"role": "user", "content": prompt(question)}));
    out
}

/// The side thread kept per chat: bounded exchanges,
/// oldest dropped past the named cap.
#[derive(Debug, Default)]
pub struct SideThread {
    turns: Vec<SideTurn>,
}

impl SideThread {
    /// An empty thread.
    pub fn new() -> SideThread {
        SideThread::default()
    }

    /// Record one finished exchange, dropping the
    /// oldest past the cap.
    pub fn record(&mut self, question: &str, answer: &str, settings: &Settings) {
        self.turns.push(SideTurn {
            question: question.trim().to_owned(),
            answer: answer.to_owned(),
        });
        let cap = settings.loop_side_thread_max_turns.max(1) as usize;
        while self.turns.len() > cap {
            self.turns.remove(0);
        }
    }

    /// The kept exchanges, oldest first.
    pub fn turns(&self) -> &[SideTurn] {
        &self.turns
    }

    /// Forget the thread.
    pub fn clear(&mut self) {
        self.turns.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn gate_allows_reads_and_refuses_the_rest() {
        assert!(allows("read_file", Some(ToolClass::ReadOnly)));
        assert!(allows("device_state", Some(ToolClass::PhoneRead)));
        assert!(!allows("write_file", Some(ToolClass::WorldActing)));
        assert!(!allows("web_fetch", Some(ToolClass::NetworkRead)));
        assert!(!allows("unknown_tool", None));
        assert!(!allows("task", Some(ToolClass::ReadOnly)));
        assert!(!allows("http_request", Some(ToolClass::ReadOnly)));
        assert!(!allows("browser_tap", Some(ToolClass::ReadOnly)));
        assert!(!allows("mcp__files__read", Some(ToolClass::ReadOnly)));
        assert!(refusal("task").contains("not available in a side question"));
    }

    #[test]
    fn prompt_wraps_and_marks_the_boundary() {
        let p = prompt("  what time is it? ");
        assert!(p.starts_with("<side_question>"));
        assert!(p.contains("what time is it?"));
        assert!(p.contains("never see this exchange"));
    }

    #[test]
    fn pending_calls_close_with_placeholders() {
        let messages = vec![
            serde_json::json!({"role":"user","content":"go"}),
            serde_json::json!({"role":"assistant","content":"","tool_calls":[{"id":"c1","name":"read_file"},{"id":"c2","name":"read_file"}]}),
            serde_json::json!({"role":"tool","content":"done","tool_call_id":"c1","tool_name":"read_file"}),
        ];
        let closed = close_pending_calls(&messages);
        assert_eq!(closed.len(), 4);
        assert_eq!(closed[3]["tool_call_id"], "c2");
        assert_eq!(closed[3]["content"], PENDING_RESULT);
        // No pending calls: unchanged.
        let plain = vec![serde_json::json!({"role":"user","content":"hi"})];
        assert_eq!(close_pending_calls(&plain), plain);
    }

    #[test]
    fn request_is_prefix_plus_thread_plus_question() {
        let main = vec![serde_json::json!({"role":"user","content":"main task"})];
        let history = vec![SideTurn {
            question: "first?".to_owned(),
            answer: "first answer".to_owned(),
        }];
        let req = request_messages(&main, "second?", &history, &settings());
        assert_eq!(req.len(), 4);
        assert_eq!(req[0]["content"], "main task");
        assert_eq!(req[1]["content"], "first answer");
        assert!(req[3]["content"].as_str().unwrap().contains("second?"));
    }

    #[test]
    fn thread_is_bounded() {
        let mut s = settings();
        s.loop_side_thread_max_turns = 2;
        let mut thread = SideThread::new();
        thread.record("q1", "a1", &s);
        thread.record("q2", "a2", &s);
        thread.record("q3", "a3", &s);
        assert_eq!(thread.turns().len(), 2);
        assert_eq!(thread.turns()[0].question, "q2");
    }
}

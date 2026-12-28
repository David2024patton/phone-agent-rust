//! The child loop: a nested agent run over the door,
//! returning only its final answer. Ported from the
//! original's runSubagent in shape:
//!
//! - No step cap and no time limit (the original's user
//!   decision, and this tree's run record law): the loop
//!   runs until the door answers with no tool calls, the
//!   door fails, or a stop is requested.
//! - The tool set is the parent registry's, filtered:
//!   the subagent tools, the question tool, and the
//!   memory write tool are never offered (no recursion,
//!   no questions), and in the default read-only shape
//!   only the read classes are offered. Action classes
//!   join only when the action tools switch is on for
//!   this call, which the caller decides (never for
//!   background delegates).
//! - A child never gains a tool or a class the parent
//!   does not hold: every offered tool comes from the
//!   parent's own registry, and every call is checked
//!   against the parent's classification for that tool
//!   before it runs. A call the filter refuses comes
//!   back to the child as a plain tool result saying so,
//!   never as a silent skip.
//! - An empty final reply earns exactly one nudge and
//!   one more door call, the original's shape; a second
//!   empty reply is a failure the parent can read.

use serde_json::Value;

use crate::config::SubagentsConfig;
use crate::contract::{child_may_use, class_is_child_read_only};
use crate::door::{assistant_calls_message, message, tool_message, ChatDoor};

/// The parent registry seam the child runs its tools
/// through: exactly the parent's schemas, the parent's
/// classification per tool, and the parent's lookup.
pub trait InnerTools: Send + Sync {
    /// The parent's offered tool schemas (wire shape).
    fn schemas(&self) -> Vec<Value>;
    /// The class word the parent registry classifies this
    /// tool under, or None when it does not classify it.
    fn class_of(&self, name: &str) -> Option<String>;
    /// Run one call through the parent registry. Returns
    /// (result text, is error).
    fn call(&self, name: &str, arguments: &Value) -> (String, bool);
}

/// What the child loop needs to run one delegate.
pub struct ChildJob<'a> {
    /// The task text, the child's whole brief.
    pub prompt: &'a str,
    /// The exact model id the child runs on.
    pub model: &'a str,
    /// True when action classes are allowed for this call.
    pub action_tools: bool,
    /// The stop flag the loop checks between steps.
    pub stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Step sink: one plain line per inner tool call,
    /// names only, for the run record's step tail.
    pub on_step: &'a dyn Fn(&str),
}

/// How one child run ended.
#[derive(Debug, Clone, PartialEq)]
pub struct ChildOutcome {
    /// The final answer, or the failure text.
    pub text: String,
    /// True when the child failed or was stopped.
    pub is_error: bool,
    /// True when a stop ended the run.
    pub stopped: bool,
}

/// The tool schemas a child is offered, filtered from
/// the parent's own list by name and by class.
pub fn offered_tools(inner: &dyn InnerTools, action_tools: bool) -> Vec<Value> {
    inner
        .schemas()
        .into_iter()
        .filter(|schema| {
            let Some(name) = schema
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(|n| n.as_str())
            else {
                return false;
            };
            if !child_may_use(name) {
                return false;
            }
            match inner.class_of(name) {
                Some(word) => action_tools || class_is_child_read_only(&word),
                None => false,
            }
        })
        .collect()
}

/// Whether one inner call may run under this child's
/// shape, with the refusal text when it may not.
fn call_allowed(inner: &dyn InnerTools, name: &str, action_tools: bool) -> Result<(), String> {
    if !child_may_use(name) {
        return Err(format!(
            "The tool {name} did not run: subagents cannot use it."
        ));
    }
    match inner.class_of(name) {
        Some(word) if action_tools || class_is_child_read_only(&word) => Ok(()),
        Some(_) => Err(format!(
            "The tool {name} did not run: this subagent is read-only, and {name} is not a read-only tool. The user can enable subagent action tools in Settings."
        )),
        None => Err(format!(
            "The tool {name} did not run: the parent run does not hold it."
        )),
    }
}

/// Run one child to its end. Blocking; the caller runs
/// background delegates on their own thread.
pub fn run_child(
    door: &dyn ChatDoor,
    inner: &dyn InnerTools,
    config: &SubagentsConfig,
    job: &ChildJob,
) -> ChildOutcome {
    let tools = offered_tools(inner, job.action_tools);
    let system = if job.action_tools {
        &config.system_action
    } else {
        &config.system_read_only
    };
    let mut messages: Vec<Value> = vec![message("system", system), message("user", job.prompt)];
    let mut nudged = false;
    loop {
        if job.stop.load(std::sync::atomic::Ordering::SeqCst) {
            return ChildOutcome {
                text: "Stopped by user.".to_string(),
                is_error: true,
                stopped: true,
            };
        }
        let reply = match door.complete(job.model, &messages, &tools) {
            Ok(reply) => reply,
            Err(error) => {
                return ChildOutcome {
                    text: error,
                    is_error: true,
                    stopped: false,
                };
            }
        };
        if reply.calls.is_empty() {
            if reply.text.trim().is_empty() && !nudged {
                nudged = true;
                messages.push(message("user", &config.empty_reply_nudge));
                continue;
            }
            if reply.text.trim().is_empty() {
                return ChildOutcome {
                    text: "The subagent returned no answer.".to_string(),
                    is_error: true,
                    stopped: false,
                };
            }
            return ChildOutcome {
                text: reply.text,
                is_error: false,
                stopped: false,
            };
        }
        if !reply.text.trim().is_empty() {
            (job.on_step)(&format!("note: {}", first_line(&reply.text)));
        }
        messages.push(assistant_calls_message(&reply.text, &reply.calls));
        for call in &reply.calls {
            (job.on_step)(&format!("tool: {}", call.name));
            let (text, _is_error) = match call_allowed(inner, &call.name, job.action_tools) {
                Ok(()) => inner.call(&call.name, &call.arguments),
                Err(refusal) => (refusal, true),
            };
            messages.push(tool_message(&call.id, &text));
        }
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door::{DoorCall, DoorReply};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// A scripted door: replies come from the queue.
    struct FakeDoor {
        replies: Mutex<Vec<DoorReply>>,
        seen_tools: Mutex<Vec<Vec<Value>>>,
    }

    impl FakeDoor {
        fn new(replies: Vec<DoorReply>) -> Self {
            Self {
                replies: Mutex::new(replies),
                seen_tools: Mutex::new(Vec::new()),
            }
        }
    }

    impl ChatDoor for FakeDoor {
        fn complete(
            &self,
            _model: &str,
            _messages: &[Value],
            tools: &[Value],
        ) -> Result<DoorReply, String> {
            self.seen_tools.lock().unwrap().push(tools.to_vec());
            let mut replies = self.replies.lock().unwrap();
            if replies.is_empty() {
                Err("door script exhausted".to_string())
            } else {
                Ok(replies.remove(0))
            }
        }

        fn catalog(&self) -> Result<Vec<String>, String> {
            Ok(vec!["m1".to_string()])
        }
    }

    /// A fake parent registry with one read tool, one
    /// world tool, and the excluded names.
    struct FakeInner {
        calls: AtomicUsize,
    }

    fn schema(name: &str) -> Value {
        serde_json::json!({
            "type": "function",
            "function": { "name": name, "parameters": { "type": "object" } }
        })
    }

    impl InnerTools for FakeInner {
        fn schemas(&self) -> Vec<Value> {
            vec![
                schema("read_file"),
                schema("write_file"),
                schema("task"),
                schema("ask_user"),
                schema("remember"),
                schema("mystery"),
            ]
        }

        fn class_of(&self, name: &str) -> Option<String> {
            match name {
                "read_file" => Some("read_only".to_string()),
                "write_file" => Some("world_acting".to_string()),
                "task" | "ask_user" => Some("read_only".to_string()),
                "remember" => Some("world_acting".to_string()),
                _ => None,
            }
        }

        fn call(&self, name: &str, _arguments: &Value) -> (String, bool) {
            self.calls.fetch_add(1, Ordering::SeqCst);
            (format!("ran {name}"), false)
        }
    }

    fn job<'a>(
        prompt: &'a str,
        action_tools: bool,
        stop: &'a Arc<AtomicBool>,
        on_step: &'a dyn Fn(&str),
    ) -> ChildJob<'a> {
        ChildJob {
            prompt,
            model: "m1",
            action_tools,
            stop: stop.clone(),
            on_step,
        }
    }

    #[test]
    fn offered_tools_exclude_recursion_questions_and_world_by_default() {
        let inner = FakeInner {
            calls: AtomicUsize::new(0),
        };
        let offered = offered_tools(&inner, false);
        let names: Vec<&str> = offered
            .iter()
            .map(|s| s["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["read_file"]);
        let offered_action = offered_tools(&inner, true);
        let names: Vec<&str> = offered_action
            .iter()
            .map(|s| s["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["read_file", "write_file"]);
    }

    #[test]
    fn child_runs_tools_then_returns_only_the_final_answer() {
        let door = FakeDoor::new(vec![
            DoorReply {
                text: String::new(),
                calls: vec![DoorCall {
                    id: "c1".to_string(),
                    name: "read_file".to_string(),
                    arguments: serde_json::json!({ "path": "a.txt" }),
                }],
            },
            DoorReply {
                text: "the final answer".to_string(),
                calls: Vec::new(),
            },
        ]);
        let inner = FakeInner {
            calls: AtomicUsize::new(0),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let steps: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let on_step = |line: &str| steps.lock().unwrap().push(line.to_string());
        let outcome = run_child(
            &door,
            &inner,
            &SubagentsConfig::default(),
            &job("do it", false, &stop, &on_step),
        );
        assert!(!outcome.is_error);
        assert_eq!(outcome.text, "the final answer");
        assert_eq!(inner.calls.load(Ordering::SeqCst), 1);
        assert_eq!(steps.lock().unwrap().len(), 1);
    }

    #[test]
    fn read_only_child_refuses_a_world_call_as_a_tool_result() {
        let door = FakeDoor::new(vec![
            DoorReply {
                text: String::new(),
                calls: vec![DoorCall {
                    id: "c1".to_string(),
                    name: "write_file".to_string(),
                    arguments: serde_json::json!({}),
                }],
            },
            DoorReply {
                text: "could not write, noted".to_string(),
                calls: Vec::new(),
            },
        ]);
        let inner = FakeInner {
            calls: AtomicUsize::new(0),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let on_step = |_line: &str| {};
        let outcome = run_child(
            &door,
            &inner,
            &SubagentsConfig::default(),
            &job("do it", false, &stop, &on_step),
        );
        assert!(!outcome.is_error);
        assert_eq!(inner.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn stop_flag_ends_the_run_as_stopped() {
        let door = FakeDoor::new(vec![]);
        let inner = FakeInner {
            calls: AtomicUsize::new(0),
        };
        let stop = Arc::new(AtomicBool::new(true));
        let on_step = |_line: &str| {};
        let outcome = run_child(
            &door,
            &inner,
            &SubagentsConfig::default(),
            &job("do it", false, &stop, &on_step),
        );
        assert!(outcome.is_error);
        assert!(outcome.stopped);
    }

    #[test]
    fn empty_reply_earns_one_nudge_then_fails() {
        let door = FakeDoor::new(vec![DoorReply::default(), DoorReply::default()]);
        let inner = FakeInner {
            calls: AtomicUsize::new(0),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let on_step = |_line: &str| {};
        let outcome = run_child(
            &door,
            &inner,
            &SubagentsConfig::default(),
            &job("do it", false, &stop, &on_step),
        );
        assert!(outcome.is_error);
        assert!(outcome.text.contains("no answer"));
    }

    #[test]
    fn door_failure_is_the_child_failure() {
        let door = FakeDoor::new(vec![]);
        let inner = FakeInner {
            calls: AtomicUsize::new(0),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let on_step = |_line: &str| {};
        let outcome = run_child(
            &door,
            &inner,
            &SubagentsConfig::default(),
            &job("do it", false, &stop, &on_step),
        );
        assert!(outcome.is_error);
        assert!(outcome.text.contains("door script exhausted"));
    }
}

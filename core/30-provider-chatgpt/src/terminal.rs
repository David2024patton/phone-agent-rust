//! Strict validation of a completed response, the
//! original's terminal rule: the completed event's
//! output is authoritative (falling back to the
//! output_item.done items when the terminal output is
//! empty), tool calls are released only from that
//! output and only after every call validates: its
//! namespace is the tool namespace when one is named,
//! its call id is non-blank, its name is one of the
//! requested tools, and its arguments parse as a JSON
//! object. Reasoning items with non-blank encrypted
//! content are collected for state replay.

use crate::protocol::Config;

/// The outcome of validating one completed response.
#[derive(Debug, Clone, PartialEq)]
pub enum TerminalCheck {
    /// The response did not complete; refuse with this
    /// plain-words reason.
    Failed(String),
    /// Validated: the tool calls to release as
    /// (call_id, name, arguments) and the reasoning
    /// items to store as response state.
    Completed {
        /// Validated tool calls, in output order.
        calls: Vec<(String, String, String)>,
        /// Reasoning items with encrypted content.
        reasoning_items: Vec<serde_json::Value>,
    },
}

/// Validate the terminal output of one response.
/// `terminal_output` is the completed event's output
/// array; `finished_items` is the output_item.done
/// collection used when the terminal output is empty.
/// `status` is the completed response's status word.
pub fn validate_terminal(
    config: &Config,
    status: Option<&str>,
    terminal_output: &[serde_json::Value],
    finished_items: &[serde_json::Value],
    tool_names: &[String],
) -> TerminalCheck {
    if status != Some("completed") {
        return TerminalCheck::Failed("ChatGPT did not complete this response.".to_owned());
    }
    let output: &[serde_json::Value] = if terminal_output.is_empty() {
        finished_items
    } else {
        terminal_output
    };
    let reasoning_items: Vec<serde_json::Value> = output
        .iter()
        .filter(|item| {
            item.get("type").and_then(|v| v.as_str()) == Some("reasoning")
                && item
                    .get("encrypted_content")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.trim().is_empty())
        })
        .cloned()
        .collect();
    let mut calls = Vec::new();
    for item in output {
        if item.get("type").and_then(|v| v.as_str()) != Some("function_call") {
            continue;
        }
        let namespace = item.get("namespace").and_then(|v| v.as_str());
        let id = item.get("call_id").and_then(|v| v.as_str()).unwrap_or("");
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let args = item.get("arguments").and_then(|v| v.as_str());
        let args_ok = args.is_some_and(|a| {
            serde_json::from_str::<serde_json::Value>(a)
                .map(|v| v.is_object())
                .unwrap_or(false)
        });
        if (namespace.is_some() && namespace != Some(config.namespace()))
            || id.trim().is_empty()
            || !tool_names.iter().any(|t| t == name)
            || !args_ok
        {
            return TerminalCheck::Failed("ChatGPT returned an invalid tool call.".to_owned());
        }
        calls.push((
            id.to_owned(),
            name.to_owned(),
            args.unwrap_or("").to_owned(),
        ));
    }
    TerminalCheck::Completed {
        calls,
        reasoning_items,
    }
}

/// The mid-stream namespace guard: a function_call item
/// arriving before completion whose namespace is named
/// and is not the tool namespace fails the stream with
/// the original's wording.
pub fn mid_stream_namespace_ok(config: &Config, item: &serde_json::Value) -> Result<(), String> {
    if item.get("type").and_then(|v| v.as_str()) == Some("function_call") {
        if let Some(namespace) = item.get("namespace").and_then(|v| v.as_str()) {
            if namespace != config.namespace() {
                return Err("ChatGPT returned an unknown tool namespace.".to_owned());
            }
        }
    }
    Ok(())
}

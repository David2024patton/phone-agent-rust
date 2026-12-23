//! Building the request body for an OpenAI responses
//! call, the third wire the harness pool speaks.
//!
//! The same conversation the chat builder carries (see
//! `request`) is reshaped into the responses form, where
//! the message list is called `input` and tool plumbing
//! rides as its own item types:
//!
//! - Text rows (system, user, assistant) become message
//!   items `{role, content}` with plain string content.
//! - An assistant row's tool calls become `function_call`
//!   items, one per call.
//! - A `tool` row becomes a `function_call_output` item.
//! - Tools convert from the OpenAI chat shape to the flat
//!   `{type: "function", name, description, parameters}`.

use crate::request::{tool_function_parts, ChatMessage};

/// Serialize one OpenAI responses request body for the
/// conversation. `max_output_tokens` rides along only
/// when the cap is above zero, and `tools` only when it
/// is `Some` and a non-empty array.
pub fn build_body_responses(
    messages: &[ChatMessage],
    model: &str,
    max_tokens: u32,
    tools: Option<&serde_json::Value>,
) -> String {
    let mut input: Vec<serde_json::Value> = Vec::new();
    for message in messages {
        if message.role == "tool" {
            input.push(serde_json::json!({
                "type": "function_call_output",
                "call_id": message.tool_call_id.clone().unwrap_or_default(),
                "output": message.content,
            }));
            continue;
        }
        if !message.content.is_empty() || message.tool_calls.is_none() {
            input.push(serde_json::json!({
                "role": message.role,
                "content": message.content,
            }));
        }
        if let Some(calls) = &message.tool_calls {
            for call in calls {
                input.push(serde_json::json!({
                    "type": "function_call",
                    "call_id": call.id,
                    "name": call.name,
                    "arguments": call.arguments,
                }));
            }
        }
    }
    let mut body = serde_json::json!({
        "model": model,
        "input": input,
    });
    if max_tokens > 0 {
        body["max_output_tokens"] = serde_json::json!(max_tokens);
    }
    if let Some(tools) = tools.and_then(|t| t.as_array()).filter(|a| !a.is_empty()) {
        let converted: Vec<serde_json::Value> = tools
            .iter()
            .map(|tool| {
                let (name, description, parameters) = tool_function_parts(tool);
                let mut entry = serde_json::json!({
                    "type": "function",
                    "name": name,
                    "parameters": parameters,
                });
                if let Some(description) = description {
                    entry["description"] = serde_json::json!(description);
                }
                entry
            })
            .collect();
        body["tools"] = serde_json::json!(converted);
    }
    body.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_anthropic::tests::{sample_conversation, sample_tools};

    #[test]
    fn conversation_lands_in_responses_shape() {
        let body = build_body_responses(&sample_conversation(), "m", 256, None);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["model"], "m");
        assert_eq!(v["max_output_tokens"], 256);
        let input = v["input"].as_array().expect("input array");
        assert_eq!(input.len(), 4);
        assert_eq!(
            input[0],
            serde_json::json!({
                "role": "system",
                "content": "Be brief.",
            })
        );
        assert_eq!(
            input[1],
            serde_json::json!({
                "role": "user",
                "content": "Weather in Louisville?",
            })
        );
        assert_eq!(
            input[2],
            serde_json::json!({
                "type": "function_call",
                "call_id": "call_1",
                "name": "lookup_weather",
                "arguments": "{\"city\":\"Louisville\"}",
            })
        );
        assert_eq!(
            input[3],
            serde_json::json!({
                "type": "function_call_output",
                "call_id": "call_1",
                "output": "sunny",
            })
        );
        assert!(v.get("tools").is_none());
    }

    #[test]
    fn zero_cap_omits_max_output_tokens() {
        let body = build_body_responses(&sample_conversation(), "m", 0, None);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert!(v.get("max_output_tokens").is_none());
    }

    #[test]
    fn tools_convert_to_flat_function_shape() {
        let tools = sample_tools();
        let body = build_body_responses(&sample_conversation(), "m", 8, Some(&tools));
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(
            v["tools"],
            serde_json::json!([{
                "type": "function",
                "name": "lookup_weather",
                "description": "Look up the weather for a city.",
                "parameters": {
                    "type": "object",
                    "properties": {"city": {"type": "string"}},
                },
            }])
        );
    }
}

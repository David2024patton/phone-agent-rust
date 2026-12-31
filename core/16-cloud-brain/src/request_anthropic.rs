//! Building the request body for an Anthropic messages
//! call, the second wire the harness pool speaks.
//!
//! The same conversation the chat builder carries (see
//! `request`) is reshaped into the Anthropic form:
//!
//! - System rows leave the message list and are
//!   concatenated into one top-level `system` string.
//! - An assistant row's tool calls become `tool_use`
//!   content blocks; the arguments string is parsed back
//!   into a JSON object for `input` (an empty object when
//!   it does not parse, never a dropped call).
//! - A `tool` row becomes a user message carrying one
//!   `tool_result` content block.
//! - Tools convert from the OpenAI shape to
//!   `{name, description, input_schema}`.
//!
//! Anthropic refuses a request without `max_tokens`, so a
//! zero cap (which the chat wire reads as "the door
//! decides") lands on [`ANTHROPIC_DEFAULT_MAX_TOKENS`]
//! here instead of being omitted.

use crate::request::{tool_function_parts, ChatMessage};

/// The `max_tokens` used when the caller passes no cap.
/// Anthropic requires the field; this is the floor a
/// cap-less request rides on, and it is the config
/// default itself (`pa_config::DEFAULT_MAX_TOKENS`, the
/// shipped value of the `max_tokens` setting), not a
/// tuned limit of this builder's own. Before 0.36.132
/// this constant carried its own hard-coded 1024.
pub const ANTHROPIC_DEFAULT_MAX_TOKENS: u32 = pa_config::DEFAULT_MAX_TOKENS;

/// Serialize one Anthropic messages request body for the
/// conversation. `tools` rides along only when it is
/// `Some` and a non-empty array.
pub fn build_body_anthropic(
    messages: &[ChatMessage],
    model: &str,
    max_tokens: u32,
    tools: Option<&serde_json::Value>,
) -> String {
    let mut system_parts: Vec<&str> = Vec::new();
    let mut out: Vec<serde_json::Value> = Vec::new();
    for message in messages {
        match message.role.as_str() {
            "system" => system_parts.push(&message.content),
            "tool" => out.push(serde_json::json!({
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": message.tool_call_id.clone().unwrap_or_default(),
                    "content": message.content,
                }],
            })),
            "assistant" if message.tool_calls.is_some() => {
                let mut blocks: Vec<serde_json::Value> = Vec::new();
                if !message.content.is_empty() {
                    blocks.push(serde_json::json!({
                        "type": "text",
                        "text": message.content,
                    }));
                }
                for call in message.tool_calls.as_deref().unwrap_or(&[]) {
                    let input: serde_json::Value = serde_json::from_str(&call.arguments)
                        .unwrap_or_else(|_| serde_json::json!({}));
                    blocks.push(serde_json::json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": input,
                    }));
                }
                out.push(serde_json::json!({
                    "role": "assistant",
                    "content": blocks,
                }));
            }
            role => out.push(serde_json::json!({
                "role": role,
                "content": message.content,
            })),
        }
    }
    let mut body = serde_json::json!({
        "model": model,
        "max_tokens": if max_tokens > 0 {
            max_tokens
        } else {
            ANTHROPIC_DEFAULT_MAX_TOKENS
        },
        "messages": out,
    });
    if !system_parts.is_empty() {
        body["system"] = serde_json::json!(system_parts.join("\n"));
    }
    if let Some(tools) = tools.and_then(|t| t.as_array()).filter(|a| !a.is_empty()) {
        let converted: Vec<serde_json::Value> = tools
            .iter()
            .map(|tool| {
                let (name, description, parameters) = tool_function_parts(tool);
                let mut entry = serde_json::json!({
                    "name": name,
                    "input_schema": parameters,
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
pub(crate) mod tests {
    use super::*;
    use crate::request::ToolCallOut;

    pub(crate) fn sample_conversation() -> Vec<ChatMessage> {
        vec![
            ChatMessage {
                role: "system".to_owned(),
                content: "Be brief.".to_owned(),
                ..ChatMessage::default()
            },
            ChatMessage {
                role: "user".to_owned(),
                content: "Weather in Louisville?".to_owned(),
                ..ChatMessage::default()
            },
            ChatMessage {
                role: "assistant".to_owned(),
                content: String::new(),
                tool_calls: Some(vec![ToolCallOut {
                    id: "call_1".to_owned(),
                    name: "lookup_weather".to_owned(),
                    arguments: "{\"city\":\"Louisville\"}".to_owned(),
                }]),
                tool_call_id: None,
            },
            ChatMessage {
                role: "tool".to_owned(),
                content: "sunny".to_owned(),
                tool_calls: None,
                tool_call_id: Some("call_1".to_owned()),
            },
        ]
    }

    pub(crate) fn sample_tools() -> serde_json::Value {
        serde_json::json!([{
            "type": "function",
            "function": {
                "name": "lookup_weather",
                "description": "Look up the weather for a city.",
                "parameters": {
                    "type": "object",
                    "properties": {"city": {"type": "string"}},
                },
            },
        }])
    }

    #[test]
    fn conversation_lands_in_anthropic_shape() {
        let body = build_body_anthropic(&sample_conversation(), "m", 256, None);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["model"], "m");
        assert_eq!(v["max_tokens"], 256);
        assert_eq!(v["system"], "Be brief.");
        let messages = v["messages"].as_array().expect("messages array");
        assert_eq!(messages.len(), 3);
        assert_eq!(
            messages[0],
            serde_json::json!({
                "role": "user",
                "content": "Weather in Louisville?",
            })
        );
        assert_eq!(
            messages[1],
            serde_json::json!({
                "role": "assistant",
                "content": [{
                    "type": "tool_use",
                    "id": "call_1",
                    "name": "lookup_weather",
                    "input": {"city": "Louisville"},
                }],
            })
        );
        assert_eq!(
            messages[2],
            serde_json::json!({
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": "call_1",
                    "content": "sunny",
                }],
            })
        );
        assert!(v.get("tools").is_none());
    }

    #[test]
    fn zero_cap_uses_the_anthropic_floor() {
        let body = build_body_anthropic(&sample_conversation(), "m", 0, None);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["max_tokens"], ANTHROPIC_DEFAULT_MAX_TOKENS);
        // The floor is the config default itself (0.36.132),
        // never a number of this builder's own.
        assert_eq!(ANTHROPIC_DEFAULT_MAX_TOKENS, pa_config::DEFAULT_MAX_TOKENS);
        assert_eq!(v["max_tokens"], pa_config::Settings::default().max_tokens);
    }

    #[test]
    fn unparseable_arguments_become_an_empty_input_object() {
        let mut conversation = sample_conversation();
        conversation[2].tool_calls = Some(vec![ToolCallOut {
            id: "call_9".to_owned(),
            name: "lookup_weather".to_owned(),
            arguments: "not json".to_owned(),
        }]);
        let body = build_body_anthropic(&conversation, "m", 8, None);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(
            v["messages"][1]["content"][0]["input"],
            serde_json::json!({})
        );
    }

    #[test]
    fn tools_convert_to_input_schema_shape() {
        let tools = sample_tools();
        let body = build_body_anthropic(&sample_conversation(), "m", 8, Some(&tools));
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(
            v["tools"],
            serde_json::json!([{
                "name": "lookup_weather",
                "description": "Look up the weather for a city.",
                "input_schema": {
                    "type": "object",
                    "properties": {"city": {"type": "string"}},
                },
            }])
        );
    }
}

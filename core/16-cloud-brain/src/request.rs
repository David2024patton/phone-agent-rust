//! Building the request body for an OpenAI-style chat
//! completions call.
//!
//! The body is always a streaming request: `stream` is true,
//! and the reply is read back through the SSE parser in
//! [`crate::sse`]. The shape is the plain OpenAI one every
//! door in the preset catalog speaks: `model`, `messages`,
//! `max_tokens`, `stream`.
//!
//! Tool plumbing rides along only when it is present: an
//! assistant message may carry the tool calls it made, a
//! `tool` message carries the id of the call it answers,
//! and [`build_body_with_tools`] adds a top-level `tools`
//! array when the caller supplies one. A conversation that
//! uses none of it serializes exactly as it did before the
//! plumbing existed.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One tool call on an outgoing assistant message.
///
/// Serializes to the OpenAI shape:
/// `{"id": ..., "type": "function", "function": {"name":
/// ..., "arguments": ...}}`, and deserializes from it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolCallOut {
    /// The call id the tool result answers.
    pub id: String,
    /// The function name.
    pub name: String,
    /// The arguments string, as the model produced it.
    pub arguments: String,
}

/// The nested `function` object of a tool call on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
struct FunctionWire {
    #[serde(default)]
    name: String,
    #[serde(default)]
    arguments: String,
}

/// A tool call exactly as it sits on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ToolCallOutWire {
    #[serde(default)]
    id: String,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    function: FunctionWire,
}

impl Serialize for ToolCallOut {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ToolCallOutWire {
            id: self.id.clone(),
            kind: "function".to_owned(),
            function: FunctionWire {
                name: self.name.clone(),
                arguments: self.arguments.clone(),
            },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ToolCallOut {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = ToolCallOutWire::deserialize(deserializer)?;
        Ok(Self {
            id: wire.id,
            name: wire.function.name,
            arguments: wire.function.arguments,
        })
    }
}

/// One chat message: a role ("system", "user", "assistant",
/// or "tool") and its text, plus optional tool plumbing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Who is speaking: "system", "user", "assistant", or
    /// "tool".
    pub role: String,
    /// The message text. May be empty on an assistant
    /// message that carries only tool calls.
    pub content: String,
    /// The tool calls this assistant message made. Skipped
    /// in serialization when absent, so plain messages are
    /// unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCallOut>>,
    /// On a `tool` message, the id of the call this message
    /// answers. Skipped in serialization when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

/// Serialize one chat completions request body.
///
/// `max_tokens` rides along only when it is above zero; a zero
/// cap means "the door decides", and some doors reject an
/// explicit zero.
pub fn build_body(messages: &[ChatMessage], model: &str, max_tokens: u32) -> String {
    build_body_inner(messages, model, max_tokens, None)
}

/// Like [`build_body`], plus a top-level `tools` array
/// copied from `tools` when it is `Some`. When `tools` is
/// `None` the body is exactly what [`build_body`] produces.
pub fn build_body_with_tools(
    messages: &[ChatMessage],
    model: &str,
    max_tokens: u32,
    tools: Option<&serde_json::Value>,
) -> String {
    build_body_inner(messages, model, max_tokens, tools)
}

fn build_body_inner(
    messages: &[ChatMessage],
    model: &str,
    max_tokens: u32,
    tools: Option<&serde_json::Value>,
) -> String {
    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": true,
    });
    if max_tokens > 0 {
        body["max_tokens"] = serde_json::json!(max_tokens);
    }
    if let Some(tools) = tools {
        body["tools"] = tools.clone();
    }
    body.to_string()
}

/// Build a request body from the shell's messages JSON: an
/// array of `{"role": ..., "content": ...}` objects.
///
/// Tool plumbing is carried through when a row has it:
/// `tool_calls` on an assistant row and `tool_call_id` on a
/// `tool` row. A `tool` row with a `tool_call_id` and
/// content is valid, and an assistant row may carry
/// `tool_calls` with empty (or omitted) content.
///
/// Returns `None` when the JSON does not parse into that
/// shape, so the caller can refuse in plain words instead of
/// sending a broken request. A row with no role, and a row
/// with no content that is not one of the tool shapes
/// above, are rejected.
pub fn build_body_from_json(messages_json: &str, model: &str, max_tokens: u32) -> Option<String> {
    let messages = parse_messages_from_json(messages_json)?;
    Some(build_body(&messages, model, max_tokens))
}

/// Merge a thinking patch (a JSON object string, the
/// native fields of one NG10 resolution) into a built
/// request body: each top-level key of the patch is set
/// on the body, replacing any key the builder already
/// set, with ONE refinement (NG10 R3): when both the body
/// and the patch carry an OBJECT under the same key, the
/// two objects merge field by field, the patch winning
/// per field, instead of the patch object replacing the
/// body's whole. The Gemini builder opens
/// `generationConfig` with the output cap and the Gemini
/// patch carries `generationConfig.thinkingConfig`; the
/// wire wants one `generationConfig` holding both, which
/// is how the original's provider builds it. No other
/// wire's patch keys ever collide with a builder key
/// (Anthropic's `thinking` and `output_config`, the
/// responses `reasoning` and `include`, and the chat
/// roads' `reasoning` fields are never builder keys), so
/// their merges are unchanged; the recursive merge the
/// custom mapping layer needs is R5's separate seam, not
/// this one. An empty or unparseable patch, or a patch
/// that is not an object, leaves the body exactly as
/// built; a body that does not parse (it always does,
/// the builders here made it) is returned untouched
/// rather than lost.
pub fn merge_patch(body: String, patch_json: &str) -> String {
    if patch_json.trim().is_empty() {
        return body;
    }
    let Ok(patch) = serde_json::from_str::<serde_json::Value>(patch_json) else {
        return body;
    };
    let Some(patch) = patch.as_object() else {
        return body;
    };
    if patch.is_empty() {
        return body;
    }
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&body) else {
        return body;
    };
    let Some(object) = value.as_object_mut() else {
        return body;
    };
    for (key, field) in patch {
        match (object.get_mut(key), field) {
            (
                Some(serde_json::Value::Object(existing)),
                serde_json::Value::Object(patch_object),
            ) => {
                for (inner_key, inner_field) in patch_object {
                    existing.insert(inner_key.clone(), inner_field.clone());
                }
            }
            _ => {
                object.insert(key.clone(), field.clone());
            }
        }
    }
    value.to_string()
}

/// Parse the shell's messages JSON into chat messages, or
/// `None` when it does not parse into that shape. The wire
/// builders in `request_anthropic` and `request_responses`
/// start from the same rows this parses, so every wire
/// carries the same conversation.
pub fn parse_messages_from_json(messages_json: &str) -> Option<Vec<ChatMessage>> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(messages_json).ok()?;
    let mut messages = Vec::with_capacity(rows.len());
    for row in &rows {
        messages.push(parse_message_row(row)?);
    }
    Some(messages)
}

/// The name, description, and parameter schema of one
/// OpenAI-style tool entry, read from the nested `function`
/// object when the entry carries one and from the entry
/// itself otherwise. A missing name reads as "", a missing
/// description as `None`, and a missing schema as an empty
/// object schema; the per-wire builders decide how their
/// shape carries each piece.
pub(crate) fn tool_function_parts(
    tool: &serde_json::Value,
) -> (String, Option<String>, serde_json::Value) {
    let function = tool.get("function").unwrap_or(tool);
    let name = function
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("")
        .to_owned();
    let description = function
        .get("description")
        .and_then(|d| d.as_str())
        .map(str::to_owned);
    let parameters = function
        .get("parameters")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "type": "object" }));
    (name, description, parameters)
}

/// Parse one messages-JSON row into a [`ChatMessage`], or
/// `None` when the row does not carry what its role needs.
fn parse_message_row(row: &serde_json::Value) -> Option<ChatMessage> {
    let obj = row.as_object()?;
    let role = obj.get("role")?.as_str()?.to_owned();
    let tool_calls: Option<Vec<ToolCallOut>> = match obj.get("tool_calls") {
        None | Some(serde_json::Value::Null) => None,
        Some(calls) => Some(serde_json::from_value(calls.clone()).ok()?),
    };
    let tool_call_id: Option<String> = match obj.get("tool_call_id") {
        None | Some(serde_json::Value::Null) => None,
        Some(id) => Some(id.as_str()?.to_owned()),
    };
    let content = match obj.get("content") {
        Some(serde_json::Value::String(text)) => text.clone(),
        // An assistant tool-call row may use a null content.
        Some(serde_json::Value::Null) if role == "assistant" && tool_calls.is_some() => {
            String::new()
        }
        Some(_) => return None,
        None => {
            // Missing content is only carried by the tool
            // shapes: an assistant row with tool calls, or a
            // tool row answering a call.
            let tool_shape = (role == "assistant" && tool_calls.is_some())
                || (role == "tool" && tool_call_id.is_some());
            if !tool_shape {
                return None;
            }
            String::new()
        }
    };
    Some(ChatMessage {
        role,
        content,
        tool_calls,
        tool_call_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_patch_merges_one_object_level_and_replaces_the_rest() {
        // The Gemini shape: the builder's generationConfig
        // (the cap) and the patch's generationConfig (the
        // thinking config) fold into one object.
        let body = merge_patch(
            "{\"generationConfig\":{\"maxOutputTokens\":100},\"contents\":[]}".to_string(),
            "{\"generationConfig\":{\"thinkingConfig\":{\"thinkingBudget\":128}}}",
        );
        let v: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(v["generationConfig"]["maxOutputTokens"], 100);
        assert_eq!(
            v["generationConfig"]["thinkingConfig"],
            serde_json::json!({"thinkingBudget": 128})
        );
        // A scalar patch key still replaces whole, and a
        // patch field inside a shared object wins over the
        // builder's field of the same name.
        let body = merge_patch(
            "{\"reasoning\":{\"effort\":\"low\"},\"stream\":true}".to_string(),
            "{\"reasoning\":{\"effort\":\"high\"},\"stream\":false}",
        );
        let v: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(v["reasoning"], serde_json::json!({"effort": "high"}));
        assert_eq!(v["stream"], false);
    }

    fn sample() -> Vec<ChatMessage> {
        vec![
            ChatMessage {
                role: "system".to_owned(),
                content: "Be brief.".to_owned(),
                ..ChatMessage::default()
            },
            ChatMessage {
                role: "user".to_owned(),
                content: "Say hello.".to_owned(),
                ..ChatMessage::default()
            },
        ]
    }

    #[test]
    fn body_carries_model_messages_and_stream() {
        let body = build_body(&sample(), "kilo-auto/free", 256);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["model"], "kilo-auto/free");
        assert_eq!(v["stream"], true);
        assert_eq!(v["max_tokens"], 256);
        assert_eq!(v["messages"][0]["role"], "system");
        assert_eq!(v["messages"][0]["content"], "Be brief.");
        assert_eq!(v["messages"][1]["role"], "user");
        assert_eq!(v["messages"][1]["content"], "Say hello.");
    }

    #[test]
    fn plain_conversation_serializes_byte_identically_to_before() {
        // The exact body the pre-tool-plumbing code produced
        // for this sample: no tool keys anywhere.
        let body = build_body(&sample(), "kilo-auto/free", 256);
        assert_eq!(
            body,
            "{\"max_tokens\":256,\"messages\":[{\"content\":\"Be brief.\",\"role\":\"system\"},{\"content\":\"Say hello.\",\"role\":\"user\"}],\"model\":\"kilo-auto/free\",\"stream\":true}"
        );
    }

    #[test]
    fn zero_max_tokens_is_left_out() {
        let body = build_body(&sample(), "m", 0);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert!(v.get("max_tokens").is_none());
    }

    #[test]
    fn assistant_tool_calls_and_tool_message_serialize_in_openai_shape() {
        let messages = vec![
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
        ];
        let body = build_body(&messages, "m", 0);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(
            v["messages"][1]["tool_calls"],
            serde_json::json!([{
                "id": "call_1",
                "type": "function",
                "function": {
                    "name": "lookup_weather",
                    "arguments": "{\"city\":\"Louisville\"}",
                },
            }])
        );
        assert_eq!(v["messages"][1]["content"], "");
        assert_eq!(v["messages"][2]["role"], "tool");
        assert_eq!(v["messages"][2]["tool_call_id"], "call_1");
        assert_eq!(v["messages"][2]["content"], "sunny");
        assert!(v["messages"][0].get("tool_calls").is_none());
        assert!(v["messages"][0].get("tool_call_id").is_none());
    }

    #[test]
    fn with_tools_adds_tools_array_only_when_some() {
        let tools = serde_json::json!([{
            "type": "function",
            "function": {"name": "lookup_weather", "parameters": {"type": "object"}},
        }]);
        let with = build_body_with_tools(&sample(), "m", 8, Some(&tools));
        let v: serde_json::Value = serde_json::from_str(&with).expect("body is JSON");
        assert_eq!(v["tools"], tools);

        let without = build_body_with_tools(&sample(), "m", 8, None);
        assert_eq!(without, build_body(&sample(), "m", 8));
        let v: serde_json::Value = serde_json::from_str(&without).expect("body is JSON");
        assert!(v.get("tools").is_none());
    }

    #[test]
    fn from_json_round_trips_the_same_body() {
        let json = r#"[{"role":"user","content":"hi"}]"#;
        let body = build_body_from_json(json, "m", 8).expect("valid messages parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["messages"][0]["content"], "hi");
        assert_eq!(v["max_tokens"], 8);
    }

    #[test]
    fn from_json_carries_tool_plumbing_through() {
        let json = concat!(
            "[{\"role\":\"assistant\",\"content\":\"\",\"tool_calls\":[",
            "{\"id\":\"call_1\",\"type\":\"function\",\"function\":",
            "{\"name\":\"lookup_weather\",\"arguments\":\"{\\\"city\\\":\\\"Louisville\\\"}\"}}]},",
            "{\"role\":\"tool\",\"tool_call_id\":\"call_1\",\"content\":\"sunny\"}]"
        );
        let body = build_body_from_json(json, "m", 8).expect("tool rows parse");
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["messages"][0]["tool_calls"][0]["id"], "call_1");
        assert_eq!(v["messages"][0]["tool_calls"][0]["type"], "function");
        assert_eq!(
            v["messages"][0]["tool_calls"][0]["function"]["name"],
            "lookup_weather"
        );
        assert_eq!(
            v["messages"][0]["tool_calls"][0]["function"]["arguments"],
            "{\"city\":\"Louisville\"}"
        );
        assert_eq!(v["messages"][1]["role"], "tool");
        assert_eq!(v["messages"][1]["tool_call_id"], "call_1");
        assert_eq!(v["messages"][1]["content"], "sunny");
    }

    #[test]
    fn from_json_rejects_bad_shapes() {
        assert!(build_body_from_json("not json", "m", 8).is_none());
        assert!(build_body_from_json(r#"{"role":"user"}"#, "m", 8).is_none());
        assert!(build_body_from_json(r#"[{"role":"user"}]"#, "m", 8).is_none());
        // A row with no role is still rejected, tool fields
        // or not.
        assert!(build_body_from_json(r#"[{"content":"hi"}]"#, "m", 8).is_none());
        assert!(
            build_body_from_json(r#"[{"tool_call_id":"call_1","content":"sunny"}]"#, "m", 8)
                .is_none()
        );
    }
}

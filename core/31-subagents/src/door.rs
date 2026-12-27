//! The child door seam: one completion against the
//! provider serving the child. The production door (an
//! OpenAI chat completions call over HTTPS) lives in
//! app-core's subagent_jni; tests use scripted fakes. The
//! crate owns only the shapes: the messages and tools go
//! out as the wire JSON values the door speaks, and the
//! reply comes back as text plus tool calls.

use serde_json::Value;

/// One tool call a door reply carries.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorCall {
    /// The call id the door assigned.
    pub id: String,
    /// The tool name.
    pub name: String,
    /// The call arguments as one JSON value.
    pub arguments: Value,
}

/// One door reply: final text, tool calls, or both (a
/// reply with calls is not final, whatever text rides
/// along).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DoorReply {
    /// The reply text, possibly empty.
    pub text: String,
    /// The tool calls the reply asks for.
    pub calls: Vec<DoorCall>,
}

/// The door a child talks through.
pub trait ChatDoor: Send + Sync {
    /// One completion: `messages` are wire JSON message
    /// objects, `tools` the offered tool schemas in the
    /// same wire shape, `model` the exact model id.
    fn complete(
        &self,
        model: &str,
        messages: &[Value],
        tools: &[Value],
    ) -> Result<DoorReply, String>;

    /// The provider's model catalog ids, for the U6
    /// per-task model resolution.
    fn catalog(&self) -> Result<Vec<String>, String>;
}

/// Build one wire message object.
pub fn message(role: &str, content: &str) -> Value {
    serde_json::json!({ "role": role, "content": content })
}

/// Build the wire assistant message carrying tool calls,
/// so the door sees the same conversation shape the
/// parent loop uses.
pub fn assistant_calls_message(text: &str, calls: &[DoorCall]) -> Value {
    let wire_calls: Vec<Value> = calls
        .iter()
        .map(|call| {
            serde_json::json!({
                "id": call.id,
                "type": "function",
                "function": {
                    "name": call.name,
                    "arguments": call.arguments.to_string(),
                },
            })
        })
        .collect();
    serde_json::json!({
        "role": "assistant",
        "content": text,
        "tool_calls": wire_calls,
    })
}

/// Build one wire tool result message.
pub fn tool_message(call_id: &str, content: &str) -> Value {
    serde_json::json!({
        "role": "tool",
        "tool_call_id": call_id,
        "content": content,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_shapes_match_the_chat_wire() {
        let call = DoorCall {
            id: "c1".to_string(),
            name: "read_file".to_string(),
            arguments: serde_json::json!({ "path": "a.txt" }),
        };
        let msg = assistant_calls_message("looking", &[call]);
        assert_eq!(msg["role"], "assistant");
        assert_eq!(msg["tool_calls"][0]["function"]["name"], "read_file");
        assert_eq!(
            msg["tool_calls"][0]["function"]["arguments"],
            "{\"path\":\"a.txt\"}"
        );
        let tool = tool_message("c1", "contents");
        assert_eq!(tool["tool_call_id"], "c1");
        assert_eq!(message("user", "hi")["content"], "hi");
    }
}

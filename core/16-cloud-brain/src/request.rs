//! Building the request body for an OpenAI-style chat
//! completions call.
//!
//! The body is always a streaming request: `stream` is true,
//! and the reply is read back through the SSE parser in
//! [`crate::sse`]. The shape is the plain OpenAI one every
//! door in the preset catalog speaks: `model`, `messages`,
//! `max_tokens`, `stream`.

use serde::{Deserialize, Serialize};

/// One chat message: a role ("system", "user", "assistant")
/// and its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Who is speaking: "system", "user", or "assistant".
    pub role: String,
    /// The message text.
    pub content: String,
}

/// Serialize one chat completions request body.
///
/// `max_tokens` rides along only when it is above zero; a zero
/// cap means "the door decides", and some doors reject an
/// explicit zero.
pub fn build_body(messages: &[ChatMessage], model: &str, max_tokens: u32) -> String {
    let mut body = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": true,
    });
    if max_tokens > 0 {
        body["max_tokens"] = serde_json::json!(max_tokens);
    }
    body.to_string()
}

/// Build a request body from the shell's messages JSON: an
/// array of `{"role": ..., "content": ...}` objects.
///
/// Returns `None` when the JSON does not parse into that
/// shape, so the caller can refuse in plain words instead of
/// sending a broken request.
pub fn build_body_from_json(messages_json: &str, model: &str, max_tokens: u32) -> Option<String> {
    let messages: Vec<ChatMessage> = serde_json::from_str(messages_json).ok()?;
    Some(build_body(&messages, model, max_tokens))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<ChatMessage> {
        vec![
            ChatMessage {
                role: "system".to_owned(),
                content: "Be brief.".to_owned(),
            },
            ChatMessage {
                role: "user".to_owned(),
                content: "Say hello.".to_owned(),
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
    fn zero_max_tokens_is_left_out() {
        let body = build_body(&sample(), "m", 0);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert!(v.get("max_tokens").is_none());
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
    fn from_json_rejects_bad_shapes() {
        assert!(build_body_from_json("not json", "m", 8).is_none());
        assert!(build_body_from_json(r#"{"role":"user"}"#, "m", 8).is_none());
        assert!(build_body_from_json(r#"[{"role":"user"}]"#, "m", 8).is_none());
    }
}

//! The Gemini wire's request body builder (NG10 R3).
//!
//! A port of the original's `llm/GeminiProvider.kt` request
//! half, at the level our message shape carries: our
//! [`ChatMessage`] rows hold text and tool calls (no image
//! parts; the photo road is the on-device omni model's, not
//! this wire's), so the builder emits text and function
//! parts only.
//!
//! The wire's shape rules, from the original:
//!
//! - The model rides in the URL
//!   (`/models/{model}:streamGenerateContent?alt=sse`),
//!   never in the body, and there is no stream flag: the
//!   endpoint name is the streaming switch.
//! - System text lifts out of the message list into
//!   `systemInstruction`; our shell carries system rows in
//!   the list (the Anthropic builder joins them the same
//!   way), so system rows are collected here, joined with
//!   newlines, and never appear in `contents`.
//! - Assistant rows speak as role "model"; their tool
//!   calls become `functionCall` parts whose `args` is the
//!   parsed arguments OBJECT (an unparseable or non-object
//!   arguments string degrades to an empty object, the
//!   original's own fallback).
//! - Consecutive tool rows group into ONE user content of
//!   `functionResponse` parts. A tool row carries only its
//!   call id in our shape, so the function name is resolved
//!   by looking back at the assistant rows that issued the
//!   calls; an unmatched id falls back to "unknown", the
//!   original's fallback word.
//! - Tools ride as `functionDeclarations` with
//!   `parametersJsonSchema`, not `parameters`: Gemini's
//!   typed parameters dialect rejects fields like
//!   `additionalProperties` that our tool schemas carry
//!   (the original's comment says exactly this).
//! - `generationConfig.maxOutputTokens` is the resolved
//!   output cap the caller computed (thinking included);
//!   the thinking configuration itself arrives through the
//!   reasoning patch, merged into this same
//!   `generationConfig` object by `merge_patch`.

use serde_json::{json, Value};

use crate::request::{tool_function_parts, ChatMessage};

/// Build one Gemini request body from chat messages.
///
/// `max_tokens` is the caller's resolved output cap. The
/// thinking patch is NOT applied here: the caller merges
/// it through `merge_patch`, which folds the patch's
/// `generationConfig.thinkingConfig` into the object this
/// builder opens, so the wire carries one
/// `generationConfig`, the way the original builds it.
pub fn build_gemini_body(
    messages: &[ChatMessage],
    max_tokens: u64,
    tools_json: Option<&str>,
) -> Value {
    let mut body = serde_json::Map::new();

    let system_texts: Vec<&str> = messages
        .iter()
        .filter(|m| m.role == "system")
        .map(|m| m.content.as_str())
        .collect();
    if !system_texts.is_empty() {
        body.insert(
            "systemInstruction".to_string(),
            json!({ "parts": [{ "text": system_texts.join("\n") }] }),
        );
    }

    let mut contents: Vec<Value> = Vec::new();
    let mut index = 0;
    while index < messages.len() {
        let message = &messages[index];
        match message.role.as_str() {
            "system" => {
                index += 1;
            }
            "assistant" => {
                contents.push(model_content(message));
                index += 1;
            }
            "tool" => {
                // Consecutive tool rows group into one user
                // content, one functionResponse part each.
                let mut parts: Vec<Value> = Vec::new();
                while index < messages.len() && messages[index].role == "tool" {
                    let row = &messages[index];
                    parts.push(json!({
                        "functionResponse": {
                            "name": tool_name_for(messages, row),
                            "response": { "output": row.content },
                        }
                    }));
                    index += 1;
                }
                contents.push(json!({ "role": "user", "parts": parts }));
            }
            _ => {
                // User rows, and any role this port does not
                // special-case, speak as user contents with
                // at least one text part, the original's
                // empty-parts guard.
                let mut parts: Vec<Value> = Vec::new();
                if !message.content.is_empty() {
                    parts.push(json!({ "text": message.content }));
                }
                if parts.is_empty() {
                    parts.push(json!({ "text": "" }));
                }
                contents.push(json!({ "role": "user", "parts": parts }));
                index += 1;
            }
        }
    }
    body.insert("contents".to_string(), Value::Array(contents));

    if let Some(tools) = parse_tools(tools_json) {
        body.insert("tools".to_string(), tools);
    }

    body.insert(
        "generationConfig".to_string(),
        json!({ "maxOutputTokens": max_tokens }),
    );
    Value::Object(body)
}

/// One assistant row as a Gemini "model" content: the text
/// part when the text is non-blank, then one functionCall
/// part per recorded tool call.
fn model_content(message: &ChatMessage) -> Value {
    let mut parts: Vec<Value> = Vec::new();
    if !message.content.is_empty() {
        parts.push(json!({ "text": message.content }));
    }
    if let Some(calls) = &message.tool_calls {
        for call in calls {
            let args = serde_json::from_str::<Value>(&call.arguments)
                .ok()
                .filter(|v| v.is_object())
                .unwrap_or_else(|| json!({}));
            parts.push(json!({
                "functionCall": { "name": call.name, "args": args }
            }));
        }
    }
    json!({ "role": "model", "parts": parts })
}

/// The function name a tool row answers: the name on the
/// assistant tool call whose id the row carries, looked up
/// across every earlier assistant row. "unknown" when no
/// recorded call carries the id (or the row carries none),
/// the original's fallback word.
fn tool_name_for(messages: &[ChatMessage], row: &ChatMessage) -> String {
    if let Some(id) = &row.tool_call_id {
        for message in messages {
            if let Some(calls) = &message.tool_calls {
                for call in calls {
                    if &call.id == id {
                        return call.name.clone();
                    }
                }
            }
        }
    }
    "unknown".to_string()
}

/// The tools array in Gemini shape, or `None` when the
/// caller offered no usable tools: one object holding the
/// `functionDeclarations` array, each declaration carrying
/// its schema under `parametersJsonSchema`.
fn parse_tools(tools_json: Option<&str>) -> Option<Value> {
    let raw = tools_json?;
    let parsed: Value = serde_json::from_str(raw).ok()?;
    let list = parsed.as_array()?;
    if list.is_empty() {
        return None;
    }
    let mut declarations: Vec<Value> = Vec::new();
    for tool in list {
        let (name, description, parameters) = tool_function_parts(tool);
        let mut declaration = serde_json::Map::new();
        declaration.insert("name".to_string(), Value::String(name));
        if let Some(description) = description {
            if !description.is_empty() {
                declaration.insert("description".to_string(), Value::String(description));
            }
        }
        declaration.insert("parametersJsonSchema".to_string(), parameters);
        declarations.push(Value::Object(declaration));
    }
    Some(json!([{ "functionDeclarations": declarations }]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::ToolCallOut;

    fn msg(role: &str, content: &str) -> ChatMessage {
        ChatMessage {
            role: role.to_string(),
            content: content.to_string(),
            tool_calls: None,
            tool_call_id: None,
        }
    }

    #[test]
    fn system_rows_lift_into_the_system_instruction() {
        let body = build_gemini_body(
            &[
                msg("system", "Be brief."),
                msg("system", "Be kind."),
                msg("user", "Hi"),
                msg("assistant", "Hello."),
            ],
            1024,
            None,
        );
        assert_eq!(
            body["systemInstruction"],
            json!({ "parts": [{ "text": "Be brief.\nBe kind." }] })
        );
        let contents = body["contents"].as_array().expect("contents");
        assert_eq!(contents.len(), 2);
        assert_eq!(
            contents[0],
            json!({"role": "user", "parts": [{"text": "Hi"}]})
        );
        assert_eq!(
            contents[1],
            json!({"role": "model", "parts": [{"text": "Hello."}]})
        );
        // The model rides in the URL on this wire, and
        // there is no stream flag: neither key exists.
        assert!(body.get("model").is_none());
        assert!(body.get("stream").is_none());
    }

    #[test]
    fn the_output_cap_lands_in_generation_config() {
        let body = build_gemini_body(&[msg("user", "Hi")], 36_864, None);
        assert_eq!(
            body["generationConfig"],
            json!({ "maxOutputTokens": 36864 })
        );
    }

    #[test]
    fn tools_ride_as_function_declarations_with_json_schema() {
        let tools = r#"[{"type":"function","function":{"name":"lookup",
            "description":"Look up a word",
            "parameters":{"type":"object","additionalProperties":false,
            "properties":{"word":{"type":"string"}}}}}]"#;
        let body = build_gemini_body(&[msg("user", "Hi")], 100, Some(tools));
        let declarations = body["tools"][0]["functionDeclarations"]
            .as_array()
            .expect("declarations");
        assert_eq!(declarations.len(), 1);
        assert_eq!(declarations[0]["name"], "lookup");
        assert_eq!(declarations[0]["description"], "Look up a word");
        // The schema rides under parametersJsonSchema
        // verbatim, additionalProperties and all; the
        // typed `parameters` key must not appear.
        assert_eq!(
            declarations[0]["parametersJsonSchema"]["additionalProperties"],
            false
        );
        assert!(declarations[0].get("parameters").is_none());
    }

    #[test]
    fn tool_calls_and_grouped_tool_rows_round_trip() {
        let mut assistant = msg("assistant", "");
        assistant.tool_calls = Some(vec![
            ToolCallOut {
                id: "c1".to_string(),
                name: "lookup".to_string(),
                arguments: "{\"word\":\"ember\"}".to_string(),
            },
            ToolCallOut {
                id: "c2".to_string(),
                name: "count".to_string(),
                arguments: "not json".to_string(),
            },
        ]);
        let mut first = msg("tool", "a glowing coal");
        first.tool_call_id = Some("c1".to_string());
        let mut second = msg("tool", "7");
        second.tool_call_id = Some("c2".to_string());
        let body = build_gemini_body(&[msg("user", "Go"), assistant, first, second], 100, None);
        let contents = body["contents"].as_array().expect("contents");
        assert_eq!(contents.len(), 3);
        let model_parts = contents[1]["parts"].as_array().expect("model parts");
        assert_eq!(model_parts.len(), 2);
        assert_eq!(
            model_parts[0],
            json!({"functionCall": {"name": "lookup", "args": {"word": "ember"}}})
        );
        // Unparseable arguments degrade to an empty object.
        assert_eq!(
            model_parts[1],
            json!({"functionCall": {"name": "count", "args": {}}})
        );
        // Both tool rows group into ONE user content, and
        // each response names the function its id issued.
        let responses = contents[2]["parts"].as_array().expect("response parts");
        assert_eq!(contents[2]["role"], "user");
        assert_eq!(responses.len(), 2);
        assert_eq!(
            responses[0],
            json!({"functionResponse": {"name": "lookup",
                "response": {"output": "a glowing coal"}}})
        );
        assert_eq!(
            responses[1],
            json!({"functionResponse": {"name": "count",
                "response": {"output": "7"}}})
        );
    }

    #[test]
    fn an_unmatched_tool_row_falls_back_to_unknown() {
        let mut orphan = msg("tool", "result");
        orphan.tool_call_id = Some("nope".to_string());
        let body = build_gemini_body(&[orphan], 100, None);
        assert_eq!(
            body["contents"][0]["parts"][0]["functionResponse"]["name"],
            "unknown"
        );
    }

    #[test]
    fn an_empty_user_row_still_carries_a_text_part() {
        let body = build_gemini_body(&[msg("user", "")], 100, None);
        assert_eq!(
            body["contents"][0],
            json!({"role": "user", "parts": [{"text": ""}]})
        );
    }
}

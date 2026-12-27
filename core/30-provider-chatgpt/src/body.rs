//! The Responses request body shaping for a plan
//! account, copied from the original's ChatGptProvider
//! body rule. The caller first builds the plain
//! Responses body with the core's existing builder
//! (core/16-cloud-brain request_responses) and hands it
//! here; this module applies the plan differences:
//!
//! - max_output_tokens, user, and reasoning are
//!   removed, then reasoning is re-added as the
//!   resolved effort with summary "auto" (unless the
//!   effort is "none").
//! - include always carries reasoning.encrypted_content.
//! - Stored response reasoning is replayed onto
//!   matching function_call input items when the
//!   messages carry no native state, and every replayed
//!   function call gains the tool namespace.
//! - The tools list is wrapped in one namespace item.

use crate::protocol::Config;

/// The inputs the shaping needs that are not the body.
pub struct BodyInputs {
    /// The resolved reasoning effort word, when the
    /// model reasons (from thinking::effort_for).
    pub effort: Option<String>,
    /// Stored reasoning items to replay, as
    /// (call_id, reasoning items) pairs read from the
    /// conversation's tool calls for this provider.
    pub replay_reasoning: Vec<(String, Vec<serde_json::Value>)>,
    /// Whether the conversation carries native state
    /// (when true, no replay happens, as the original).
    pub has_native_state: bool,
}

/// Shape one built Responses body for a ChatGPT plan
/// account. Pure: the same inputs give the same body.
pub fn shape_body(
    config: &Config,
    body: serde_json::Value,
    inputs: &BodyInputs,
) -> serde_json::Value {
    let mut obj = match body {
        serde_json::Value::Object(map) => map,
        other => return other,
    };
    obj.remove("max_output_tokens");
    obj.remove("user");
    obj.remove("reasoning");
    if let Some(effort) = &inputs.effort {
        let mut reasoning = serde_json::Map::new();
        reasoning.insert(
            "effort".to_owned(),
            serde_json::Value::String(effort.clone()),
        );
        if effort != "none" {
            reasoning.insert(
                "summary".to_owned(),
                serde_json::Value::String("auto".to_owned()),
            );
        }
        obj.insert("reasoning".to_owned(), serde_json::Value::Object(reasoning));
    }
    obj.insert(
        "include".to_owned(),
        serde_json::json!(["reasoning.encrypted_content"]),
    );
    let namespace = config.namespace().to_owned();
    if let Some(input) = obj.get_mut("input").and_then(|v| v.as_array_mut()) {
        let mut shaped: Vec<serde_json::Value> = Vec::new();
        for item in input.drain(..) {
            let is_call = item.get("type").and_then(|v| v.as_str()) == Some("function_call");
            if !is_call {
                shaped.push(item);
                continue;
            }
            if !inputs.has_native_state {
                if let Some(call_id) = item.get("call_id").and_then(|v| v.as_str()) {
                    if let Some((_, reasoning)) =
                        inputs.replay_reasoning.iter().find(|(id, _)| id == call_id)
                    {
                        shaped.extend(reasoning.iter().cloned());
                    }
                }
            }
            let mut call = item;
            if let Some(map) = call.as_object_mut() {
                map.insert(
                    "namespace".to_owned(),
                    serde_json::Value::String(namespace.clone()),
                );
            }
            shaped.push(call);
        }
        obj.insert("input".to_owned(), serde_json::Value::Array(shaped));
    }
    if let Some(tools) = obj.get("tools").and_then(|v| v.as_array()) {
        if !tools.is_empty() {
            let wrapped = serde_json::json!({
                "type": "namespace",
                "name": namespace,
                "description": config.tool_namespace_description,
                "tools": tools,
            });
            obj.insert("tools".to_owned(), serde_json::json!([wrapped]));
        }
    }
    serde_json::Value::Object(obj)
}

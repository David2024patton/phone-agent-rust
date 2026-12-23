//! The native request fields one thinking resolution
//! puts on a request (NG10): the port of the native half
//! of the original's OpenAiCompatProvider body build.
//!
//! R1 covers the chat road and the router hosts. On a
//! router host the whole control is the structured
//! `reasoning` object from `router_reasoning`. On the
//! plain chat road it is the documented toggle field
//! object when the spec carries one (with the zhipuai /
//! zai and moonshot extras the original adds), plus the
//! top-level `reasoning_effort` for effort and adaptive
//! specs, withheld when the level is OFF spelled "none"
//! and a toggle field already carries the off state.
//!
//! The Anthropic and Responses wire fields land in R2;
//! on those kinds this returns an empty patch in R1, as
//! those bodies carry no thinking fields today. The
//! custom-mapping application (the original's
//! applyReasoningMapping) is R5 and is not here.

use crate::thinking::ThinkingLevel;
use crate::thinking_spec_table as table;
use crate::thinking_specs::{
    router_reasoning, uses_router_reasoning, ProviderKind, ResolvedThinking, ThinkingQuery,
};

/// The top-level fields to merge into a chat-wire request
/// body for one resolution, as a JSON object (empty when
/// the resolution puts nothing on the wire).
pub fn native_patch(query: &ThinkingQuery, resolved: &ResolvedThinking) -> serde_json::Value {
    let mut patch = serde_json::Map::new();
    if query.kind != ProviderKind::Compat {
        return serde_json::Value::Object(patch);
    }
    if uses_router_reasoning(&query.base_url) {
        if let Some(reasoning) = router_reasoning(resolved) {
            let mut object = serde_json::Map::new();
            if let Some(effort) = reasoning.effort {
                object.insert("effort".to_owned(), serde_json::json!(effort));
            }
            if let Some(enabled) = reasoning.enabled {
                object.insert("enabled".to_owned(), serde_json::json!(enabled));
            }
            if let Some(max_tokens) = reasoning.max_tokens {
                object.insert("max_tokens".to_owned(), serde_json::json!(max_tokens));
            }
            patch.insert("reasoning".to_owned(), serde_json::Value::Object(object));
        }
        return serde_json::Value::Object(patch);
    }
    if let Some(field) = &resolved.spec.toggle_field {
        let mut object = serde_json::Map::new();
        object.insert(
            "type".to_owned(),
            serde_json::json!(if resolved.level == ThinkingLevel::Off {
                "disabled"
            } else {
                "enabled"
            }),
        );
        if resolved.level != ThinkingLevel::Off {
            let key = table::provider_key_for_url(&query.base_url);
            let family = key
                .as_deref()
                .map(|k| k.split("-coding-plan").next().unwrap_or(""));
            if matches!(family, Some("zhipuai") | Some("zai")) {
                object.insert("clear_thinking".to_owned(), serde_json::json!(false));
            }
            if matches!(key.as_deref(), Some("moonshotai") | Some("moonshotai-cn"))
                && query.model_id.starts_with("kimi-k2.6")
            {
                object.insert("keep".to_owned(), serde_json::json!("all"));
            }
        }
        patch.insert(field.clone(), serde_json::Value::Object(object));
    }
    if let Some(effort) = &resolved.effort {
        if !(effort == "none" && resolved.spec.toggle_field.is_some()) {
            patch.insert("reasoning_effort".to_owned(), serde_json::json!(effort));
        }
    }
    serde_json::Value::Object(patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thinking_specs::{resolve, ThinkingSettings};

    fn settings() -> ThinkingSettings {
        ThinkingSettings {
            answer_reserve_tokens: 4_096,
            default_output_tokens: 32_768,
            budget_min_default: 1_024,
            budget_max_default: 32_768,
        }
    }

    fn query(base_url: &str, model_id: &str) -> ThinkingQuery {
        ThinkingQuery {
            base_url: base_url.to_owned(),
            model_id: model_id.to_owned(),
            kind: ProviderKind::Compat,
            local: false,
            dev_entry: None,
            live_entry: None,
            max_output_tokens: 0,
        }
    }

    #[test]
    fn router_host_carries_the_structured_object() {
        let q = query("https://openrouter.ai/api/v1", "acme/chatty");
        let resolved = resolve(&q, ThinkingLevel::Medium, &settings());
        // No catalog facts: AUTOMATIC, the router object stays absent.
        assert_eq!(native_patch(&q, &resolved), serde_json::json!({}));
    }

    #[test]
    fn chat_road_effort_is_top_level() {
        let mut q = query("https://api.openai.com/v1", "gpt-5.1");
        q.dev_entry = None;
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch["reasoning_effort"], serde_json::json!("high"));
    }

    #[test]
    fn deepseek_toggle_field_object() {
        let q = query("https://api.deepseek.com/v1", "deepseek-v4-pro");
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch["thinking"], serde_json::json!({"type": "disabled"}));
        // OFF with a toggle field: no reasoning_effort rides along.
        assert!(patch.get("reasoning_effort").is_none());
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch["thinking"], serde_json::json!({"type": "enabled"}));
        assert_eq!(patch["reasoning_effort"], serde_json::json!("high"));
    }
}

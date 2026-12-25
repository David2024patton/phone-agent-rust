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
//! R2 adds the Anthropic and Responses wire fields,
//! built the way the original's native providers build
//! them (AnthropicProvider, OpenAiResponsesProvider):
//! on the Anthropic wire an ADAPTIVE spec sends the
//! adaptive (or deepseek-key "enabled") thinking object
//! with the summarized display for Claude models plus
//! the output_config effort, and a BUDGET spec sends
//! the enabled thinking object with its budget in
//! tokens; on the Responses wire the resolved effort
//! rides in the reasoning object, with the summary and
//! the encrypted-content include whenever the effort is
//! not "none". The custom-mapping application (the
//! original's applyReasoningMapping) is R5 and is not
//! here.
//!
//! R3 adds the Gemini wire fields, built the way the
//! original's GeminiProvider builds them: the thinking
//! configuration rides inside `generationConfig` as
//! `thinkingConfig` (the request builder opens that
//! object with the output cap, and `merge_patch` folds
//! the two together), a BUDGET spec sending
//! `thinkingBudget` and an EFFORT spec sending
//! `thinkingLevel`, with `includeThoughts` true unless
//! the level is OFF.

use crate::thinking::ThinkingLevel;
use crate::thinking_spec_table as table;
use crate::thinking_specs::{
    router_reasoning, uses_router_reasoning, ProviderKind, ResolvedThinking, Style, ThinkingQuery,
};

/// The top-level fields to merge into a request body
/// for one resolution, as a JSON object (empty when the
/// resolution puts nothing on the wire).
pub fn native_patch(query: &ThinkingQuery, resolved: &ResolvedThinking) -> serde_json::Value {
    let mut patch = serde_json::Map::new();
    match query.kind {
        ProviderKind::Anthropic => return anthropic_patch(query, resolved),
        ProviderKind::Responses => return responses_patch(resolved),
        ProviderKind::Gemini => return gemini_patch(resolved),
        ProviderKind::Compat => {}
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

/// The Anthropic-wire fields for one resolution, exactly
/// as the original's AnthropicProvider builds them: an
/// ADAPTIVE spec sends the thinking object (type
/// "disabled" at OFF; "enabled" when the serving key is
/// deepseek, else "adaptive"; the summarized display
/// rides only for Claude models and only when thinking
/// is on) plus the output_config effort when a level is
/// in force; a BUDGET spec sends the thinking object
/// enabled with its budget in tokens, or disabled when
/// the budget is 0. Every other style sends nothing on
/// this wire, as the provider's own dispatch does.
fn anthropic_patch(query: &ThinkingQuery, resolved: &ResolvedThinking) -> serde_json::Value {
    let mut patch = serde_json::Map::new();
    match resolved.spec.style {
        Style::Adaptive => {
            let mut thinking = serde_json::Map::new();
            if resolved.level == ThinkingLevel::Off {
                thinking.insert("type".to_owned(), serde_json::json!("disabled"));
            } else {
                let deepseek =
                    table::provider_key_for_url(&query.base_url).as_deref() == Some("deepseek");
                thinking.insert(
                    "type".to_owned(),
                    serde_json::json!(if deepseek { "enabled" } else { "adaptive" }),
                );
                // The original tests the configured model
                // id; ours tests the same stripped,
                // lowercased id the family rules read.
                let model = query
                    .model_id
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                if model.starts_with("claude-") {
                    thinking.insert("display".to_owned(), serde_json::json!("summarized"));
                }
            }
            patch.insert("thinking".to_owned(), serde_json::Value::Object(thinking));
            if resolved.level != ThinkingLevel::Off {
                if let Some(effort) = &resolved.effort {
                    let mut output_config = serde_json::Map::new();
                    output_config.insert("effort".to_owned(), serde_json::json!(effort));
                    patch.insert(
                        "output_config".to_owned(),
                        serde_json::Value::Object(output_config),
                    );
                }
            }
        }
        Style::Budget => {
            let budget = resolved.budget.unwrap_or(0);
            let mut thinking = serde_json::Map::new();
            if budget == 0 {
                thinking.insert("type".to_owned(), serde_json::json!("disabled"));
            } else {
                thinking.insert("type".to_owned(), serde_json::json!("enabled"));
                thinking.insert("budget_tokens".to_owned(), serde_json::json!(budget));
            }
            patch.insert("thinking".to_owned(), serde_json::Value::Object(thinking));
        }
        _ => {}
    }
    serde_json::Value::Object(patch)
}

/// The Gemini-wire fields for one resolution, exactly
/// as the original's GeminiProvider builds them: a
/// `thinkingConfig` inside `generationConfig`, present
/// only for the two styles the wire expresses. A BUDGET
/// spec sends `thinkingBudget` (0 at OFF, where the
/// level the budget map resolves) and an EFFORT spec
/// sends `thinkingLevel`; `includeThoughts` is true
/// unless the level is OFF. Every other style sends
/// nothing: AUTOMATIC and NONE leave the model's own
/// default in force, which is what an absent
/// thinkingConfig means on this wire.
fn gemini_patch(resolved: &ResolvedThinking) -> serde_json::Value {
    let mut patch = serde_json::Map::new();
    let mut config = serde_json::Map::new();
    match resolved.spec.style {
        Style::Budget => {
            config.insert(
                "thinkingBudget".to_owned(),
                serde_json::json!(resolved.budget.unwrap_or(0)),
            );
        }
        Style::Effort => {
            let Some(effort) = &resolved.effort else {
                return serde_json::Value::Object(patch);
            };
            config.insert("thinkingLevel".to_owned(), serde_json::json!(effort));
        }
        _ => return serde_json::Value::Object(patch),
    }
    config.insert(
        "includeThoughts".to_owned(),
        serde_json::json!(resolved.level != ThinkingLevel::Off),
    );
    let mut generation = serde_json::Map::new();
    generation.insert(
        "thinkingConfig".to_owned(),
        serde_json::Value::Object(config),
    );
    patch.insert(
        "generationConfig".to_owned(),
        serde_json::Value::Object(generation),
    );
    serde_json::Value::Object(patch)
}

/// The Responses-wire fields for one resolution, exactly
/// as the original's OpenAiResponsesProvider builds
/// them: the resolved effort word in the reasoning
/// object, and when the effort is not "none", the auto
/// summary inside it and the encrypted-content include
/// beside it. A resolution with no effort word (NONE,
/// AUTOMATIC, and the styles the Responses wire
/// degrades to AUTOMATIC) sends nothing.
fn responses_patch(resolved: &ResolvedThinking) -> serde_json::Value {
    let mut patch = serde_json::Map::new();
    if let Some(effort) = &resolved.effort {
        let mut reasoning = serde_json::Map::new();
        reasoning.insert("effort".to_owned(), serde_json::json!(effort));
        if effort != "none" {
            reasoning.insert("summary".to_owned(), serde_json::json!("auto"));
            patch.insert(
                "include".to_owned(),
                serde_json::json!(["reasoning.encrypted_content"]),
            );
        }
        patch.insert("reasoning".to_owned(), serde_json::Value::Object(reasoning));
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

    fn kind_query(base_url: &str, model_id: &str, kind: ProviderKind) -> ThinkingQuery {
        ThinkingQuery {
            base_url: base_url.to_owned(),
            model_id: model_id.to_owned(),
            kind,
            local: false,
            dev_entry: None,
            live_entry: None,
            max_output_tokens: 0,
        }
    }

    #[test]
    fn anthropic_adaptive_sends_type_display_and_effort() {
        let q = kind_query(
            "https://api.anthropic.com/v1",
            "claude-opus-4-6",
            ProviderKind::Anthropic,
        );
        let resolved = resolve(&q, ThinkingLevel::Low, &settings());
        assert_eq!(resolved.spec.style, Style::Adaptive);
        let patch = native_patch(&q, &resolved);
        assert_eq!(
            patch,
            serde_json::json!({
                "thinking": {"type": "adaptive", "display": "summarized"},
                "output_config": {"effort": "low"},
            })
        );
    }

    #[test]
    fn anthropic_adaptive_off_is_disabled_only() {
        let q = kind_query(
            "https://api.anthropic.com/v1",
            "claude-opus-4-6",
            ProviderKind::Anthropic,
        );
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert_eq!(resolved.level, ThinkingLevel::Off);
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch, serde_json::json!({"thinking": {"type": "disabled"}}));
    }

    #[test]
    fn anthropic_adaptive_on_the_deepseek_key_sends_enabled() {
        // Claude models on the Anthropic wire shape served
        // by the deepseek key borrow the deepseek capability
        // shape; the thinking type is "enabled", not
        // "adaptive", and the display still rides because
        // the model is a Claude.
        let q = kind_query(
            "https://api.deepseek.com/v1",
            "claude-opus-4-6",
            ProviderKind::Anthropic,
        );
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Adaptive);
        let patch = native_patch(&q, &resolved);
        assert_eq!(
            patch,
            serde_json::json!({
                "thinking": {"type": "enabled", "display": "summarized"},
                "output_config": {"effort": "high"},
            })
        );
    }

    #[test]
    fn anthropic_manual_budget_sends_budget_tokens() {
        let q = kind_query(
            "https://api.anthropic.com/v1",
            "claude-3-7-sonnet",
            ProviderKind::Anthropic,
        );
        let resolved = resolve(&q, ThinkingLevel::Medium, &settings());
        assert_eq!(resolved.spec.style, Style::Budget);
        let patch = native_patch(&q, &resolved);
        assert_eq!(
            patch,
            serde_json::json!({"thinking": {"type": "enabled", "budget_tokens": 4096}})
        );
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch, serde_json::json!({"thinking": {"type": "disabled"}}));
    }

    #[test]
    fn anthropic_none_family_sends_nothing() {
        let q = kind_query(
            "https://api.anthropic.com/v1",
            "claude-2.1",
            ProviderKind::Anthropic,
        );
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(native_patch(&q, &resolved), serde_json::json!({}));
    }

    #[test]
    fn anthropic_reported_vocabulary_forces_adaptive() {
        // Drive C at unit level: a door-reported vocabulary
        // on the Anthropic wire forces the ADAPTIVE reported
        // spec, and the patch follows it.
        let mut q = kind_query(
            "https://api.anthropic.com/v1",
            "claude-opus-4-6",
            ProviderKind::Anthropic,
        );
        q.live_entry = Some(crate::thinking_specs::LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec!["low".to_owned(), "high".to_owned()]),
            default_reasoning_effort: None,
        });
        let resolved = resolve(&q, ThinkingLevel::Medium, &settings());
        assert_eq!(resolved.spec.style, Style::Adaptive);
        assert_eq!(resolved.level, ThinkingLevel::Low);
        let patch = native_patch(&q, &resolved);
        assert_eq!(
            patch,
            serde_json::json!({
                "thinking": {"type": "adaptive", "display": "summarized"},
                "output_config": {"effort": "low"},
            })
        );
    }

    #[test]
    fn anthropic_reported_off_readds_only_under_the_rule() {
        // The native spec here is BUDGET with no toggle
        // field, so OFF is not re-added to the reported
        // vocabulary (section 1.3's rule), and an OFF pick
        // resolves to the first offered level instead.
        let mut q = kind_query(
            "https://api.anthropic.com/v1",
            "claude-3-7-sonnet",
            ProviderKind::Anthropic,
        );
        q.live_entry = Some(crate::thinking_specs::LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec!["low".to_owned(), "high".to_owned()]),
            default_reasoning_effort: None,
        });
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert!(!resolved.spec.levels.contains(&ThinkingLevel::Off));
        assert_eq!(resolved.level, ThinkingLevel::Low);
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch["output_config"], serde_json::json!({"effort": "low"}));
    }

    #[test]
    fn responses_effort_sends_summary_and_include() {
        let q = kind_query("https://api.openai.com/v1", "o3", ProviderKind::Responses);
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Effort);
        let patch = native_patch(&q, &resolved);
        assert_eq!(
            patch,
            serde_json::json!({
                "reasoning": {"effort": "high", "summary": "auto"},
                "include": ["reasoning.encrypted_content"],
            })
        );
    }

    #[test]
    fn responses_disabled_sends_effort_none_only() {
        let q = kind_query(
            "https://api.openai.com/v1",
            "deepseek-v4-pro",
            ProviderKind::Responses,
        );
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert_eq!(resolved.effort.as_deref(), Some("none"));
        let patch = native_patch(&q, &resolved);
        assert_eq!(patch, serde_json::json!({"reasoning": {"effort": "none"}}));
    }

    #[test]
    fn responses_budget_spec_degrades_and_sends_nothing() {
        // Drive B's degradation at unit level: a BUDGET
        // family on the Responses wire resolves AUTOMATIC,
        // whose patch is empty.
        let q = kind_query(
            "https://api.openai.com/v1",
            "gemini-2.5-pro",
            ProviderKind::Responses,
        );
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Automatic);
        assert_eq!(native_patch(&q, &resolved), serde_json::json!({}));
    }

    #[test]
    fn gemini_pro_budget_shapes_at_the_plan_numbers() {
        // Drive A at unit level: gemini-2.5-pro on the
        // Gemini wire is a BUDGET spec with the family's
        // own numbers, and OFF is not among its levels.
        let q = kind_query(
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-2.5-pro",
            ProviderKind::Gemini,
        );
        let resolved = resolve(&q, ThinkingLevel::Minimal, &settings());
        assert_eq!(resolved.spec.style, Style::Budget);
        assert!(!resolved.spec.levels.contains(&ThinkingLevel::Off));
        assert_eq!(
            native_patch(&q, &resolved),
            serde_json::json!({
                "generationConfig": {
                    "thinkingConfig": {
                        "thinkingBudget": 128,
                        "includeThoughts": true,
                    }
                }
            })
        );
        let resolved = resolve(&q, ThinkingLevel::Max, &settings());
        assert_eq!(
            native_patch(&q, &resolved)["generationConfig"]["thinkingConfig"],
            serde_json::json!({"thinkingBudget": 32768, "includeThoughts": true})
        );
        // The output cap covers the budget plus the
        // answer reserve: at least 32,768 + 4,096.
        assert!(resolved.max_output_tokens >= 36_864);
    }

    #[test]
    fn gemini_non_pro_off_sends_budget_zero_without_thoughts() {
        // Drive A's second half: a non-Pro 2.5 model
        // offers OFF, and OFF on this wire is a budget of
        // 0 with thoughts excluded, not an absent config.
        let q = kind_query(
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-2.5-flash",
            ProviderKind::Gemini,
        );
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert_eq!(resolved.spec.style, Style::Budget);
        assert_eq!(resolved.level, ThinkingLevel::Off);
        assert_eq!(
            native_patch(&q, &resolved),
            serde_json::json!({
                "generationConfig": {
                    "thinkingConfig": {
                        "thinkingBudget": 0,
                        "includeThoughts": false,
                    }
                }
            })
        );
    }

    #[test]
    fn gemini_three_flash_sends_the_thinking_level() {
        // Drive B at unit level: the offered set is the
        // flash vocabulary, the family default is High,
        // and Low rides as thinkingLevel with thoughts
        // included.
        let q = kind_query(
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-3-flash",
            ProviderKind::Gemini,
        );
        let resolved = resolve(&q, ThinkingLevel::Low, &settings());
        assert_eq!(resolved.spec.style, Style::Effort);
        assert_eq!(
            resolved.spec.levels,
            vec![
                ThinkingLevel::Minimal,
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High,
            ]
        );
        assert_eq!(resolved.spec.default_level, Some(ThinkingLevel::High));
        assert_eq!(
            native_patch(&q, &resolved),
            serde_json::json!({
                "generationConfig": {
                    "thinkingConfig": {
                        "thinkingLevel": "low",
                        "includeThoughts": true,
                    }
                }
            })
        );
    }

    #[test]
    fn gemini_automatic_and_none_send_no_thinking_config() {
        // A model the catalog reports as non-reasoning
        // resolves NONE on the Gemini wire too (the keyed
        // entry's own false stays authoritative), and an
        // unknown model resolves AUTOMATIC; neither puts
        // a thinkingConfig on the wire.
        let mut q = kind_query(
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-2.5-pro-preview-tts",
            ProviderKind::Gemini,
        );
        q.dev_entry = Some(crate::thinking_specs::DevEntry {
            reasoning: Some(false),
            effort_values: None,
            budget_tokens: false,
            budget_min: None,
            budget_max: None,
            toggle: false,
            output_tokens: None,
        });
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::None);
        assert_eq!(native_patch(&q, &resolved), serde_json::json!({}));
        let q = kind_query(
            "https://generativelanguage.googleapis.com/v1beta",
            "some-future-model",
            ProviderKind::Gemini,
        );
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Automatic);
        assert_eq!(native_patch(&q, &resolved), serde_json::json!({}));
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

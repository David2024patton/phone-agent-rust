//! Custom reasoning vocabularies (NG10 R5): the port of
//! the original's `agent/CustomReasoning.kt` and the
//! caller side of its `llm/ReasoningMapping.kt`.
//!
//! A custom config is a list of level names plus one
//! mapping string. It belongs to one connection and one
//! model, keyed by the SHA-256 of the routed identity
//! (provider id, provider type name, base URL with
//! trailing slashes trimmed, model id, joined with NUL
//! characters; the API key is never part of the key).
//! Configs live only in the global store
//! (`reasoning_store`); a chat's selection carries only
//! the CHOSEN custom level name per key, on the thread
//! record R1 already stored.
//!
//! Resolution mirrors the original's evaluator boundary:
//! a plain native pick never touches this module's
//! mapping path. When a config is in play (the user
//! saved one, or one is auto-synthesized from a reported
//! vocabulary holding a name with no native mapping),
//! the spec style is forced to AUTOMATIC, the native
//! fields are still built from the mapped level, and the
//! effective mapping expression (the config's own, or
//! the inherited per-family expression from
//! `reasoning_defaults`) is evaluated with the chosen
//! level and merged over the body by the caller. A
//! failing mapping fails the send with the plain error;
//! there is no silent fallback.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::reasoning_defaults::{budget_for_custom, inherited_expression};
use crate::thinking::ThinkingLevel;
use crate::thinking_specs::{
    custom_label, custom_native, custom_wire, for_provider, resolve, ResolvedThinking, Style,
    ThinkingQuery, ThinkingSettings,
};

/// One custom reasoning config: the level names, lowest
/// first, and the mapping expression (empty means the
/// inherited per-family mapping applies).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomReasoningConfig {
    /// The level names as the user wrote them (stored
    /// configs carry the normalized label forms).
    pub levels: Vec<String>,
    /// The CEL mapping expression, or "" for inherited.
    #[serde(default)]
    pub mapping: String,
}

/// The help text the editor shows for the levels list,
/// the original's exact words.
pub const LEVEL_HELP: &str = "Set the reasoning levels available in chat. Order them from lowest to highest reasoning effort. Do not configure reasoning levels the model does not support.";

/// The custom-reasoning numbers the named settings carry,
/// read once per operation: the editor caps from
/// core/01-config, and the CEL bounds the settings feed.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSettings {
    /// `thinking_custom_levels_max`.
    pub levels_max: u64,
    /// `thinking_custom_level_name_max_chars`.
    pub level_name_max_chars: u64,
    /// The evaluator bounds the `thinking_mapping_*`
    /// settings describe.
    pub mapping_bounds: pa_reasoning_cel::Bounds,
}

impl CustomSettings {
    /// Build from the loaded app settings: the mapping
    /// settings feed the matching CEL bound fields (the
    /// one expression-length setting feeds both of the
    /// original's two length checks, which share its
    /// value); the parse bounds keep the crate's named
    /// constants, as the plan's settings list carries no
    /// setting for them.
    pub fn from_settings(settings: &pa_config::Settings) -> Self {
        let bounds = pa_reasoning_cel::Bounds {
            max_expression_chars: settings.thinking_mapping_max_chars as usize,
            max_expression_utf16_units: settings.thinking_mapping_max_chars as usize,
            max_result_chars: settings.thinking_mapping_result_max_chars as usize,
            max_result_depth: settings.thinking_mapping_max_depth as usize,
            max_error_chars: settings.thinking_mapping_error_max_chars as usize,
            ..pa_reasoning_cel::Bounds::default()
        };
        CustomSettings {
            levels_max: settings.thinking_custom_levels_max,
            level_name_max_chars: settings.thinking_custom_level_name_max_chars,
            mapping_bounds: bounds,
        }
    }
}

/// The provider type name a key is built from, in the
/// original's vocabulary: ours names the wire family the
/// request rides, which is what stands in for the
/// original's provider type everywhere in NG10.
pub fn type_name(kind: crate::thinking_specs::ProviderKind) -> &'static str {
    match kind {
        crate::thinking_specs::ProviderKind::Compat => "OPENAI_COMPAT",
        crate::thinking_specs::ProviderKind::Anthropic => "ANTHROPIC",
        crate::thinking_specs::ProviderKind::Responses => "OPENAI_RESPONSES",
        crate::thinking_specs::ProviderKind::Gemini => "GEMINI",
    }
}

/// The store key for one connection and model: the
/// SHA-256 hex of the routed provider id, the provider
/// type name, the base URL with trailing slashes
/// trimmed, and the model id, joined with NUL
/// characters.
pub fn config_key(provider_id: &str, type_name: &str, base_url: &str, model_id: &str) -> String {
    let joined = [
        provider_id,
        type_name,
        base_url.trim_end_matches('/'),
        model_id,
    ]
    .join("\u{0}");
    let digest = Sha256::digest(joined.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// Validate and normalize one config, with the original's
/// exact refusal strings: at least one level, at most
/// the configured maximum, each name 1 to the configured
/// maximum characters with no ISO control characters,
/// and names unique after wire normalization. The stored
/// form carries the label form of each name and the
/// trimmed mapping.
pub fn normalized(
    config: &CustomReasoningConfig,
    settings: &CustomSettings,
) -> Result<CustomReasoningConfig, String> {
    if config.levels.is_empty() {
        return Err("Add at least one reasoning level.".to_owned());
    }
    if config.levels.len() as u64 > settings.levels_max {
        return Err(format!(
            "Use at most {} reasoning levels.",
            settings.levels_max
        ));
    }
    let name_ok = |name: &String| {
        !name.trim().is_empty()
            && name.chars().count() as u64 <= settings.level_name_max_chars
            && !name.chars().any(|c| c.is_control())
    };
    if !config.levels.iter().all(name_ok) {
        return Err(format!(
            "Each level needs a name of 1\u{2013}{} characters.",
            settings.level_name_max_chars
        ));
    }
    let levels: Vec<String> = config.levels.iter().map(|n| custom_label(n)).collect();
    let mut wires: Vec<String> = levels.iter().map(|n| custom_wire(n)).collect();
    wires.sort();
    wires.dedup();
    if wires.len() != levels.len() {
        return Err("Reasoning levels must be unique (ignoring case).".to_owned());
    }
    Ok(CustomReasoningConfig {
        levels,
        mapping: config.mapping.trim().to_owned(),
    })
}

/// The levels the editor seeds for one spec: the
/// reported vocabulary when the door reported one, else
/// the spec's native level labels (a TOGGLE spec's
/// non-OFF level shown as "On"), else ["On"].
pub fn default_levels(spec: &crate::thinking_specs::Spec) -> Vec<String> {
    if let Some(reported) = &spec.reported_levels {
        return reported.clone();
    }
    let mut out: Vec<String> = spec
        .levels
        .iter()
        .map(|level| {
            if spec.style == Style::Toggle && *level != ThinkingLevel::Off {
                "On".to_owned()
            } else {
                level.label().to_owned()
            }
        })
        .collect();
    if out.is_empty() {
        out.push("On".to_owned());
    }
    out
}

/// The effective mapping expression for one config: the
/// config's own mapping when non-blank, else the
/// inherited per-family expression for the spec.
pub fn effective_expression(
    config: &CustomReasoningConfig,
    query: &ThinkingQuery,
    spec: &crate::thinking_specs::Spec,
) -> Option<String> {
    let own = config.mapping.trim();
    if !own.is_empty() {
        return Some(own.to_owned());
    }
    inherited_expression(query, spec)
}

/// Resolve one stored pick with the custom layer: the
/// port of the original's CustomReasoning.resolve. The
/// base native resolution runs first; a config comes
/// into play only when the user saved one or the
/// reported vocabulary holds a name with no native
/// mapping. The chosen-level fallback chain is the
/// original's, in its order; the branches that consult
/// the requested level, the entry default, and the
/// ladder ends apply only to an auto-synthesized config
/// (no saved config), exactly as the original gates
/// them.
pub fn resolve_custom(
    query: &ThinkingQuery,
    requested: ThinkingLevel,
    settings: &ThinkingSettings,
    config: Option<&CustomReasoningConfig>,
    selected: Option<&str>,
) -> ResolvedThinking {
    let base = resolve(query, requested, settings);
    let effective: Option<CustomReasoningConfig> = match config {
        Some(saved) => Some(saved.clone()),
        None => base
            .spec
            .reported_levels
            .as_ref()
            .filter(|names| names.iter().any(|n| custom_native(n).is_none()))
            .map(|names| CustomReasoningConfig {
                levels: names.clone(),
                mapping: String::new(),
            }),
    };
    let Some(effective) = effective else {
        return base;
    };
    if effective.levels.is_empty() {
        return base;
    }
    let saved = config.is_some();
    let choice: &String = selected
        .and_then(|sel| {
            let wanted = custom_wire(sel);
            effective
                .levels
                .iter()
                .find(|level| custom_wire(level) == wanted)
        })
        .or_else(|| {
            if saved {
                None
            } else {
                effective
                    .levels
                    .iter()
                    .find(|level| custom_native(level) == Some(requested))
            }
        })
        .or_else(|| {
            if saved || requested != ThinkingLevel::Off {
                return None;
            }
            let entry_default = query
                .live_entry
                .as_ref()
                .and_then(|e| e.default_reasoning_effort.as_deref())?;
            let wanted = custom_wire(entry_default);
            effective
                .levels
                .iter()
                .find(|level| custom_wire(level) == wanted)
        })
        .or_else(|| {
            if saved || requested != ThinkingLevel::Off {
                None
            } else {
                effective
                    .levels
                    .iter()
                    .find(|level| custom_wire(level) != "disabled")
            }
        })
        .or_else(|| {
            if saved || !matches!(requested, ThinkingLevel::Max | ThinkingLevel::Ultra) {
                None
            } else {
                effective
                    .levels
                    .iter()
                    .rev()
                    .find(|level| custom_wire(level) != "disabled")
            }
        })
        .or_else(|| {
            effective
                .levels
                .iter()
                .find(|level| custom_native(level) == Some(base.level))
        })
        .unwrap_or_else(|| effective.levels.last().expect("levels checked non-empty"));
    let name = custom_wire(choice);
    if query.local {
        let mut out = base;
        out.level = if name == "disabled" {
            ThinkingLevel::Off
        } else {
            ThinkingLevel::High
        };
        out.custom_config = Some(effective);
        out.custom_level = Some(name);
        return out;
    }
    let expression = effective_expression(&effective, query, &base.spec);
    let budget = if effective.mapping.trim().is_empty() && base.spec.style == Style::Budget {
        budget_for_custom(&base.spec, &name)
    } else {
        None
    };
    // The output cap recomputes from the caller's cap,
    // as the original's custom path does: the base
    // resolution's own raise was computed at the
    // REQUESTED level's budget, and the custom level's
    // budget is the one that must drive the raise here.
    let entry_cap = if query.max_output_tokens == 0 {
        settings.default_output_tokens
    } else {
        query.max_output_tokens
    };
    let mut output = entry_cap.max(1);
    if let Some(cap) = base.spec.output_max {
        output = output.min(cap);
    }
    if let Some(budget) = budget {
        if budget > 0 {
            output = output.max(budget + settings.answer_reserve_tokens);
            if let Some(cap) = base.spec.output_max {
                output = output.min(cap);
            }
        }
    }
    let native = custom_native(choice);
    let mut out = base;
    out.level = native.unwrap_or(if name == "disabled" {
        ThinkingLevel::Off
    } else {
        ThinkingLevel::High
    });
    out.spec.style = Style::Automatic;
    out.effort = None;
    out.budget = None;
    out.max_output_tokens = output;
    out.custom_config = Some(effective);
    out.custom_level = Some(name);
    out.request_mapping = expression;
    out
}

/// Validate one config for saving, the port of the
/// original's ReasoningMapping.validate: normalize,
/// refuse a mapping on a local model with the original's
/// words, then evaluate the effective expression against
/// EVERY configured level. Evaluation failures surface
/// with the evaluator's "Reasoning mapping: " prefix;
/// the refusals above them are plain, as in the original.
pub fn validate_config(
    config: &CustomReasoningConfig,
    query: &ThinkingQuery,
    spec: &crate::thinking_specs::Spec,
    custom: &CustomSettings,
) -> Result<CustomReasoningConfig, String> {
    let normalized = normalized(config, custom)?;
    if query.local {
        if !normalized.mapping.trim().is_empty() {
            return Err(
                "Local models use native thinking controls; CEL request mapping is unavailable."
                    .to_owned(),
            );
        }
        return Ok(normalized);
    }
    let expression = effective_expression(&normalized, query, spec).ok_or_else(|| {
        "No inherited reasoning mapping is available for this model/provider. Add a CEL mapping."
            .to_owned()
    })?;
    let levels: Vec<&str> = normalized.levels.iter().map(|s| s.as_str()).collect();
    pa_reasoning_cel::validate_with_bounds(&expression, &levels, &custom.mapping_bounds)
        .map_err(|e| e.to_string())?;
    Ok(normalized)
}

/// The request-time mapping application, the port of the
/// original's applyReasoningMapping, split at our seam:
/// the resolve side validates the config in play against
/// the model's native spec and evaluates the effective
/// expression at the chosen level, returning the patch
/// object; the body builders then merge it over the
/// built body with the evaluator's merge. A validation
/// or evaluation failure is the send's failure, in the
/// original's words; nothing falls back silently.
pub fn mapping_patch(
    resolved: &ResolvedThinking,
    query: &ThinkingQuery,
    settings: &ThinkingSettings,
    custom: &CustomSettings,
) -> Result<Option<serde_json::Map<String, serde_json::Value>>, String> {
    let Some(config) = &resolved.custom_config else {
        return Ok(None);
    };
    if query.local {
        return Ok(None);
    }
    let native_spec = for_provider(query, settings);
    validate_config(config, query, &native_spec, custom)?;
    let expression = resolved.request_mapping.as_deref().ok_or_else(|| {
        "No inherited reasoning mapping is available. Add a CEL mapping.".to_owned()
    })?;
    let level = resolved.custom_level.as_deref().unwrap_or("");
    let patch = pa_reasoning_cel::evaluate_with_bounds(expression, level, &custom.mapping_bounds)
        .map_err(|e| e.to_string())?;
    Ok(Some(patch))
}

/// Merge a mapping patch over a built request body (a
/// JSON object string), with the evaluator's merge
/// semantics: nested objects merge, everything else
/// replaces, an explicit null deletes the field. An
/// empty patch string leaves the body untouched; a body
/// that does not parse is returned as built rather than
/// lost.
pub fn merge_mapping_patch(body: String, patch_json: &str) -> String {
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
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) else {
        return body;
    };
    let Some(object) = value.as_object() else {
        return body;
    };
    let merged = pa_reasoning_cel::merge(object, patch);
    serde_json::Value::Object(merged).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thinking_specs::{DevEntry, LiveEntry, ProviderKind};

    fn custom_settings() -> CustomSettings {
        CustomSettings::from_settings(&pa_config::Settings::default())
    }

    fn thinking_settings() -> ThinkingSettings {
        ThinkingSettings::from_settings(&pa_config::Settings::default())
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

    fn config(levels: &[&str], mapping: &str) -> CustomReasoningConfig {
        CustomReasoningConfig {
            levels: levels.iter().map(|s| s.to_string()).collect(),
            mapping: mapping.to_owned(),
        }
    }

    #[test]
    fn key_is_sha256_of_the_nul_joined_routed_identity() {
        // Independently computed: SHA-256 of
        // "prov\0OPENAI_COMPAT\0https://door.example/v1\0model-x".
        let key = config_key(
            "prov",
            "OPENAI_COMPAT",
            "https://door.example/v1/",
            "model-x",
        );
        let mut joined = String::new();
        joined.push_str("prov");
        joined.push('\u{0}');
        joined.push_str("OPENAI_COMPAT");
        joined.push('\u{0}');
        joined.push_str("https://door.example/v1");
        joined.push('\u{0}');
        joined.push_str("model-x");
        let digest = Sha256::digest(joined.as_bytes());
        let expected: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(key, expected);
        assert_eq!(key.len(), 64);
        // Trailing slashes on the base do not change the key.
        assert_eq!(
            key,
            config_key(
                "prov",
                "OPENAI_COMPAT",
                "https://door.example/v1",
                "model-x"
            )
        );
        // A different base URL is a different config.
        assert_ne!(
            key,
            config_key(
                "prov",
                "OPENAI_COMPAT",
                "https://other.example/v1",
                "model-x"
            )
        );
    }

    #[test]
    fn normalized_refusals_carry_the_originals_words() {
        let s = custom_settings();
        assert_eq!(
            normalized(&config(&[], ""), &s).unwrap_err(),
            "Add at least one reasoning level."
        );
        let many: Vec<String> = (0..17).map(|i| format!("Level {i}")).collect();
        assert_eq!(
            normalized(
                &CustomReasoningConfig {
                    levels: many,
                    mapping: String::new()
                },
                &s
            )
            .unwrap_err(),
            "Use at most 16 reasoning levels."
        );
        assert_eq!(
            normalized(&config(&["x".repeat(33).as_str()], ""), &s).unwrap_err(),
            "Each level needs a name of 1\u{2013}32 characters."
        );
        assert_eq!(
            normalized(&config(&["  "], ""), &s).unwrap_err(),
            "Each level needs a name of 1\u{2013}32 characters."
        );
        assert_eq!(
            normalized(&config(&["High", "high"], ""), &s).unwrap_err(),
            "Reasoning levels must be unique (ignoring case)."
        );
        assert_eq!(
            normalized(&config(&["X High", "xhigh"], ""), &s).unwrap_err(),
            "Reasoning levels must be unique (ignoring case)."
        );
    }

    #[test]
    fn normalized_labels_levels_and_trims_the_mapping() {
        let s = custom_settings();
        let out = normalized(
            &config(&["disabled", "x high", "deep"], "  {\"a\": 1}  "),
            &s,
        )
        .unwrap();
        assert_eq!(out.levels, vec!["Disabled", "X-High", "Deep"]);
        assert_eq!(out.mapping, "{\"a\": 1}");
    }

    #[test]
    fn default_levels_seed_from_reported_then_native_then_on() {
        let mut q = query("https://api.example.com/v1", "some-model");
        q.live_entry = Some(LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec!["low".to_owned(), "turbo".to_owned()]),
            default_reasoning_effort: None,
        });
        let spec = for_provider(&q, &thinking_settings());
        assert_eq!(
            default_levels(&spec),
            vec!["Low".to_owned(), "Turbo".to_owned()]
        );
        // An EFFORT spec seeds its own level labels.
        let q2 = query("https://api.deepseek.com/v1", "deepseek-v4-pro");
        let spec2 = for_provider(&q2, &thinking_settings());
        assert_eq!(default_levels(&spec2), vec!["Off", "Low", "High", "Max"]);
        // A TOGGLE spec seeds On for its non-OFF level.
        let q2b = query("https://api.moonshot.ai/v1", "kimi-k2.6");
        let spec2b = for_provider(&q2b, &thinking_settings());
        assert_eq!(spec2b.style, Style::Toggle);
        assert_eq!(default_levels(&spec2b), vec!["Off", "On"]);
        let q3 = query("https://api.example.com/v1", "plain-model");
        let spec3 = for_provider(&q3, &thinking_settings());
        assert_eq!(default_levels(&spec3), vec!["On"]);
    }

    #[test]
    fn saved_config_choice_wins_and_forces_automatic() {
        let q = query("https://api.example.com/v1", "some-model");
        let saved = config(&["Disabled", "Low", "High"], "");
        let resolved = resolve_custom(
            &q,
            ThinkingLevel::Medium,
            &thinking_settings(),
            Some(&saved),
            Some("high"),
        );
        assert_eq!(resolved.custom_level.as_deref(), Some("high"));
        assert_eq!(resolved.label(), "High");
        assert!(resolved.active());
        assert_eq!(resolved.spec.style, Style::Automatic);
        assert!(resolved.effort.is_none());
        // The inherited compat effort expression rides along.
        assert!(resolved.request_mapping.is_some());
        let detail = resolved.detail();
        assert!(detail.starts_with("Thinking: High\n"), "{detail}");
        assert!(
            detail.contains("Inherited model/provider mapping"),
            "{detail}"
        );
    }

    #[test]
    fn saved_config_without_a_selection_uses_the_native_match_then_last() {
        let q = query("https://api.openai.com/v1", "gpt-5.1");
        let saved = config(&["Disabled", "Low", "High"], "");
        // Saved config: the requested-level branches are
        // gated off (the original gates them on no saved
        // config), so with no selection the chain lands on
        // the native match of the base level: a High
        // request resolves natively to High, whose match
        // in the config is "high".
        let resolved = resolve_custom(
            &q,
            ThinkingLevel::High,
            &thinking_settings(),
            Some(&saved),
            None,
        );
        assert_eq!(resolved.custom_level.as_deref(), Some("high"));
        // No native match for the base level: the last
        // level wins.
        let saved2 = config(&["Low", "Medium"], "");
        let resolved2 = resolve_custom(
            &q,
            ThinkingLevel::XHigh,
            &thinking_settings(),
            Some(&saved2),
            None,
        );
        assert_eq!(resolved2.custom_level.as_deref(), Some("medium"));
    }

    #[test]
    fn auto_synthesis_only_when_a_reported_name_is_unmapped() {
        let mut q = query("https://api.example.com/v1", "some-model");
        q.live_entry = Some(LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec!["low".to_owned(), "turbo".to_owned()]),
            default_reasoning_effort: None,
        });
        let resolved = resolve_custom(&q, ThinkingLevel::Low, &thinking_settings(), None, None);
        assert!(resolved.custom_config.is_some());
        assert_eq!(resolved.custom_level.as_deref(), Some("low"));
        // All names mapped: no synthesis, plain native path.
        let mut q2 = query("https://api.example.com/v1", "some-model");
        q2.live_entry = Some(LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec!["low".to_owned(), "high".to_owned()]),
            default_reasoning_effort: None,
        });
        let resolved2 = resolve_custom(&q2, ThinkingLevel::Low, &thinking_settings(), None, None);
        assert!(resolved2.custom_config.is_none());
    }

    #[test]
    fn auto_synthesis_off_request_takes_the_entry_default() {
        let mut q = query("https://api.example.com/v1", "some-model");
        q.live_entry = Some(LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec![
                "low".to_owned(),
                "turbo".to_owned(),
                "high".to_owned(),
            ]),
            default_reasoning_effort: Some("turbo".to_owned()),
        });
        let resolved = resolve_custom(&q, ThinkingLevel::Off, &thinking_settings(), None, None);
        assert_eq!(resolved.custom_level.as_deref(), Some("turbo"));
    }

    #[test]
    fn local_custom_levels_ride_the_native_control_only() {
        let mut q = query("local://", "qwen-local");
        q.local = true;
        let saved = config(
            &["Disabled", "On"],
            "{\"reasoning_effort\": reasoningLevel}",
        );
        let resolved = resolve_custom(
            &q,
            ThinkingLevel::High,
            &thinking_settings(),
            Some(&saved),
            Some("on"),
        );
        assert_eq!(resolved.custom_level.as_deref(), Some("on"));
        assert_eq!(resolved.level, ThinkingLevel::High);
        assert!(resolved.request_mapping.is_none());
        assert!(resolved.detail().contains("Native on/off control"));
        // And saving a mapping for a local model refuses.
        let spec = for_provider(&q, &thinking_settings());
        let err = validate_config(&saved, &q, &spec, &custom_settings()).unwrap_err();
        assert_eq!(
            err,
            "Local models use native thinking controls; CEL request mapping is unavailable."
        );
    }

    #[test]
    fn validate_refuses_when_no_mapping_exists_anywhere() {
        // An Anthropic-shaped door with a NONE family
        // model: no inherited mapping, blank custom one.
        let mut q = query("https://api.anthropic.com/v1", "claude-2.1");
        q.kind = ProviderKind::Anthropic;
        let spec = for_provider(&q, &thinking_settings());
        let err =
            validate_config(&config(&["Low"], ""), &q, &spec, &custom_settings()).unwrap_err();
        assert_eq!(
            err,
            "No inherited reasoning mapping is available for this model/provider. Add a CEL mapping."
        );
    }

    #[test]
    fn validate_evaluates_every_level_and_surfaces_the_prefix() {
        let q = query("https://api.example.com/v1", "some-model");
        let spec = for_provider(&q, &thinking_settings());
        let bad = config(
            &["Low", "High"],
            "reasoningLevel == \"low\" ? {\"x\": } : {}",
        );
        let err = validate_config(&bad, &q, &spec, &custom_settings()).unwrap_err();
        assert!(err.starts_with("Reasoning mapping: "), "{err}");
    }

    #[test]
    fn mapping_patch_evaluates_and_merges_at_the_chosen_level() {
        let q = query("https://api.example.com/v1", "some-model");
        let saved = config(
            &["Disabled", "Low", "High"],
            "reasoningLevel == \"disabled\" ? {\"reasoning\": {\"exclude\": true}} : {\"reasoning_effort\": reasoningLevel}",
        );
        let resolved = resolve_custom(
            &q,
            ThinkingLevel::High,
            &thinking_settings(),
            Some(&saved),
            Some("high"),
        );
        let patch = mapping_patch(&resolved, &q, &thinking_settings(), &custom_settings())
            .unwrap()
            .expect("custom config in play");
        assert_eq!(
            serde_json::Value::Object(patch.clone()),
            serde_json::json!({"reasoning_effort": "high"})
        );
        let body = merge_mapping_patch(
            "{\"model\": \"some-model\", \"max_tokens\": 100}".to_owned(),
            &serde_json::Value::Object(patch).to_string(),
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["reasoning_effort"], serde_json::json!("high"));
        // At Disabled the mapping's exclude object lands.
        let resolved = resolve_custom(
            &q,
            ThinkingLevel::Off,
            &thinking_settings(),
            Some(&saved),
            Some("disabled"),
        );
        let patch = mapping_patch(&resolved, &q, &thinking_settings(), &custom_settings())
            .unwrap()
            .expect("custom config in play");
        assert_eq!(
            serde_json::Value::Object(patch),
            serde_json::json!({"reasoning": {"exclude": true}})
        );
    }

    #[test]
    fn mapping_patch_is_none_on_the_native_path() {
        let q = query("https://api.example.com/v1", "some-model");
        let resolved = resolve_custom(&q, ThinkingLevel::High, &thinking_settings(), None, None);
        assert!(
            mapping_patch(&resolved, &q, &thinking_settings(), &custom_settings())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn budget_config_raises_the_output_cap() {
        // A router door whose catalog entry publishes a
        // budget vocabulary: blank mapping, BUDGET spec
        // (the direct compat road degrades BUDGET to
        // AUTOMATIC by design; the router road keeps it).
        let mut q = query("https://openrouter.ai/api/v1", "acme/budget-model");
        q.dev_entry = Some(DevEntry {
            reasoning: Some(true),
            effort_values: None,
            budget_tokens: true,
            budget_min: Some(1_024),
            budget_max: Some(32_768),
            toggle: false,
            output_tokens: Some(65_536),
        });
        q.max_output_tokens = 8_192;
        let spec = for_provider(&q, &thinking_settings());
        assert_eq!(spec.style, Style::Budget);
        // The plain resolution at High raises the caller's
        // 8,192 cap to High's budget plus the answer
        // reserve: 16,384 + 4,096.
        let base = resolve(&q, ThinkingLevel::High, &thinking_settings());
        assert_eq!(base.max_output_tokens, 20_480);
        // With a custom config in play the CUSTOM level's
        // budget drives the same raise: Low's 1,024 plus
        // the reserve stays under the caller's cap, so the
        // cap stands at 8,192.
        let saved = config(&["Disabled", "Low", "High"], "");
        let resolved = resolve_custom(
            &q,
            ThinkingLevel::High,
            &thinking_settings(),
            Some(&saved),
            Some("low"),
        );
        assert_eq!(resolved.max_output_tokens, 8_192);
        let resolved_high = resolve_custom(
            &q,
            ThinkingLevel::High,
            &thinking_settings(),
            Some(&saved),
            Some("high"),
        );
        assert_eq!(resolved_high.max_output_tokens, 20_480);
    }
}

//! Parsing a models.dev feed body into catalog entries.
//!
//! The feed shape: a top-level object mapping a provider id
//! to `{id, name, models}`, where `models` maps a model id to
//! `{id, name, reasoning, tool_call, modalities, limit,
//! cost}`. Prices are USD per 1M tokens. Fields a model does
//! not publish stay unknown here: a missing limit is window
//! 0, a missing price is `None`, never an invented number.
//!
//! Sanity rule (plan Phase 1 step 5): a published window or
//! output limit above the named ceiling
//! (`catalog_window_sanity_max` in pa-config) is refused down
//! to 0 (unknown) at parse time, so a bad feed value can
//! never reach the router as a real window.

use crate::catalog::{CatalogEntry, ModelFacts, ProviderEntry, ReasoningFacts};

/// Parse one models.dev body into provider entries, sorted
/// by provider id then model id so every later read is
/// stable. `None` when the body is not a JSON object or
/// carries no models at all; never panics on junk.
pub(crate) fn parse_models_dev(body: &str, sanity_max: u64) -> Option<Vec<ProviderEntry>> {
    let root: serde_json::Value = serde_json::from_str(body).ok()?;
    let providers = root.as_object()?;
    let mut out: Vec<ProviderEntry> = Vec::new();
    for (provider_id, provider) in providers {
        let Some(models) = provider.get("models").and_then(|m| m.as_object()) else {
            continue;
        };
        let provider_name = provider
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or(provider_id)
            .to_owned();
        let mut entries: Vec<CatalogEntry> = models
            .iter()
            .map(|(model_id, model)| CatalogEntry {
                model_id: model_id.clone(),
                model_name: model
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or(model_id)
                    .to_owned(),
                facts: facts_of(model, sanity_max),
                reasoning_facts: reasoning_facts_of(model),
            })
            .collect();
        entries.sort_by(|a, b| a.model_id.cmp(&b.model_id));
        if !entries.is_empty() {
            out.push(ProviderEntry {
                provider_id: provider_id.clone(),
                provider_name,
                models: entries,
            });
        }
    }
    out.sort_by(|a, b| a.provider_id.cmp(&b.provider_id));
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// The facts of one model entry, with the sanity ceiling
/// applied to both limit fields.
fn facts_of(model: &serde_json::Value, sanity_max: u64) -> ModelFacts {
    let limit = model.get("limit");
    let cost = model.get("cost");
    ModelFacts {
        window: sane_limit(limit.and_then(|l| l.get("context")), sanity_max),
        max_output: sane_limit(limit.and_then(|l| l.get("output")), sanity_max),
        reasoning: flag(model, "reasoning"),
        tool_call: flag(model, "tool_call"),
        vision: model
            .get("modalities")
            .and_then(|m| m.get("input"))
            .and_then(|i| i.as_array())
            .is_some_and(|inputs| inputs.iter().any(|i| i.as_str() == Some("image"))),
        input_price: price(cost.and_then(|c| c.get("input"))),
        output_price: price(cost.and_then(|c| c.get("output"))),
        cache_read_price: price(cost.and_then(|c| c.get("cache_read"))),
        cache_write_price: price(cost.and_then(|c| c.get("cache_write"))),
    }
}

/// The reasoning vocabulary facts of one model entry,
/// from its `reasoning_options` array, parsed the way the
/// original's ModelsDev parser reads it: an "effort"
/// option contributes its string values, a "budget_tokens"
/// option sets the budget flag and contributes its min
/// and max, and a "toggle" option sets the toggle flag.
/// No array at all leaves every fact absent.
fn reasoning_facts_of(model: &serde_json::Value) -> ReasoningFacts {
    let mut facts = ReasoningFacts {
        reasoning: model.get("reasoning").and_then(|r| r.as_bool()),
        ..ReasoningFacts::default()
    };
    let Some(options) = model.get("reasoning_options").and_then(|o| o.as_array()) else {
        return facts;
    };
    for option in options {
        match option.get("type").and_then(|t| t.as_str()) {
            Some("effort") => {
                facts.efforts = Some(
                    option
                        .get("values")
                        .and_then(|v| v.as_array())
                        .map(|values| {
                            values
                                .iter()
                                .filter_map(|v| v.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default(),
                );
            }
            Some("budget_tokens") => {
                facts.budget_tokens = true;
                facts.budget_max = option.get("max").and_then(|v| v.as_u64());
                facts.budget_min = option.get("min").and_then(|v| v.as_u64());
            }
            Some("toggle") => {
                facts.toggle = true;
            }
            _ => {}
        }
    }
    facts
}

/// One limit field: missing or non-numeric stays 0
/// (unknown); a value above the ceiling is refused to 0.
fn sane_limit(value: Option<&serde_json::Value>, sanity_max: u64) -> u64 {
    let Some(n) = value.and_then(|v| v.as_u64()) else {
        return 0;
    };
    if n > sanity_max {
        0
    } else {
        n
    }
}

/// One boolean capability flag; absent means false.
fn flag(model: &serde_json::Value, key: &str) -> bool {
    model.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

/// One price field, USD per 1M tokens; absent stays `None`.
fn price(value: Option<&serde_json::Value>) -> Option<f64> {
    value.and_then(|v| v.as_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CEILING: u64 = 10_000_000;

    const FIXTURE: &str = r#"{
        "acme": {
            "id": "acme",
            "name": "Acme AI",
            "models": {
                "acme/big-1": {
                    "id": "acme/big-1",
                    "name": "Big One",
                    "reasoning": true,
                    "tool_call": true,
                    "modalities": {"input": ["text", "image"]},
                    "limit": {"context": 128000, "output": 8192},
                    "cost": {"input": 2.5, "output": 10}
                },
                "acme/small-1": {
                    "id": "acme/small-1",
                    "name": "Small One",
                    "modalities": {"input": ["text"]}
                }
            }
        }
    }"#;

    #[test]
    fn parses_the_hand_fixture() {
        let providers = parse_models_dev(FIXTURE, CEILING).expect("fixture parses");
        assert_eq!(providers.len(), 1);
        let acme = &providers[0];
        assert_eq!(acme.provider_id, "acme");
        assert_eq!(acme.provider_name, "Acme AI");
        assert_eq!(acme.models.len(), 2);
        // Models come out sorted by id.
        let big = &acme.models[0];
        assert_eq!(big.model_id, "acme/big-1");
        assert_eq!(big.model_name, "Big One");
        assert_eq!(big.facts.window, 128_000);
        assert_eq!(big.facts.max_output, 8192);
        assert!(big.facts.reasoning);
        assert!(big.facts.tool_call);
        assert!(big.facts.vision);
        assert_eq!(big.facts.input_price, Some(2.5));
        assert_eq!(big.facts.output_price, Some(10.0));
        // Unpublished fields stay unknown, never invented.
        let small = &acme.models[1];
        assert_eq!(small.facts.window, 0);
        assert_eq!(small.facts.max_output, 0);
        assert!(!small.facts.reasoning);
        assert!(!small.facts.tool_call);
        assert!(!small.facts.vision);
        assert_eq!(small.facts.input_price, None);
        assert_eq!(small.facts.output_price, None);
    }

    #[test]
    fn reasoning_options_parse_into_vocabulary_facts() {
        let body = r#"{
            "acme": {"models": {
                "acme/effortful": {
                    "reasoning_options": [
                        {"type": "effort", "values": ["low", "medium", "high"]}
                    ]
                },
                "acme/budgeted": {
                    "reasoning_options": [
                        {"type": "budget_tokens", "min": 1024, "max": 64000}
                    ]
                },
                "acme/toggled": {
                    "reasoning_options": [{"type": "toggle"}]
                },
                "acme/plain": {}
            }}
        }"#;
        let providers = parse_models_dev(body, CEILING).expect("body parses");
        let models = &providers[0].models;
        let find = |id: &str| models.iter().find(|m| m.model_id == id).unwrap();
        assert_eq!(
            find("acme/effortful").reasoning_facts.efforts,
            Some(vec![
                "low".to_owned(),
                "medium".to_owned(),
                "high".to_owned()
            ])
        );
        let budgeted = &find("acme/budgeted").reasoning_facts;
        assert!(budgeted.budget_tokens);
        assert_eq!(budgeted.budget_min, Some(1024));
        assert_eq!(budgeted.budget_max, Some(64_000));
        assert!(find("acme/toggled").reasoning_facts.toggle);
        // No array at all: every fact absent, nothing invented.
        assert_eq!(
            find("acme/plain").reasoning_facts,
            ReasoningFacts::default()
        );
    }

    #[test]
    fn junk_bodies_parse_to_none() {
        assert!(parse_models_dev("", CEILING).is_none());
        assert!(parse_models_dev("not json", CEILING).is_none());
        assert!(parse_models_dev("[]", CEILING).is_none());
        assert!(parse_models_dev("42", CEILING).is_none());
        assert!(parse_models_dev(r#"{"acme": {"name": "No models"}}"#, CEILING).is_none());
        assert!(parse_models_dev(r#"{"acme": {"models": {}}}"#, CEILING).is_none());
    }

    #[test]
    fn sanity_refuses_oversized_limits_to_unknown() {
        let body = r#"{
            "acme": {"models": {
                "acme/huge": {
                    "limit": {"context": 999999999, "output": 999999999}
                },
                "acme/at-ceiling": {
                    "limit": {"context": 10000000, "output": 10000000}
                }
            }}
        }"#;
        let providers = parse_models_dev(body, CEILING).expect("body parses");
        let models = &providers[0].models;
        let huge = models.iter().find(|m| m.model_id == "acme/huge").unwrap();
        assert_eq!(huge.facts.window, 0);
        assert_eq!(huge.facts.max_output, 0);
        // A value exactly at the ceiling is still believable.
        let at = models
            .iter()
            .find(|m| m.model_id == "acme/at-ceiling")
            .unwrap();
        assert_eq!(at.facts.window, CEILING);
        assert_eq!(at.facts.max_output, CEILING);
    }

    #[test]
    fn providers_and_models_come_out_sorted() {
        let body = r#"{
            "zeta": {"models": {"z/b": {}, "z/a": {}}},
            "acme": {"models": {"a/m": {}}}
        }"#;
        let providers = parse_models_dev(body, CEILING).expect("body parses");
        let ids: Vec<&str> = providers.iter().map(|p| p.provider_id.as_str()).collect();
        assert_eq!(ids, ["acme", "zeta"]);
        let zeta_models: Vec<&str> = providers[1]
            .models
            .iter()
            .map(|m| m.model_id.as_str())
            .collect();
        assert_eq!(zeta_models, ["z/a", "z/b"]);
    }
}

//! The models.dev model catalog: real context windows,
//! output limits, capability flags, and prices for the whole
//! provider shelf, in one lookup surface.
//!
//! The catalog is built from a models.dev feed body (see
//! `catalog_parse`) or from the snapshot bundled with this
//! crate, taken on the date named by the
//! `catalog_snapshot_date` setting in pa-config. Facts the
//! feed does not publish stay unknown: window and output 0,
//! price `None`. Nothing here invents a number.
//!
//! Provider keys are our own preset and service keys; the
//! mapping below turns one into the models.dev provider id
//! that carries its facts. The harness preset's models are
//! carried by the OpenCode Zen provider, so "harness" maps
//! to "opencode"; keys we do not list pass through unchanged.

use crate::catalog_parse::parse_models_dev;

/// The published facts about one model. Window and output
/// are in tokens; 0 means unknown. Prices are USD per 1M
/// tokens; `None` means the feed publishes no price.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelFacts {
    /// Context window, in tokens; 0 = unknown.
    pub window: u64,
    /// Output limit, in tokens; 0 = unknown.
    pub max_output: u64,
    /// The model publishes reasoning support.
    pub reasoning: bool,
    /// The model publishes tool-call support.
    pub tool_call: bool,
    /// The model takes image input.
    pub vision: bool,
    /// Input price, USD per 1M tokens, when published.
    pub input_price: Option<f64>,
    /// Output price, USD per 1M tokens, when published.
    pub output_price: Option<f64>,
    /// Cache-read price, USD per 1M tokens, when the feed
    /// publishes one (NG15 part 2): the ModelPrices port
    /// turns it into a multiplier against the input price.
    pub cache_read_price: Option<f64>,
    /// Cache-write price, USD per 1M tokens, when the feed
    /// publishes one (NG15 part 2).
    pub cache_write_price: Option<f64>,
}

/// One search result: which provider carries the model,
/// under what names, and its facts.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogHit {
    /// The models.dev provider id.
    pub provider_id: String,
    /// The provider display name.
    pub provider_name: String,
    /// The model id under that provider.
    pub model_id: String,
    /// The model display name.
    pub model_name: String,
    /// The model's published facts.
    pub facts: ModelFacts,
}

/// The reasoning vocabulary facts a models.dev entry
/// publishes in its `reasoning_options` array (NG10):
/// the effort vocabulary when an "effort" option is
/// present, the budget flag and bounds when a
/// "budget_tokens" option is present, and the toggle flag
/// when a "toggle" option is present. Absent options stay
/// absent: an empty efforts list here means the entry
/// published an effort option with no values, which is a
/// different fact from publishing none (`None`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReasoningFacts {
    /// The entry's published reasoning flag itself, kept
    /// as an Option because the thinking family rules
    /// distinguish "published false" from "not published"
    /// (the flat ModelFacts flag cannot).
    pub reasoning: Option<bool>,
    /// The published effort vocabulary, in published
    /// order, when an "effort" reasoning option exists.
    pub efforts: Option<Vec<String>>,
    /// The entry publishes a "budget_tokens" option.
    pub budget_tokens: bool,
    /// The budget option's published floor, in tokens.
    pub budget_min: Option<u64>,
    /// The budget option's published ceiling, in tokens.
    pub budget_max: Option<u64>,
    /// The entry publishes a "toggle" option.
    pub toggle: bool,
}

/// One provider's slice of the catalog, models sorted by id.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ProviderEntry {
    pub(crate) provider_id: String,
    pub(crate) provider_name: String,
    pub(crate) models: Vec<CatalogEntry>,
}

/// One model inside a provider entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CatalogEntry {
    pub(crate) model_id: String,
    pub(crate) model_name: String,
    pub(crate) facts: ModelFacts,
    pub(crate) reasoning_facts: ReasoningFacts,
}

/// A parsed models.dev catalog. Providers are stored sorted
/// by provider id, models sorted by model id, so lookups
/// that fall back across providers and searches both come
/// out in a stable order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catalog {
    providers: Vec<ProviderEntry>,
}

/// Our provider key to the models.dev provider id that
/// carries its facts. Keys we do not list pass through
/// unchanged, so a key that already is a models.dev id (or a
/// future one) still resolves; a key nobody publishes
/// simply finds no facts at lookup time.
pub fn models_dev_provider_id(key: &str) -> Option<&str> {
    match key {
        // The harness preset's models live under the
        // OpenCode Zen provider in models.dev.
        "harness" => Some("opencode"),
        "openrouter" => Some("openrouter"),
        "openai" => Some("openai"),
        "anthropic" => Some("anthropic"),
        "groq" => Some("groq"),
        "deepseek" => Some("deepseek"),
        // Verified against the live feed: the id is
        // "togetherai", not "together".
        "together" => Some("togetherai"),
        "mistral" => Some("mistral"),
        "google" => Some("google"),
        other => Some(other),
    }
}

impl Catalog {
    /// Build a catalog from one models.dev feed body.
    /// `None` on a junk body; never panics. The sanity
    /// ceiling applied to published limits is the named
    /// `catalog_window_sanity_max` setting.
    pub fn from_models_dev_json(body: &str) -> Option<Catalog> {
        let sanity_max = pa_config::Settings::default().catalog_window_sanity_max;
        parse_models_dev(body, sanity_max).map(|providers| Catalog { providers })
    }

    /// The catalog snapshot bundled with this crate, for use
    /// before the first feed refresh. An empty catalog if
    /// the bundled file ever failed to parse; the snapshot
    /// test keeps that from shipping.
    pub fn bundled_snapshot() -> Catalog {
        let body = include_str!("../assets/catalog-snapshot.json");
        Catalog::from_models_dev_json(body).unwrap_or_default()
    }

    /// Facts for one model under one of our provider keys.
    /// The mapped models.dev provider is tried first, then
    /// any provider carrying that model id (first in
    /// provider id order). Id matching follows the
    /// original's ModelsDev.entry rule: exact first, then
    /// the suffix rule in [`model_id_matches`], because
    /// catalog ids and door ids differ in vendor prefixing
    /// both ways. `None` when nobody publishes it. The
    /// any-provider fallback here is deliberate and serves
    /// windows and prices only, the original's findCost
    /// road; capability facts take the keyed-only road in
    /// [`Catalog::reasoning_facts`].
    pub fn lookup(&self, provider: &str, model: &str) -> Option<ModelFacts> {
        if let Some(provider_id) = models_dev_provider_id(provider) {
            if let Some(facts) = self.facts_at(provider_id, model) {
                return Some(facts);
            }
        }
        self.find_any(model).map(|m| m.facts)
    }

    /// Case-insensitive substring search over model ids and
    /// names, at most `limit` hits, in stable order
    /// (provider id, then model id).
    pub fn search(&self, query: &str, limit: usize) -> Vec<CatalogHit> {
        let needle = query.to_lowercase();
        let mut hits = Vec::new();
        for provider in &self.providers {
            for model in &provider.models {
                if hits.len() >= limit {
                    return hits;
                }
                if model.model_id.to_lowercase().contains(&needle)
                    || model.model_name.to_lowercase().contains(&needle)
                {
                    hits.push(CatalogHit {
                        provider_id: provider.provider_id.clone(),
                        provider_name: provider.provider_name.clone(),
                        model_id: model.model_id.clone(),
                        model_name: model.model_name.clone(),
                        facts: model.facts,
                    });
                }
            }
        }
        hits
    }

    /// The reasoning vocabulary facts for one model under
    /// one of our provider keys: the mapped models.dev
    /// provider only, exact id first, then the suffix rule
    /// within that provider's own list. `None` when that
    /// provider does not publish the model.
    ///
    /// Deliberately NOT the [`Catalog::lookup`] order:
    /// capability facts never borrow across providers. The
    /// original's ModelsDev.entry reads only the door's own
    /// provider map, and the one cross-provider road in the
    /// original is findCost, which borrows prices, never
    /// capabilities. The borrowed-fact failure this guards
    /// is proven, not theoretical: in the live feed a
    /// reseller (302ai) lists an exact "gemini-2.5-pro"
    /// with reasoning false for its own route, ahead of
    /// google's true entry in provider order, and the old
    /// any-provider fallback here imported that false into
    /// every door whose key lacked the model, resolving
    /// the model to the NONE spec ("This model has no
    /// reasoning control") on doors that serve it fine
    /// (the 0.36.20 Drive B observation, solved in
    /// DRIFT-0.36.23). A door whose key nobody publishes
    /// gets no catalog entry at all, and the family rules
    /// run on the model id alone, exactly the original's
    /// landing for an unmapped key.
    pub fn reasoning_facts(&self, provider: &str, model: &str) -> Option<ReasoningFacts> {
        let provider_id = models_dev_provider_id(provider)?;
        self.reasoning_facts_at(provider_id, model)
    }

    /// Estimated cost in USD of one call at the published
    /// per-1M-token prices: `(input_tokens * input_price +
    /// output_tokens * output_price) / 1_000_000`. `None`
    /// when the model is unknown or either price is missing:
    /// a half-priced estimate is not an estimate.
    pub fn estimate_cost_usd(
        &self,
        provider: &str,
        model: &str,
        input_tokens: u64,
        output_tokens: u64,
    ) -> Option<f64> {
        let facts = self.lookup(provider, model)?;
        let input_price = facts.input_price?;
        let output_price = facts.output_price?;
        Some(
            (input_tokens as f64 * input_price + output_tokens as f64 * output_price) / 1_000_000.0,
        )
    }

    /// How many models the catalog carries, all providers.
    pub fn model_count(&self) -> usize {
        self.providers.iter().map(|p| p.models.len()).sum()
    }

    /// Facts for a model id under one exact provider id.
    fn facts_at(&self, provider_id: &str, model: &str) -> Option<ModelFacts> {
        self.providers
            .iter()
            .find(|p| p.provider_id == provider_id)
            .and_then(|p| find_model(&p.models, model))
            .map(|m| m.facts)
    }

    /// Reasoning facts for a model id under one exact
    /// provider id.
    fn reasoning_facts_at(&self, provider_id: &str, model: &str) -> Option<ReasoningFacts> {
        self.providers
            .iter()
            .find(|p| p.provider_id == provider_id)
            .and_then(|p| find_model(&p.models, model))
            .map(|m| m.reasoning_facts.clone())
    }

    /// One model under any provider: an exact id match
    /// anywhere wins over a suffix match anywhere, so a
    /// reseller's prefixed listing never shadows the
    /// canonical bare entry.
    fn find_any(&self, model: &str) -> Option<&CatalogEntry> {
        self.providers
            .iter()
            .find_map(|p| p.models.iter().find(|m| m.model_id == model))
            .or_else(|| {
                self.providers.iter().find_map(|p| {
                    p.models
                        .iter()
                        .find(|m| model_id_matches(&m.model_id, model))
                })
            })
    }
}

/// Whether a stored catalog id names the requested model:
/// exact, or the original's suffix rule (ModelsDev.entry):
/// the stored id's last path segment equals the requested
/// id's last segment, or the stored id ends with the full
/// requested id. Catalog ids and door-reported ids differ
/// in vendor prefixing both ways ("anthropic/claude-sonnet"
/// in the feed, "claude-sonnet" at the door, and the
/// reverse), so the last segment decides.
fn model_id_matches(stored: &str, requested: &str) -> bool {
    if stored == requested {
        return true;
    }
    let suffix = requested.rsplit('/').next().unwrap_or(requested);
    stored.rsplit('/').next().unwrap_or(stored) == suffix
        || stored.ends_with(&format!("/{requested}"))
}

/// Find one model in a provider's list: exact id first,
/// then the suffix rule, first hit wins.
fn find_model<'a>(models: &'a [CatalogEntry], model: &str) -> Option<&'a CatalogEntry> {
    models
        .iter()
        .find(|m| m.model_id == model)
        .or_else(|| models.iter().find(|m| model_id_matches(&m.model_id, model)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
        "kilo": {
            "id": "kilo",
            "name": "Kilo Gateway",
            "models": {
                "kilo-auto/free": {
                    "id": "kilo-auto/free",
                    "name": "Auto Free",
                    "reasoning": true,
                    "tool_call": true,
                    "modalities": {"input": ["text"]},
                    "limit": {"context": 256000, "output": 32768},
                    "cost": {"input": 0, "output": 0}
                },
                "z-ai/glm-5.3": {
                    "id": "z-ai/glm-5.3",
                    "name": "GLM-5.3",
                    "reasoning": true,
                    "tool_call": true,
                    "modalities": {"input": ["text"]},
                    "limit": {"context": 1048576, "output": 131072},
                    "cost": {"input": 1.4, "output": 4.4}
                }
            }
        },
        "togetherai": {
            "id": "togetherai",
            "name": "Together AI",
            "models": {
                "z-ai/glm-5.3": {
                    "id": "z-ai/glm-5.3",
                    "name": "GLM-5.3",
                    "modalities": {"input": ["text"]},
                    "limit": {"context": 1048576, "output": 131072}
                }
            }
        }
    }"#;

    fn fixture() -> Catalog {
        Catalog::from_models_dev_json(FIXTURE).expect("fixture parses")
    }

    #[test]
    fn junk_bodies_build_no_catalog() {
        assert!(Catalog::from_models_dev_json("").is_none());
        assert!(Catalog::from_models_dev_json("not json").is_none());
        assert!(Catalog::from_models_dev_json("{}").is_none());
    }

    #[test]
    fn lookup_exact_provider_and_model() {
        let facts = fixture()
            .lookup("kilo", "kilo-auto/free")
            .expect("kilo-auto/free is in the fixture");
        assert_eq!(facts.window, 256_000);
        assert_eq!(facts.max_output, 32_768);
        assert!(facts.reasoning);
        assert!(facts.tool_call);
        assert!(!facts.vision);
        assert_eq!(facts.input_price, Some(0.0));
        assert_eq!(facts.output_price, Some(0.0));
    }

    #[test]
    fn lookup_uses_the_provider_key_mapping() {
        // "together" is our key; the feed id is "togetherai".
        let facts = fixture()
            .lookup("together", "z-ai/glm-5.3")
            .expect("mapped lookup finds the model");
        assert_eq!(facts.window, 1_048_576);
        // The mapped provider's own entry wins: togetherai
        // publishes no price for this model.
        assert_eq!(facts.input_price, None);
        assert_eq!(models_dev_provider_id("together"), Some("togetherai"));
        // The harness preset resolves to the OpenCode Zen
        // provider; kilo is no longer a preset of its own
        // and passes through like any unlisted key.
        assert_eq!(models_dev_provider_id("harness"), Some("opencode"));
        assert_eq!(models_dev_provider_id("kilo"), Some("kilo"));
        // Unknown keys pass through unchanged.
        assert_eq!(models_dev_provider_id("some-door"), Some("some-door"));
    }

    #[test]
    fn lookup_falls_back_to_any_provider_carrying_the_model() {
        // OpenRouter is not in the fixture at all, but kilo
        // carries the model id, so the facts still resolve.
        let facts = fixture()
            .lookup("openrouter", "z-ai/glm-5.3")
            .expect("any-provider fallback finds the model");
        assert_eq!(facts.window, 1_048_576);
        assert_eq!(facts.input_price, Some(1.4));
    }

    #[test]
    fn lookup_miss_and_pollinations_honesty() {
        let catalog = fixture();
        assert_eq!(catalog.lookup("kilo", "no/such-model"), None);
        // No provider in the fixture is "pollinations" and
        // openai-fast is carried by nobody: the honest
        // answer is None.
        assert_eq!(catalog.lookup("pollinations", "openai-fast"), None);
    }

    #[test]
    fn estimate_math_and_missing_price() {
        let catalog = fixture();
        // 1M input at 1.4 plus 1M output at 4.4 is 5.80.
        let cost = catalog
            .estimate_cost_usd("kilo", "z-ai/glm-5.3", 1_000_000, 1_000_000)
            .expect("priced model estimates");
        assert!((cost - 5.8).abs() < 1e-9, "cost was {cost}");
        // Half a million input tokens only: 0.5 * 1.4 = 0.70.
        let cost = catalog
            .estimate_cost_usd("kilo", "z-ai/glm-5.3", 500_000, 0)
            .expect("priced model estimates");
        assert!((cost - 0.7).abs() < 1e-9, "cost was {cost}");
        // Free is a real price: zero, not missing.
        assert_eq!(
            catalog.estimate_cost_usd("kilo", "kilo-auto/free", 10_000, 10_000),
            Some(0.0)
        );
        // No published price (togetherai entry) means no
        // estimate, and an unknown model means none either.
        assert_eq!(
            catalog.estimate_cost_usd("together", "z-ai/glm-5.3", 1, 1),
            None
        );
        assert_eq!(catalog.estimate_cost_usd("kilo", "no/such", 1, 1), None);
    }

    #[test]
    fn search_is_case_insensitive_ordered_and_limited() {
        let catalog = fixture();
        let hits = catalog.search("GLM", 10);
        assert_eq!(hits.len(), 2);
        // Stable order: provider id first, so kilo before
        // togetherai for the same model id.
        assert_eq!(hits[0].provider_id, "kilo");
        assert_eq!(hits[1].provider_id, "togetherai");
        assert_eq!(hits[0].model_id, "z-ai/glm-5.3");
        assert_eq!(hits[0].facts.window, 1_048_576);
        // Name matches count too, and the limit is honored.
        let hits = catalog.search("auto free", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].model_name, "Auto Free");
        assert_eq!(catalog.search("glm", 1).len(), 1);
        assert!(catalog.search("glm", 0).is_empty());
        assert!(catalog.search("nothing-matches", 10).is_empty());
    }

    #[test]
    fn model_count_covers_every_provider() {
        assert_eq!(fixture().model_count(), 3);
        assert_eq!(Catalog::default().model_count(), 0);
    }

    #[test]
    fn suffix_match_finds_a_bare_feed_key_for_a_prefixed_door_id() {
        // The live greenpt feed keys this model bare while
        // doors report it prefixed (found by the 0.36.17
        // compaction drive): both facts and reasoning facts
        // must resolve, the way the original's
        // ModelsDev.entry suffix rule resolves them.
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "greenpt": {
                "id": "greenpt",
                "name": "GreenPT",
                "models": {
                    "holo2-30b-a3b": {
                        "id": "holo2-30b-a3b",
                        "name": "Holo2",
                        "reasoning": true,
                        "reasoning_options": [
                            {"type": "effort",
                             "values": ["low", "medium", "high"]}
                        ],
                        "limit": {"context": 22016, "output": 16384}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        let facts = catalog
            .lookup("", "greenpt/holo2-30b-a3b")
            .expect("suffix match finds the bare-keyed entry");
        assert_eq!(facts.window, 22_016);
        assert_eq!(facts.max_output, 16_384);
        // Capability facts resolve under the model's own
        // provider key, the original's keyed-only rule
        // (0.36.23): the suffix rule applies within that
        // provider's list.
        let reasoning = catalog
            .reasoning_facts("greenpt", "greenpt/holo2-30b-a3b")
            .expect("suffix match finds the reasoning facts");
        assert_eq!(reasoning.reasoning, Some(true));
        assert_eq!(
            reasoning.efforts,
            Some(vec![
                "low".to_owned(),
                "medium".to_owned(),
                "high".to_owned()
            ])
        );
    }

    #[test]
    fn suffix_match_finds_a_prefixed_feed_key_for_a_bare_door_id() {
        // The reverse prefixing: the poolside feed keys its
        // models with the full prefixed id.
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "poolside": {
                "id": "poolside",
                "name": "Poolside",
                "models": {
                    "poolside/laguna-m.1": {
                        "id": "poolside/laguna-m.1",
                        "name": "Laguna M.1",
                        "reasoning": true,
                        "reasoning_options": [{"type": "toggle"}],
                        "limit": {"context": 262144, "output": 32768}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        let reasoning = catalog
            .reasoning_facts("poolside", "laguna-m.1")
            .expect("suffix match finds the prefixed entry");
        assert!(reasoning.toggle);
        assert_eq!(
            catalog
                .lookup("", "laguna-m.1")
                .expect("facts resolve too")
                .window,
            262_144
        );
    }

    #[test]
    fn reasoning_facts_never_borrow_another_providers_verdict() {
        // The 0.36.20 Drive B defect, reproduced as data
        // (DRIFT-0.36.23): a reseller whose own route does
        // not expose reasoning lists the model with
        // reasoning false; the model's home provider lists
        // it true with a budget vocabulary. Capability facts
        // come from the door's own provider key only.
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "302ai": {
                "id": "302ai", "name": "302.AI",
                "models": {
                    "gemini-2.5-pro": {
                        "id": "gemini-2.5-pro", "name": "Gemini 2.5 Pro",
                        "reasoning": false,
                        "limit": {"context": 1000000, "output": 65536}
                    }
                }
            },
            "google": {
                "id": "google", "name": "Google",
                "models": {
                    "gemini-2.5-pro": {
                        "id": "gemini-2.5-pro", "name": "Gemini 2.5 Pro",
                        "reasoning": true,
                        "reasoning_options": [
                            {"type": "budget_tokens",
                             "min": 128, "max": 32768}
                        ],
                        "limit": {"context": 1048576, "output": 65536}
                    }
                }
            },
            "opencode": {
                "id": "opencode", "name": "OpenCode Zen",
                "models": {
                    "some-other-model": {
                        "id": "some-other-model", "name": "Other",
                        "reasoning": true,
                        "limit": {"context": 8192, "output": 4096}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        // The home provider's own facts resolve whole.
        let google = catalog
            .reasoning_facts("google", "gemini-2.5-pro")
            .expect("google publishes the model");
        assert_eq!(google.reasoning, Some(true));
        assert_eq!(google.budget_min, Some(128));
        assert_eq!(google.budget_max, Some(32_768));
        // A door whose provider does not publish the model
        // gets NO facts, never the reseller's false.
        assert!(catalog
            .reasoning_facts("opencode", "gemini-2.5-pro")
            .is_none());
        assert!(catalog.reasoning_facts("", "gemini-2.5-pro").is_none());
        // Windows still resolve across providers: the
        // lookup road is the original's findCost road and
        // is unchanged by the capability fix.
        assert!(catalog.lookup("", "gemini-2.5-pro").is_some());
    }

    #[test]
    fn reasoning_facts_keep_the_keyed_providers_own_false() {
        // A false from the door's OWN provider stays
        // authoritative: the keyed-only rule removes
        // borrowed verdicts, not the NONE spec itself.
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "google": {
                "id": "google", "name": "Google",
                "models": {
                    "gemini-2.5-pro-preview-tts": {
                        "id": "gemini-2.5-pro-preview-tts",
                        "name": "Gemini 2.5 Pro TTS",
                        "reasoning": false,
                        "limit": {"context": 32768, "output": 16384}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        let facts = catalog
            .reasoning_facts("google", "gemini-2.5-pro-preview-tts")
            .expect("google publishes the model");
        assert_eq!(facts.reasoning, Some(false));
    }

    #[test]
    fn exact_match_wins_over_suffix_match() {
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "aaa": {
                "id": "aaa", "name": "A",
                "models": {
                    "x/model": {
                        "id": "x/model", "name": "Prefixed",
                        "limit": {"context": 111, "output": 10}
                    }
                }
            },
            "zzz": {
                "id": "zzz", "name": "Z",
                "models": {
                    "model": {
                        "id": "model", "name": "Bare",
                        "limit": {"context": 222, "output": 10}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        // The exact prefixed entry wins for the prefixed id
        // even though the bare entry's id also suffix-matches.
        assert_eq!(catalog.lookup("", "x/model").expect("exact").window, 111);
        assert_eq!(catalog.lookup("", "model").expect("exact").window, 222);
    }

    #[test]
    fn bundled_snapshot_parses_with_the_free_shelf() {
        let catalog = Catalog::bundled_snapshot();
        assert!(catalog.model_count() > 0);
        let kilo_auto = catalog
            .lookup("kilo", "kilo-auto/free")
            .expect("snapshot carries kilo-auto/free");
        assert_eq!(kilo_auto.window, 256_000);
        let or_free = catalog
            .lookup("openrouter", "openrouter/free")
            .expect("snapshot carries openrouter/free");
        assert_eq!(or_free.window, 200_000);
        let nemotron = catalog
            .lookup("kilo", "nvidia/nemotron-3-ultra-550b-a55b:free")
            .expect("snapshot carries the nemotron free model");
        assert_eq!(nemotron.window, 1_000_000);
    }
}

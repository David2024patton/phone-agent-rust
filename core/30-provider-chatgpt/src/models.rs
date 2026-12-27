//! The plan model catalog: parsing the resource's
//! /models reply the way the original's
//! ChatGptProtocol.models does, and the model entry
//! shape the store carries.

use serde::{Deserialize, Serialize};

use crate::protocol::Config;
use crate::thinking;

/// One model a ChatGPT account offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelEntry {
    /// The model slug.
    pub id: String,
    /// The display name, when the catalog gave one.
    pub display_name: Option<String>,
    /// The note naming the plan as the source.
    pub note: Option<String>,
    /// Whether the model reasons, when known.
    pub reasoning: Option<bool>,
    /// The supported reasoning effort words, when the
    /// catalog listed them.
    pub reasoning_efforts: Option<Vec<String>>,
    /// The default reasoning effort word, when given.
    pub default_reasoning_effort: Option<String>,
}

impl Default for ModelEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            display_name: None,
            note: None,
            reasoning: None,
            reasoning_efforts: None,
            default_reasoning_effort: None,
        }
    }
}

impl ModelEntry {
    /// A candidate entry for a newer-model check.
    pub fn candidate(id: &str, display_name: &str) -> Self {
        Self {
            id: id.to_owned(),
            display_name: Some(display_name.to_owned()),
            reasoning: Some(true),
            ..Self::default()
        }
    }
}

fn str_field(obj: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<String> {
    obj.get(key).and_then(|v| v.as_str()).map(str::to_owned)
}

/// Parse a /models reply body: keep only entries whose
/// visibility is "list" and whose slug is non-blank,
/// read reasoning efforts from supported_reasoning_levels
/// or supported_reasoning_efforts (objects with an
/// effort field, or plain strings), stamp the plan note,
/// and deduplicate by id. An unparseable reply is an
/// error with the original's wording.
pub fn parse_models(config: &Config, body: &str) -> Result<Vec<ModelEntry>, String> {
    let root: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| "ChatGPT returned an unsupported model list.".to_owned())?;
    let Some(items) = root.get("models").and_then(|v| v.as_array()) else {
        return Err("ChatGPT returned an unsupported model list.".to_owned());
    };
    let mut out: Vec<ModelEntry> = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        if str_field(obj, "visibility").as_deref() != Some("list") {
            continue;
        }
        let Some(slug) = str_field(obj, "slug").filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let supported = obj
            .get("supported_reasoning_levels")
            .or_else(|| obj.get("supported_reasoning_efforts"))
            .and_then(|v| v.as_array());
        let efforts: Option<Vec<String>> = supported.map(|list| {
            let mut words: Vec<String> = Vec::new();
            for entry in list {
                let word = match entry {
                    serde_json::Value::Object(o) => {
                        o.get("effort").and_then(|v| v.as_str()).map(str::to_owned)
                    }
                    serde_json::Value::String(s) => Some(s.clone()),
                    _ => None,
                };
                if let Some(w) = word {
                    if !words.contains(&w) {
                        words.push(w);
                    }
                }
            }
            words
        });
        let reasoning = obj
            .get("supports_reasoning")
            .and_then(|v| v.as_bool())
            .or_else(|| efforts.as_ref().map(|e| e.iter().any(|w| w != "none")))
            .or_else(|| {
                let probe = ModelEntry {
                    id: slug.clone(),
                    ..ModelEntry::default()
                };
                if thinking::levels_for(&probe).is_empty() {
                    None
                } else {
                    Some(true)
                }
            });
        let entry = ModelEntry {
            id: slug.clone(),
            display_name: str_field(obj, "display_name"),
            note: Some(config.model_note.clone()),
            reasoning,
            reasoning_efforts: efforts,
            default_reasoning_effort: str_field(obj, "default_reasoning_level")
                .or_else(|| str_field(obj, "default_reasoning_effort")),
        };
        if !out.iter().any(|m| m.id == entry.id) {
            out.push(entry);
        }
    }
    Ok(out)
}

/// Merge a fetched catalog with the verified models,
/// deduplicated by id, the refreshModels publish rule.
pub fn merge_catalog(fetched: Vec<ModelEntry>, verified: &[ModelEntry]) -> Vec<ModelEntry> {
    let mut out = fetched;
    for model in verified {
        if !out.iter().any(|m| m.id == model.id) {
            out.push(model.clone());
        }
    }
    out
}

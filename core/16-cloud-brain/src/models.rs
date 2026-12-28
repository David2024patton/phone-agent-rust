//! Parsing a door's `/models` answer into model ids.
//!
//! The OpenAI shape is an object with a `data` array, each
//! entry carrying an `id`. A bare top-level array of the
//! same entries is accepted too, since a few doors answer
//! that way. The Gemini shape (NG10 R3) is an object with
//! a `models` array whose entries carry a `name` of the
//! form `models/<id>`; the id is the part after the
//! prefix. Anything else, entries without a usable id,
//! and unparseable bodies yield what could be read, or an
//! empty list: a door with no readable models is a plain
//! empty result, never an error the caller has to decode.

/// The model id strings from one `/models` response body,
/// in the order the door listed them.
pub fn parse_models(body: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    if let Some(entries) = v.get("models").and_then(|m| m.as_array()) {
        return entries
            .iter()
            .filter_map(|entry| {
                let name = entry.get("name")?.as_str()?;
                let id = name.strip_prefix("models/").unwrap_or(name);
                if id.is_empty() {
                    None
                } else {
                    Some(id.to_owned())
                }
            })
            .collect();
    }
    let entries = match &v {
        serde_json::Value::Array(list) => Some(list.as_slice()),
        serde_json::Value::Object(_) => v
            .get("data")
            .and_then(|d| d.as_array())
            .map(|list| list.as_slice()),
        _ => None,
    };
    let Some(entries) = entries else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| match entry {
            serde_json::Value::String(id) => Some(id.clone()),
            _ => entry
                .get("id")
                .and_then(|id| id.as_str())
                .map(str::to_owned),
        })
        .collect()
}

/// One model's reasoning facts as its own door reported
/// them in a `/models` answer (the original's ModelEntry
/// reasoning fields, as `ModelCatalog.parseCatalog` reads
/// them). Every fact is optional: a door that reports
/// nothing yields all `None`, which the thinking
/// resolution reads as "unknown", never as "no".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportedModel {
    pub id: String,
    /// The reported reasoning flag, when the door states
    /// one (directly, through capabilities, or derived
    /// from a reported vocabulary or parameter list).
    pub reasoning: Option<bool>,
    /// The reported effort vocabulary, normalized and
    /// ordered lowest to highest when every name is a
    /// known level; `None` when the door reported none.
    pub reasoning_efforts: Option<Vec<String>>,
    /// The reported default effort, kept only when it is
    /// one of the reported efforts.
    pub default_reasoning_effort: Option<String>,
}

/// Parse one `/models` answer into reported model facts,
/// the NG10 companion to [`parse_models`]. `gemini`
/// selects the Gemini shape (a `models` array whose
/// entries carry a `thinking` boolean); every other kind
/// token reads the OpenAI data-array shape, as the chat,
/// Responses, and Anthropic doors all answer it. Entries
/// without a usable id are skipped; an unparseable body
/// yields an empty list.
pub fn parse_reported_models(body: &str, gemini: bool) -> Vec<ReportedModel> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    if gemini {
        let Some(entries) = v.get("models").and_then(|m| m.as_array()) else {
            return Vec::new();
        };
        return entries
            .iter()
            .filter_map(|entry| {
                let name = entry.get("name")?.as_str()?;
                let id = name.strip_prefix("models/").unwrap_or(name);
                if id.is_empty() {
                    return None;
                }
                Some(ReportedModel {
                    id: id.to_owned(),
                    reasoning: entry.get("thinking").and_then(|t| t.as_bool()),
                    ..ReportedModel::default()
                })
            })
            .collect();
    }
    let Some(entries) = v.get("data").and_then(|d| d.as_array()) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let id = entry.get("id")?.as_str()?;
            if id.trim().is_empty() {
                return None;
            }
            let effort_obj = entry.get("effort").and_then(|e| e.as_object());
            let reasoning_obj = entry.get("reasoning").and_then(|r| r.as_object());
            let efforts = reported_efforts(
                effort_obj
                    .and_then(|o| o.get("supported_levels"))
                    .or_else(|| reasoning_obj.and_then(|o| o.get("supported_efforts")))
                    .or_else(|| entry.get("supported_reasoning_efforts"))
                    .or_else(|| entry.get("supported_reasoning_levels")),
            );
            let default_effort = [
                effort_obj.and_then(|o| o.get("default_level")),
                reasoning_obj.and_then(|o| o.get("default_effort")),
                entry.get("default_reasoning_effort"),
                entry.get("default_reasoning_level"),
            ]
            .into_iter()
            .flatten()
            .find_map(|value| value.as_str())
            .map(|word| word.trim().to_lowercase())
            .filter(|word| {
                efforts
                    .as_ref()
                    .map(|list| list.contains(word))
                    .unwrap_or(false)
            });
            let reasoning = entry
                .get("reasoning")
                .and_then(|r| r.as_bool())
                .or_else(|| {
                    entry
                        .get("capabilities")
                        .and_then(|c| c.get("reasoning"))
                        .and_then(|r| r.as_bool())
                })
                .or_else(|| {
                    efforts.as_ref().map(|list| {
                        list.iter()
                            .any(|name| !matches!(name.as_str(), "none" | "disabled" | "off"))
                    })
                })
                .or_else(|| {
                    entry
                        .get("supported_parameters")
                        .and_then(|p| p.as_array())
                        .map(|params| {
                            params.iter().any(|p| {
                                p.as_str()
                                    .map(|text| text.contains("reasoning"))
                                    .unwrap_or(false)
                            })
                        })
                });
            Some(ReportedModel {
                id: id.to_owned(),
                reasoning,
                reasoning_efforts: efforts,
                default_reasoning_effort: default_effort,
            })
        })
        .collect()
}

/// Normalize one reported effort vocabulary, the
/// original's reportedEfforts: at most 16 entries, each a
/// plain string (or an object carrying an "effort"
/// string), trimmed, at most 32 characters, no control
/// characters; any violation discards the whole list.
/// Names are lowercased and deduped; when every name is a
/// known level the list is ordered by ladder rank,
/// otherwise the provider's order stands.
fn reported_efforts(value: Option<&serde_json::Value>) -> Option<Vec<String>> {
    let array = value?.as_array()?;
    if array.len() > 16 {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for item in array {
        let raw = match item {
            serde_json::Value::Object(obj) => obj.get("effort")?.as_str()?,
            _ => item.as_str()?,
        };
        let name = raw.trim();
        if name.is_empty() || name.chars().count() > 32 || name.chars().any(|c| c.is_control()) {
            return None;
        }
        let lowered = name.to_lowercase();
        if !names.contains(&lowered) {
            names.push(lowered);
        }
    }
    let levels: Option<Vec<crate::thinking::ThinkingLevel>> = names
        .iter()
        .map(|name| crate::thinking_specs::custom_native(name))
        .collect();
    if let Some(levels) = levels {
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_by_key(|i| levels[*i].rank());
        return Some(order.into_iter().map(|i| names[i].clone()).collect());
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_list_shape_reads_model_names() {
        let body = r#"{"models":[{"name":"models/gemini-2.5-pro",
            "supportedGenerationMethods":["generateContent"]},
            {"name":"models/gemini-2.0-flash"}, {"name":"models/"},
            {"displayName":"no name field"}]}"#;
        assert_eq!(
            parse_models(body),
            vec!["gemini-2.5-pro".to_owned(), "gemini-2.0-flash".to_owned()]
        );
        // The data-array shape still reads as before.
        let body = r#"{"data":[{"id":"acme/chatty"}]}"#;
        assert_eq!(parse_models(body), vec!["acme/chatty".to_owned()]);
    }

    #[test]
    fn reported_efforts_and_default_parse() {
        let body = r#"{"data":[{"id":"acme/chatty",
            "effort":{"supported_levels":["high","low","medium"],
                      "default_level":"medium"}}]}"#;
        let models = parse_reported_models(body, false);
        assert_eq!(models.len(), 1);
        assert_eq!(
            models[0].reasoning_efforts,
            Some(vec![
                "low".to_owned(),
                "medium".to_owned(),
                "high".to_owned()
            ])
        );
        assert_eq!(
            models[0].default_reasoning_effort.as_deref(),
            Some("medium")
        );
        // A vocabulary with a non-off level implies reasoning.
        assert_eq!(models[0].reasoning, Some(true));
    }

    #[test]
    fn reported_reasoning_false_and_unlisted_default() {
        let body = r#"{"data":[{"id":"acme/plain","reasoning":false,
            "supported_reasoning_efforts":["low","high"],
            "default_reasoning_effort":"max"}]}"#;
        let models = parse_reported_models(body, false);
        assert_eq!(models[0].reasoning, Some(false));
        // The default is dropped: it is not in the reported list.
        assert_eq!(models[0].default_reasoning_effort, None);
    }

    #[test]
    fn reported_vocabulary_validation_discards_bad_lists() {
        let too_long = format!(
            r#"{{"data":[{{"id":"m","supported_reasoning_levels":{}}}]}}"#,
            serde_json::json!((0..17).map(|i| format!("l{i}")).collect::<Vec<_>>())
        );
        assert_eq!(
            parse_reported_models(&too_long, false)[0].reasoning_efforts,
            None
        );
        let blank = r#"{"data":[{"id":"m","supported_reasoning_levels":["low"," "]}]}"#;
        assert_eq!(
            parse_reported_models(blank, false)[0].reasoning_efforts,
            None
        );
    }

    #[test]
    fn gemini_shape_reads_the_thinking_flag() {
        let body = r#"{"models":[{"name":"models/gemini-2.5-pro","thinking":true},
            {"name":"models/gemini-2.0-flash"}]}"#;
        let models = parse_reported_models(body, true);
        assert_eq!(models[0].id, "gemini-2.5-pro");
        assert_eq!(models[0].reasoning, Some(true));
        assert_eq!(models[1].reasoning, None);
    }

    #[test]
    fn openai_shape() {
        let body = r#"{"object":"list","data":[{"id":"a/one"},{"id":"b/two"}]}"#;
        assert_eq!(parse_models(body), ["a/one", "b/two"]);
    }

    #[test]
    fn bare_array_shape() {
        let body = r#"[{"id":"m1"},{"id":"m2"}]"#;
        assert_eq!(parse_models(body), ["m1", "m2"]);
    }

    #[test]
    fn entries_without_ids_are_skipped() {
        let body = r#"{"data":[{"name":"no id"},{"id":"kept"},{}]}"#;
        assert_eq!(parse_models(body), ["kept"]);
    }

    #[test]
    fn junk_bodies_give_an_empty_list() {
        assert!(parse_models("").is_empty());
        assert!(parse_models("not json").is_empty());
        assert!(parse_models(r#"{"nope":true}"#).is_empty());
        assert!(parse_models(r#"{"data":{}}"#).is_empty());
    }
}

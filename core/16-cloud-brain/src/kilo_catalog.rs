//! Reading the Kilo gateway's model list down to the
//! free models the harness pool may carry (NG9).
//!
//! The Kilo door answers `GET /models` with either a
//! bare array of model entries or an object carrying
//! them under `data` (the OpenAI list shape). An entry
//! belongs in the pool when it is free (`isFree` is true)
//! and it can call tools (its `supported_parameters`
//! array contains "tools"): a pooled model that cannot
//! call tools cannot drive the agent loop, so it is left
//! out on purpose, not by accident.
//!
//! Both failure shapes are plain words the shell shows
//! as-is: a body that does not parse as either shape
//! could not be read, and a body that parses but leaves
//! no survivors means Kilo currently offers nothing the
//! pool can use. Neither is an empty list in disguise.

/// Filter one Kilo `/models` body to the pool's model
/// ids, in the body's order, deduped by id.
pub fn filter_kilo_free_models(body: &str) -> Result<Vec<String>, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "Kilo model list could not be read".to_owned())?;
    let entries: &[serde_json::Value] = match &parsed {
        serde_json::Value::Array(rows) => rows,
        serde_json::Value::Object(_) => match parsed.get("data").and_then(|d| d.as_array()) {
            Some(rows) => rows,
            None => return Err("Kilo model list could not be read".to_owned()),
        },
        _ => return Err("Kilo model list could not be read".to_owned()),
    };
    let mut ids: Vec<String> = Vec::new();
    for entry in entries {
        let free = entry.get("isFree").and_then(|f| f.as_bool()) == Some(true);
        let tools = entry
            .get("supported_parameters")
            .and_then(|p| p.as_array())
            .map(|params| params.iter().any(|p| p.as_str() == Some("tools")))
            .unwrap_or(false);
        if !free || !tools {
            continue;
        }
        if let Some(id) = entry.get("id").and_then(|i| i.as_str()) {
            if !ids.iter().any(|kept| kept == id) {
                ids.push(id.to_owned());
            }
        }
    }
    if ids.is_empty() {
        return Err("Kilo has no free models with tool support available".to_owned());
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_entries_filter_to_free_tool_models_in_order() {
        let body = r#"{"data":[
            {"id":"a/free","isFree":true,"supported_parameters":["tools","temperature"]},
            {"id":"b/paid","isFree":false,"supported_parameters":["tools"]},
            {"id":"c/free-no-tools","isFree":true,"supported_parameters":["temperature"]},
            {"id":"d/free","isFree":true,"supported_parameters":["tools"]},
            {"id":"e/free-no-params","isFree":true}
        ]}"#;
        assert_eq!(
            filter_kilo_free_models(body),
            Ok(vec!["a/free".to_owned(), "d/free".to_owned()])
        );
    }

    #[test]
    fn bare_array_shape_is_accepted() {
        let body = r#"[{"id":"a/free","isFree":true,"supported_parameters":["tools"]}]"#;
        assert_eq!(filter_kilo_free_models(body), Ok(vec!["a/free".to_owned()]));
    }

    #[test]
    fn duplicates_are_deduped_keeping_first_order() {
        let body = r#"[
            {"id":"a/free","isFree":true,"supported_parameters":["tools"]},
            {"id":"b/free","isFree":true,"supported_parameters":["tools"]},
            {"id":"a/free","isFree":true,"supported_parameters":["tools"]}
        ]"#;
        assert_eq!(
            filter_kilo_free_models(body),
            Ok(vec!["a/free".to_owned(), "b/free".to_owned()])
        );
    }

    #[test]
    fn zero_survivors_is_the_named_error() {
        let body = r#"{"data":[{"id":"b/paid","isFree":false,"supported_parameters":["tools"]}]}"#;
        assert_eq!(
            filter_kilo_free_models(body),
            Err("Kilo has no free models with tool support available".to_owned())
        );
        assert_eq!(
            filter_kilo_free_models("[]"),
            Err("Kilo has no free models with tool support available".to_owned())
        );
    }

    #[test]
    fn unreadable_bodies_are_the_named_error() {
        for body in ["not json", "{}", "{\"models\":[]}", "42", "\"text\""] {
            assert_eq!(
                filter_kilo_free_models(body),
                Err("Kilo model list could not be read".to_owned()),
                "{body}"
            );
        }
    }
}

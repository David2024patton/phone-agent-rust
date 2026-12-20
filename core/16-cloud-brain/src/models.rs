//! Parsing a door's `/models` answer into model ids.
//!
//! The OpenAI shape is an object with a `data` array, each
//! entry carrying an `id`. A bare top-level array of the
//! same entries is accepted too, since a few doors answer
//! that way. Anything else, entries without an `id`, and
//! unparseable bodies yield what could be read, or an empty
//! list: a door with no readable models is a plain empty
//! result, never an error the caller has to decode.

/// The model id strings from one `/models` response body,
/// in the order the door listed them.
pub fn parse_models(body: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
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

#[cfg(test)]
mod tests {
    use super::*;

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

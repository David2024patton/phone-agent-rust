//! Schema validation for tool calls, the Phase 6 gate
//! that keeps a malformed call from ever running: the
//! scripted bad model in the tests is refused, never
//! executed. A call is checked against the schema set
//! the installed registry offers (the OpenAI-style tools
//! array), and every refusal is a plain-words sentence
//! naming the tool and the problem, fit to feed back to
//! the model as the tool message and to log in the
//! trail.

use serde_json::Value;

/// Check one tool call against the offered schemas and
/// return the normalized arguments object on success.
///
/// `schemas` is the OpenAI-style tools array: entries
/// with `function.name` and `function.parameters`
/// (`required`, `properties`). The call's arguments may
/// arrive as a JSON string (the wire shape) or as a
/// value; a string is parsed first. The parsed arguments
/// must be a JSON object, every required field must be
/// present, and every present field with a declared type
/// (`string`, `integer`, `number`, `boolean`, `array`,
/// `object`) or an `enum` list must match it.
pub fn validate_call(schemas: &Value, name: &str, arguments: &Value) -> Result<Value, String> {
    let entry = schemas
        .as_array()
        .and_then(|entries| {
            entries.iter().find(|e| {
                e.get("function")
                    .and_then(|f| f.get("name"))
                    .and_then(|n| n.as_str())
                    == Some(name)
            })
        })
        .ok_or_else(|| format!("unknown tool {name}: it is not in the active tool set"))?;

    let parsed = match arguments {
        Value::String(text) => serde_json::from_str(text).map_err(|_| {
            format!("The {name} call was not run: the arguments were not valid JSON.")
        })?,
        other => other.clone(),
    };
    let object = match parsed {
        Value::Object(map) => map,
        other => {
            return Err(format!(
                "The {name} call was not run: the arguments must be a JSON object, not {}.",
                kind_word(&other)
            ));
        }
    };

    let parameters = entry
        .get("function")
        .and_then(|f| f.get("parameters"))
        .cloned()
        .unwrap_or(Value::Null);

    if let Some(required) = parameters.get("required").and_then(|r| r.as_array()) {
        for field in required.iter().filter_map(|f| f.as_str()) {
            if !object.contains_key(field) {
                return Err(format!(
                    "The {name} call was not run: the required field \"{field}\" is missing."
                ));
            }
        }
    }

    if let Some(properties) = parameters.get("properties").and_then(|p| p.as_object()) {
        for (field, value) in &object {
            let Some(spec) = properties.get(field) else {
                continue;
            };
            if let Some(declared) = spec.get("type").and_then(|t| t.as_str()) {
                if !type_matches(declared, value) {
                    return Err(format!(
                        "The {name} call was not run: the field \"{field}\" must be a {declared}, not {}.",
                        kind_word(value)
                    ));
                }
            }
            if let Some(choices) = spec.get("enum").and_then(|e| e.as_array()) {
                if !choices.contains(value) {
                    let words: Vec<String> = choices.iter().map(|c| c.to_string()).collect();
                    return Err(format!(
                        "The {name} call was not run: the field \"{field}\" must be one of {}, not {}.",
                        words.join(", "),
                        value
                    ));
                }
            }
        }
    }

    Ok(Value::Object(object))
}

/// Whether a value matches a declared JSON schema type.
/// An undeclared or unknown type name is not checked.
fn type_matches(declared: &str, value: &Value) -> bool {
    match declared {
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => true,
    }
}

/// The plain word for a JSON value's kind.
fn kind_word(value: &Value) -> &'static str {
    match value {
        Value::Null => "nothing",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schemas() -> Value {
        serde_json::json!([
            {
                "type": "function",
                "function": {
                    "name": "fetch",
                    "parameters": {
                        "type": "object",
                        "required": ["url", "source"],
                        "properties": {
                            "url": { "type": "string" },
                            "source": {
                                "type": "string",
                                "enum": ["user_words", "context"],
                            },
                            "count": { "type": "integer" },
                        },
                    },
                },
            },
            {
                "type": "function",
                "function": {
                    "name": "calc",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "expr": { "type": "string" },
                        },
                    },
                },
            },
        ])
    }

    #[test]
    fn good_call_normalizes_string_arguments_to_an_object() {
        let out = validate_call(
            &schemas(),
            "fetch",
            &Value::String(
                "{\"url\":\"https://example.com\",\"source\":\"user_words\",\"count\":2}"
                    .to_owned(),
            ),
        )
        .unwrap();
        assert_eq!(out["url"], "https://example.com");
        assert_eq!(out["count"], 2);
    }

    #[test]
    fn unknown_tool_is_refused_by_name() {
        let err = validate_call(&schemas(), "nope", &serde_json::json!({})).unwrap_err();
        assert_eq!(err, "unknown tool nope: it is not in the active tool set");
    }

    #[test]
    fn unparseable_arguments_are_refused_plainly() {
        let err =
            validate_call(&schemas(), "calc", &Value::String("not json {".to_owned())).unwrap_err();
        assert!(err.contains("calc"), "{err}");
        assert!(err.contains("the arguments were not valid JSON"), "{err}");
    }

    #[test]
    fn non_object_arguments_are_refused() {
        let err = validate_call(&schemas(), "calc", &serde_json::json!([1, 2])).unwrap_err();
        assert!(err.contains("must be a JSON object"), "{err}");
    }

    #[test]
    fn missing_required_field_is_refused_by_name() {
        let err = validate_call(
            &schemas(),
            "fetch",
            &serde_json::json!({ "source": "user_words" }),
        )
        .unwrap_err();
        assert!(err.contains("\"url\""), "{err}");
        assert!(err.contains("missing"), "{err}");
    }

    #[test]
    fn wrong_type_is_refused_by_name() {
        let err = validate_call(
            &schemas(),
            "fetch",
            &serde_json::json!({ "url": 42, "source": "user_words" }),
        )
        .unwrap_err();
        assert!(err.contains("\"url\""), "{err}");
        assert!(err.contains("must be a string"), "{err}");
    }

    #[test]
    fn enum_violation_is_refused_by_name() {
        let err = validate_call(
            &schemas(),
            "fetch",
            &serde_json::json!({ "url": "https://example.com", "source": "telepathy" }),
        )
        .unwrap_err();
        assert!(err.contains("\"source\""), "{err}");
        assert!(err.contains("must be one of"), "{err}");
    }
}

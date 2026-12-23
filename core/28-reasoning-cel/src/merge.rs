//! The request-body merge: a mapping's result object
//! merged over the natively built request body.
//!
//! A port of the original's `ReasoningMapping.merge`
//! (`llm/ReasoningMapping.kt`): a recursive JSON merge
//! where nested objects merge key by key, everything else
//! (including arrays) replaces wholesale, and an explicit
//! JSON null in the patch DELETES the field from the body.
//! This is the only way a mapping touches a request: it
//! can add, replace, or delete body fields, and nothing
//! else (never the URL, the headers, or the key).

use serde_json::{Map, Value};

/// Merge `patch` over `body` and return the merged
/// object. Neither input is modified.
pub fn merge(body: &Map<String, Value>, patch: &Map<String, Value>) -> Map<String, Value> {
    let mut result = body.clone();
    for (key, value) in patch {
        match value {
            Value::Null => {
                result.remove(key);
            }
            Value::Object(patch_child) => {
                let existing = match result.get(key) {
                    Some(Value::Object(existing)) => existing.clone(),
                    _ => Map::new(),
                };
                result.insert(key.clone(), Value::Object(merge(&existing, patch_child)));
            }
            _ => {
                result.insert(key.clone(), value.clone());
            }
        }
    }
    result
}

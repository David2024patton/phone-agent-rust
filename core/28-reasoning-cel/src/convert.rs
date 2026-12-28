//! Conversion from an evaluated [`Value`] to JSON, under
//! the original's conversion rules (`toJson` in
//! `llm/ReasoningMapping.kt`).
//!
//! The rules, in the order they bite: nesting deeper than
//! the depth bound is refused; numbers must be finite;
//! object keys must be strings; anything that is not a
//! JSON value at all (bytes, in this crate) is refused.
//! The caller then checks the converted value is an
//! object and that its serialized size is inside the
//! result bound, in that order, as the original does.

use crate::config::Bounds;
use crate::error::MappingError;
use crate::value::Value as CelValue;
use serde_json::{Map, Number, Value as Json};

/// Convert `value` to JSON. `depth` is the nesting depth
/// of `value` itself; the engine enters with 0 for the
/// result, and each level of list or map nesting below it
/// adds one, exactly the original's depth parameter.
pub fn to_json(value: &CelValue, depth: usize, bounds: &Bounds) -> Result<Json, MappingError> {
    if depth > bounds.max_result_depth {
        return Err(MappingError::new("Mapping result is too deeply nested."));
    }
    Ok(match value {
        CelValue::Null => Json::Null,
        CelValue::Bool(b) => Json::Bool(*b),
        CelValue::Int(v) => Json::Number(Number::from(*v)),
        CelValue::Uint(v) => Json::Number(Number::from(*v)),
        CelValue::Double(v) => {
            if !v.is_finite() {
                return Err(MappingError::new("JSON numbers must be finite."));
            }
            match Number::from_f64(*v) {
                Some(n) => Json::Number(n),
                None => return Err(MappingError::new("JSON numbers must be finite.")),
            }
        }
        CelValue::Str(s) => Json::String(s.clone()),
        CelValue::Bytes(_) => {
            return Err(MappingError::new("Mapping must contain only JSON values."));
        }
        CelValue::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(to_json(item, depth + 1, bounds)?);
            }
            Json::Array(out)
        }
        CelValue::Map(entries) => {
            let mut out = Map::new();
            for (key, item) in entries {
                let key = match key {
                    CelValue::Str(s) => s.clone(),
                    _ => {
                        return Err(MappingError::new("JSON object keys must be strings."));
                    }
                };
                let converted = to_json(item, depth + 1, bounds)?;
                out.insert(key, converted);
            }
            Json::Object(out)
        }
    })
}

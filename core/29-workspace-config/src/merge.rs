//! The layering merge: a port of the original
//! ConfigDocument.merge. Objects merge field by field,
//! arrays concatenate (earlier layer first), anything
//! else is replaced by the later layer. A null in the
//! later layer replaces too; readers treat a merged
//! null as absent, as the original ConfigValue get does.

use serde_json::Value;

/// Merge `later` over `earlier`.
pub fn merge(earlier: Option<Value>, later: Value) -> Value {
    let Some(earlier) = earlier else {
        return later;
    };
    if later.is_null() {
        return later;
    }
    match (earlier, later) {
        (Value::Object(mut a), Value::Object(b)) => {
            for (key, later_value) in b {
                let merged = match a.remove(&key) {
                    Some(earlier_value) => merge(Some(earlier_value), later_value),
                    None => later_value,
                };
                a.insert(key, merged);
            }
            Value::Object(a)
        }
        (Value::Array(mut a), Value::Array(b)) => {
            a.extend(b);
            Value::Array(a)
        }
        (_, later) => later,
    }
}

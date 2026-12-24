//! The runtime value: what an expression evaluates to
//! before it is converted to JSON.
//!
//! CEL values are typed, and equality is type strict: the
//! integer 1, the unsigned 1, and the double 1.0 are three
//! different values that do not compare equal, as in CEL.
//! Maps keep their entries in construction order as a list
//! of key/value pairs, because CEL map keys are not only
//! strings (a result map with a non-string key is refused
//! later, at JSON conversion, with the original's wording).

/// A CEL value in the subset this crate evaluates.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Double(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
}

impl Value {
    /// CEL equality: same type, same contents. Doubles
    /// compare by value with the CEL rule that NaN is not
    /// equal to anything, including itself; Rust `f64`
    /// equality already behaves that way.
    pub fn cel_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Uint(a), Value::Uint(b)) => a == b,
            (Value::Double(a), Value::Double(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bytes(a), Value::Bytes(b)) => a == b,
            (Value::List(a), Value::List(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.cel_eq(y))
            }
            (Value::Map(a), Value::Map(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(k, v)| match map_get(b, k) {
                        Some(other) => v.cel_eq(other),
                        None => false,
                    })
            }
            _ => false,
        }
    }

    /// A short type name for error messages.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Uint(_) => "uint",
            Value::Double(_) => "double",
            Value::Str(_) => "string",
            Value::Bytes(_) => "bytes",
            Value::List(_) => "list",
            Value::Map(_) => "map",
        }
    }
}

/// Look a key up in a map value's entries by CEL equality.
pub fn map_get<'a>(entries: &'a [(Value, Value)], key: &Value) -> Option<&'a Value> {
    entries.iter().find(|(k, _)| k.cel_eq(key)).map(|(_, v)| v)
}

//! Small shared helpers for moving strings across the JNI seam.
//!
//! Inbound `JString`s become owned Rust `String`s (empty on null
//! or on any JNI error: a bad string must never take the app
//! down). Outbound strings go through `new_string`; the values
//! handed back are JSON built from catalog data, URLs, and error
//! text, all plain UTF-8 the modified-UTF-8 conversion handles.

use jni::objects::{JObject, JString};
use jni::JNIEnv;

/// Read a Java string into a Rust `String`. Null or unreadable
/// gives "".
pub fn jstring_to_string(env: &mut JNIEnv, value: &JString) -> String {
    if value.as_raw().is_null() {
        return String::new();
    }
    match env.get_string(value) {
        Ok(java_str) => String::from(java_str),
        Err(_) => String::new(),
    }
}

/// Build a Java string from Rust text. On the (practically
/// impossible) failure of `new_string`, fall back to an empty
/// Java string so the caller still returns a valid reference.
pub fn string_to_jstring<'a>(env: &mut JNIEnv<'a>, text: &str) -> JString<'a> {
    match env.new_string(text) {
        Ok(s) => s,
        Err(_) => JString::from(JObject::null()),
    }
}

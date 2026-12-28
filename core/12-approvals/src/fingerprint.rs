//! The payload fingerprint: a stable hash of a tool call's
//! tool name plus its arguments, and the recipient the call
//! is aimed at. Standing answers are scoped by this pair: a
//! changed payload or a changed recipient produces a
//! different pair, does not match, and the caller asks again.
//!
//! The hash is FNV-1a 64 over the canonicalized JSON (object
//! keys sorted recursively). It is a change detector, not a
//! security boundary: it only needs to be stable and to
//! notice edits, never to resist an attacker.

use serde_json::Value;

/// The argument keys that name where a call is going, in the
/// order they are checked. The first present non-empty string
/// wins.
const RECIPIENT_KEYS: [&str; 7] = [
    "to",
    "address",
    "recipient",
    "package",
    "app",
    "url",
    "target",
];

/// Fingerprint one tool call. Returns the hash and the
/// recipient. The recipient is the first present non-empty
/// string among the recipient keys; when that value looks
/// like a URL (it contains "://"), the recipient is its host
/// part only. Empty string when no key names a recipient.
pub fn payload_fingerprint(tool: &str, arguments: &Value) -> (String, String) {
    let mut canonical = String::new();
    write_canonical(arguments, &mut canonical);
    let mut input = String::with_capacity(tool.len() + 1 + canonical.len());
    input.push_str(tool);
    input.push('\n');
    input.push_str(&canonical);
    (fnv1a_64_hex(input.as_bytes()), recipient_of(arguments))
}

/// Write a JSON value with object keys sorted recursively,
/// so key order in the source never changes the output.
fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*key).clone()).to_string());
                out.push(':');
                write_canonical(&map[*key], out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// FNV-1a 64, rendered as 16 hex digits. Stable across runs
/// and platforms by construction.
fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The recipient named by the arguments, per the rules on
/// `payload_fingerprint`.
fn recipient_of(arguments: &Value) -> String {
    for key in RECIPIENT_KEYS {
        let Some(text) = arguments.get(key).and_then(Value::as_str) else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if let Some((_, rest)) = text.split_once("://") {
            let host = rest.split(['/', ':', '?', '#']).next().unwrap_or("").trim();
            if !host.is_empty() {
                return host.to_owned();
            }
        }
        return text.to_owned();
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn same_input_same_hash() {
        let args = json!({"to": "mom@example.com", "body": "hi"});
        let (a, _) = payload_fingerprint("send_message", &args);
        let (b, _) = payload_fingerprint("send_message", &args);
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
    }

    #[test]
    fn key_order_does_not_change_the_hash() {
        let one = json!({"a": 1, "b": {"x": true, "y": [1, 2]}, "c": "s"});
        let two = json!({"c": "s", "b": {"y": [1, 2], "x": true}, "a": 1});
        let (a, _) = payload_fingerprint("tool", &one);
        let (b, _) = payload_fingerprint("tool", &two);
        assert_eq!(a, b);
    }

    #[test]
    fn changed_payload_or_tool_changes_the_hash() {
        let base = json!({"to": "a@example.com", "body": "hi"});
        let edited = json!({"to": "a@example.com", "body": "hello"});
        let (a, _) = payload_fingerprint("send", &base);
        let (b, _) = payload_fingerprint("send", &edited);
        assert_ne!(a, b);
        let (c, _) = payload_fingerprint("send_other", &base);
        assert_ne!(a, c);
    }

    #[test]
    fn recipient_is_the_first_present_key() {
        let (_, r) = payload_fingerprint("t", &json!({"address": "x", "to": "first"}));
        assert_eq!(r, "first");
        let (_, r) = payload_fingerprint("t", &json!({"to": "  ", "target": "second"}));
        assert_eq!(r, "second");
        let (_, r) = payload_fingerprint("t", &json!({"body": "none"}));
        assert_eq!(r, "");
    }

    #[test]
    fn url_recipient_is_the_host_only() {
        let (_, r) = payload_fingerprint(
            "fetch",
            &json!({"url": "https://example.com:8443/a/path?q=1"}),
        );
        assert_eq!(r, "example.com");
    }

    #[test]
    fn changed_recipient_changes_the_recipient_half() {
        let (_, a) = payload_fingerprint("send", &json!({"to": "a@example.com"}));
        let (_, b) = payload_fingerprint("send", &json!({"to": "b@example.com"}));
        assert_ne!(a, b);
    }
}

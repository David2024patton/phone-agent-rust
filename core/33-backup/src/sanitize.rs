//! The credential exclusion: what never enters a backup.
//!
//! A field is credential material when its name says so.
//! The name is split into words (snake_case, kebab-case,
//! and camelCase all split), and the word rules below
//! decide. The rules are tuned against the real settings
//! document: `pulse_key` and a provider `api_key` are
//! credential material; `max_tokens`, `github_token_url`
//! (an endpoint), a `token_estimate`, and a
//! `key_record` id (a vault record name, not a key) are
//! not.
//!
//! Export strips credential fields recursively and counts
//! them, then the package builder scans the finished
//! document and refuses the export whole if any
//! credential-shaped field survived (the Telegram lane
//! rule: a save export refuses a document carrying a token
//! field). Restore strips the same fields from an incoming
//! package and counts them as skipped, so a foreign
//! package can never plant credentials and a restore never
//! silently invents them: slots a backup does not fill
//! stay exactly as the phone already has them, because the
//! settings document is merged over the phone's own
//! defaults and live values by the caller, never over
//! invented secrets.

use serde_json::Value;

/// Words that mark a field as credential material on their
/// own.
const MARKER_WORDS: &[&str] = &[
    "password",
    "passphrase",
    "secret",
    "credential",
    "credentials",
    "keystore",
    "pairing",
    "authorization",
    "cookie",
    "cookies",
];

/// Words that make a `token` word read as plumbing, not a
/// credential: an endpoint, a file path, an estimate, a
/// requirement flag.
const TOKEN_PLUMBING_WORDS: &[&str] = &["url", "endpoint", "file", "estimate", "requires"];

/// Split a field name into lowercase words.
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in name.chars() {
        if ch == '_' || ch == '-' || ch == ' ' || ch == '.' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
        } else if ch.is_ascii_uppercase() {
            if prev_lower && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(ch.to_ascii_lowercase());
            prev_lower = false;
        } else {
            cur.push(ch.to_ascii_lowercase());
            prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Whether a field name marks credential material.
pub fn is_credential_field(name: &str) -> bool {
    let w = words(name);
    if w.iter().any(|word| MARKER_WORDS.contains(&word.as_str())) {
        return true;
    }
    // api_key, apiKey, groq_key, pulse_key: a trailing
    // singular "key" names a key value. Plural "keys" in
    // caps and counts (max_keys_per_section) does not.
    if w.last().map(String::as_str) == Some("key") {
        return true;
    }
    // One fused word: apikey, keypool, privatekey.
    if w.len() == 1 {
        let fused = w[0].as_str();
        if fused == "apikey" || fused == "keypool" || fused == "privatekey" {
            return true;
        }
    }
    // key_pool and key pool shapes.
    if w.windows(2)
        .any(|pair| pair[0] == "key" && pair[1] == "pool")
    {
        return true;
    }
    // A singular token word, unless the name is plumbing
    // (an endpoint, a file, an estimate, a flag).
    if w.iter().any(|word| word == "token")
        && !w
            .iter()
            .any(|word| TOKEN_PLUMBING_WORDS.contains(&word.as_str()))
    {
        return true;
    }
    false
}

/// Strip credential fields from `value` recursively,
/// returning how many fields were removed. Objects lose
/// the field; arrays keep their shape with each element
/// stripped.
pub fn strip_credentials(value: &mut Value) -> usize {
    match value {
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            let mut removed = 0;
            for key in keys {
                if is_credential_field(&key) {
                    map.remove(&key);
                    removed += 1;
                } else if let Some(inner) = map.get_mut(&key) {
                    removed += strip_credentials(inner);
                }
            }
            removed
        }
        Value::Array(items) => items.iter_mut().map(strip_credentials).sum(),
        _ => 0,
    }
}

/// Count credential fields anywhere in `value` without
/// changing it. The export scan runs this over the
/// finished package: a nonzero count refuses the export.
pub fn count_credential_fields(value: &Value) -> usize {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, inner)| {
                if is_credential_field(key) {
                    1
                } else {
                    count_credential_fields(inner)
                }
            })
            .sum(),
        Value::Array(items) => items.iter().map(count_credential_fields).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn credential_names_are_caught() {
        for name in [
            "api_key",
            "apiKey",
            "apikey",
            "groq_key",
            "pulse_key",
            "bot_token",
            "access_token",
            "refreshToken",
            "key_pool",
            "keyPool",
            "keystore_path",
            "pairing_code",
            "client_secret",
            "password",
            "authorization",
            "session_cookie",
            "private_key",
            "credentials",
        ] {
            assert!(is_credential_field(name), "{name} should be credential");
        }
    }

    #[test]
    fn plumbing_names_are_kept() {
        for name in [
            "max_tokens",
            "total_input_tokens",
            "github_token_url",
            "github_family_token_estimate",
            "github_workspace_api_requires_token",
            "github_provision_token_file_rel",
            "web_search_key_record",
            "custom_sections_max_keys_per_section",
            "title",
            "messages",
            "backup_max_chats",
        ] {
            assert!(!is_credential_field(name), "{name} should be kept");
        }
    }

    #[test]
    fn strip_removes_nested_credentials_and_counts() {
        let mut doc = json!({
            "theme": "dark",
            "providers": [{"id": "p1", "api_key": "sk-live", "model": "m"}],
            "nested": {"refresh_token": "abc", "keep": 3}
        });
        let removed = strip_credentials(&mut doc);
        assert_eq!(removed, 2);
        assert_eq!(count_credential_fields(&doc), 0);
        assert_eq!(doc["providers"][0]["model"], "m");
        assert_eq!(doc["nested"]["keep"], 3);
        // The secret values are gone from the text as well.
        let text = doc.to_string();
        assert!(!text.contains("sk-live"));
        assert!(!text.contains("abc"));
    }
}

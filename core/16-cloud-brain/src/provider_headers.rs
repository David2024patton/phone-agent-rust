//! Custom provider headers (KG9): one policy for the editor,
//! the KeyVault storage, and every provider transport, ported
//! one for one from the original's `ProviderHeaders.kt`.
//!
//! A header value can carry a credential, so the value is a
//! secret in this app: it lives only in the KeyVault, it is
//! never printed (the `Debug` impl shows name and enabled
//! only, like the original's `toString`), never logged, and
//! never rides a telemetry pulse. Custom headers are never
//! forwarded through a redirect: when a provider carries any
//! enabled custom header, the shell opens its connections
//! with redirects off (see `ProviderNetwork` in the shell,
//! and [`any_enabled`]).
//!
//! The caps are named settings in pa-config
//! (`provider_headers_max`, `provider_header_name_max_chars`,
//! `provider_header_value_max_chars`); the error strings are
//! the original's, word for word.

use pa_config::Settings;
use serde::{Deserialize, Serialize};

/// One custom header on one provider. `value` is secret:
/// see the module comment. The hand-written `Debug` impl
/// is the guard that keeps it out of every log line.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderHeader {
    /// The header name, as the user typed it (trimmed at
    /// validation time by [`normalized`]).
    pub name: String,
    /// The header value. Secret: never printed or logged.
    pub value: String,
    /// Whether this header rides requests. Defaults to true,
    /// the original's default, so a stored row written before
    /// the flag existed still means enabled.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

impl std::fmt::Debug for ProviderHeader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The original's toString shape: name and enabled
        // only. The value is a possible credential and is
        // never rendered.
        write!(
            f,
            "ProviderHeader(name={}, enabled={})",
            self.name, self.enabled
        )
    }
}

/// Header names the app itself manages. A custom header may
/// not take one of these over: authentication and connection
/// headers are managed by the app, in the original's words.
/// Compared lowercased.
const MANAGED: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "x-api-key",
    "x-goog-api-key",
    "host",
    "content-type",
    "content-length",
    "connection",
    "transfer-encoding",
    "upgrade",
    "trailer",
];

/// The RFC token rule the original checks a header name
/// against: letters, digits, and `!#$%&'*+-.^_`|~-`.
fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c))
}

/// The first problem with this header list, in the
/// original's words, or `None` when the list is clean. The
/// check order is the original's: count, then per header the
/// name shape, the managed set, uniqueness, and the value
/// shape.
pub fn headers_error(headers: &[ProviderHeader], s: &Settings) -> Option<String> {
    if headers.len() as u64 > s.provider_headers_max {
        return Some(format!(
            "Use at most {} custom headers.",
            s.provider_headers_max
        ));
    }
    let mut names: Vec<String> = Vec::new();
    for header in headers {
        let name = header.name.trim();
        if name.is_empty()
            || name.chars().count() as u64 > s.provider_header_name_max_chars
            || !is_token(name)
        {
            return Some("Enter a valid header name.".to_string());
        }
        let lower = name.to_lowercase();
        if MANAGED.contains(&lower.as_str()) {
            return Some(
                "Authentication and connection headers are managed by the app.".to_string(),
            );
        }
        if names.contains(&lower) {
            return Some("Each header name must be unique.".to_string());
        }
        names.push(lower);
        if header.value.chars().count() as u64 > s.provider_header_value_max_chars
            || header
                .value
                .chars()
                .any(|c| c != '\t' && !(' '..='~').contains(&c))
        {
            return Some(format!(
                "Header values must be a single line of HTTP text (up to {} characters).",
                s.provider_header_value_max_chars
            ));
        }
    }
    None
}

/// The list with names trimmed, or the validation error.
/// Saving and applying both go through here, so what is
/// stored is always what was checked.
pub fn normalized(headers: &[ProviderHeader], s: &Settings) -> Result<Vec<ProviderHeader>, String> {
    if let Some(e) = headers_error(headers, s) {
        return Err(e);
    }
    Ok(headers
        .iter()
        .map(|h| ProviderHeader {
            name: h.name.trim().to_string(),
            value: h.value.clone(),
            enabled: h.enabled,
        })
        .collect())
}

/// Whether custom headers may be edited for, and applied
/// to, this provider. The original's rule: not the built-in
/// pooled provider, and not a local provider. (The
/// original's ChatGPT exclusion has no counterpart here:
/// there is no ChatGPT provider in this app.)
pub fn editable(preset_id: &str, base_url: &str) -> bool {
    preset_id != crate::harness_pool::HARNESS_PRESET_ID && !base_url.starts_with("local://")
}

/// True when at least one header is enabled. The shell
/// turns redirects off for such a provider, so a custom
/// header (which can carry a credential) never rides a
/// redirect to another door.
pub fn any_enabled(headers: &[ProviderHeader]) -> bool {
    headers.iter().any(|h| h.enabled)
}

/// Parse a stored header list from its KeyVault JSON. A
/// body that does not parse yields an empty list, never a
/// panic: a corrupt stored value must not wedge the
/// provider, and the editor re-validates before any save.
pub fn headers_from_json(text: &str) -> Vec<ProviderHeader> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Serialize a header list for the KeyVault. The output is
/// secret-bearing (it holds the values) and must only ever
/// go to the vault, never to a log or a pulse.
pub fn headers_to_json(headers: &[ProviderHeader]) -> String {
    serde_json::to_string(headers).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> Settings {
        Settings::default()
    }

    fn h(name: &str, value: &str) -> ProviderHeader {
        ProviderHeader {
            name: name.to_string(),
            value: value.to_string(),
            enabled: true,
        }
    }

    #[test]
    fn clean_list_passes_and_trims() {
        let list = vec![h("  X-Team  ", "alpha"), h("X-Trace", "1")];
        assert_eq!(headers_error(&list, &s()), None);
        let clean = normalized(&list, &s()).unwrap();
        assert_eq!(clean[0].name, "X-Team");
    }

    #[test]
    fn count_cap_uses_the_named_setting() {
        let list: Vec<ProviderHeader> = (0..21).map(|i| h(&format!("X-H{i}"), "v")).collect();
        assert_eq!(
            headers_error(&list, &s()).as_deref(),
            Some("Use at most 20 custom headers.")
        );
    }

    #[test]
    fn bad_names_refused() {
        for name in ["", "  ", "Bad Name", "X:Y", "é"] {
            assert_eq!(
                headers_error(&[h(name, "v")], &s()).as_deref(),
                Some("Enter a valid header name."),
                "name {name:?}"
            );
        }
    }

    #[test]
    fn managed_names_refused_case_insensitive() {
        for name in ["Authorization", "HOST", "x-api-key", "Content-Type"] {
            assert_eq!(
                headers_error(&[h(name, "v")], &s()).as_deref(),
                Some("Authentication and connection headers are managed by the app."),
                "name {name}"
            );
        }
    }

    #[test]
    fn duplicate_names_refused_case_insensitive() {
        let list = vec![h("X-A", "1"), h("x-a", "2")];
        assert_eq!(
            headers_error(&list, &s()).as_deref(),
            Some("Each header name must be unique.")
        );
    }

    #[test]
    fn bad_values_refused() {
        for value in ["a\nb", "a\rb", "café", "\u{1}"] {
            assert_eq!(
                headers_error(&[h("X-A", value)], &s()).as_deref(),
                Some("Header values must be a single line of HTTP text (up to 8192 characters)."),
                "value {value:?}"
            );
        }
        // Tab and the full printable range are fine.
        assert_eq!(headers_error(&[h("X-A", "a\tb ~")], &s()), None);
        // One past the cap is refused.
        let long = "x".repeat(8193);
        assert!(headers_error(&[h("X-A", &long)], &s()).is_some());
    }

    #[test]
    fn debug_never_shows_the_value() {
        let rendered = format!("{:?}", h("X-Secret", "hunter2-value"));
        assert!(rendered.contains("X-Secret"));
        assert!(!rendered.contains("hunter2-value"));
    }

    #[test]
    fn editable_rule_matches_the_original() {
        assert!(editable("custom", "https://door.example/v1"));
        assert!(!editable("harness", "https://opencode.ai/zen/v1"));
        assert!(!editable("custom", "local://model.gguf"));
    }

    #[test]
    fn json_round_trip_and_bad_json_is_empty() {
        let list = vec![
            h("X-A", "1"),
            ProviderHeader {
                name: "X-B".into(),
                value: "2".into(),
                enabled: false,
            },
        ];
        let back = headers_from_json(&headers_to_json(&list));
        assert_eq!(back, list);
        assert!(headers_from_json("not json").is_empty());
        // A row with no enabled field reads as enabled.
        let back = headers_from_json(r#"[{"name":"X-A","value":"1"}]"#);
        assert!(back[0].enabled);
    }

    #[test]
    fn any_enabled_tracks_the_flags() {
        assert!(!any_enabled(&[]));
        assert!(!any_enabled(&[ProviderHeader {
            name: "X-A".into(),
            value: "1".into(),
            enabled: false,
        }]));
        assert!(any_enabled(&[h("X-A", "1")]));
    }
}

//! The personal access token fallback road (0.36.46,
//! NG30): the original's second sign-in door beside the
//! device flow, for a user who already holds a token or
//! whose build has no client id.
//!
//! This file owns the two decisions that can be made
//! without a socket: whether a pasted token is shaped
//! like a token at all, and what a validation reply
//! means. The caller owns the HTTP call and the storage;
//! a token that validates goes to the KeyVault only.
//! The token value never reaches a diagnostic, an error,
//! or any string built for logging: every failure here
//! is a plain-words sentence with no token content in it.

use crate::http::Http;

/// The plain-words refusal for an empty or whitespace
/// bearing paste, the original's wording. Named so the
/// shell and the tests share one sentence.
pub const PAT_FORMAT_REFUSAL: &str = "Paste the complete personal access token.";

/// The result of validating a pasted token against the
/// API: who the token belongs to. Carries no token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatIdentity {
    /// The account login the token belongs to.
    pub login: String,
}

/// Check the pasted shape, the original's rule: after
/// trimming the ends, the token must be non-empty and
/// hold no whitespace anywhere. Returns the cleaned
/// token, or the plain refusal sentence.
pub fn clean_pat(raw: &str) -> Result<String, String> {
    let clean = raw.trim();
    if clean.is_empty() || clean.chars().any(char::is_whitespace) {
        return Err(PAT_FORMAT_REFUSAL.to_string());
    }
    Ok(clean.to_string())
}

/// Validate a pasted token through the `Http` seam:
/// clean the shape, then ask the API who the token
/// belongs to (`GET /user`, the health check's own
/// call). A token the API cannot name an owner for is
/// refused in plain words and nothing is stored; the
/// caller stores only on `Ok`.
pub fn validate_pat(http: &dyn Http, api_base: &str, raw: &str) -> Result<PatIdentity, String> {
    let token = clean_pat(raw)?;
    let url = format!("{}/user", api_base.trim_end_matches('/'));
    let body = http
        .get(&url, Some(&token))
        .map_err(|err| crate::errors::plain_http_error(&err))?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| "GitHub sent a reply that could not be read.".to_string())?;
    match value.get("login").and_then(serde_json::Value::as_str) {
        Some(login) if !login.is_empty() => Ok(PatIdentity {
            login: login.to_string(),
        }),
        _ => Err("GitHub's reply did not say who this token belongs to.".to_string()),
    }
}

//! The signed-in health check: the profile query against
//! the meta service.
//!
//! A connector that cannot prove who it is signed in as is
//! not healthy, so the check is one GraphQL call and one
//! parsed canonical name.

use serde_json::Value;

use crate::contract::HealthReport;
use crate::graphql::{post_query, PROFILE_QUERY};
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Who a SourceHut token belongs to, from the profile query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The canonical name, in the shape "~name".
    pub canonical_name: String,
    /// The numeric account id.
    pub id: u64,
}

/// Ask SourceHut who `token` belongs to.
///
/// Every failure comes back as a plain-words message.
pub fn fetch_identity(http: &dyn Http, meta_url: &str, token: &str) -> Result<Identity, String> {
    if token.trim().is_empty() {
        return Err(NOT_CONNECTED_TEXT.to_string());
    }
    let data = post_query(http, meta_url, token, PROFILE_QUERY)?;
    let me = data.get("me");
    let canonical_name = me
        .and_then(|me| me.get("canonicalName"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let id = me
        .and_then(|me| me.get("id"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if canonical_name.is_empty() {
        return Err("SourceHut's reply did not say who is signed in.".to_string());
    }
    Ok(Identity {
        canonical_name: canonical_name.to_string(),
        id,
    })
}

/// Check the sign-in by asking SourceHut who the token
/// belongs to.
pub fn check_health(http: &dyn Http, meta_url: &str, token: &str) -> HealthReport {
    match fetch_identity(http, meta_url, token) {
        Ok(identity) => HealthReport {
            ok: true,
            detail: format!("Signed in to SourceHut as {}.", identity.canonical_name),
        },
        Err(detail) => HealthReport { ok: false, detail },
    }
}

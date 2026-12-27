//! The signed-in health check: `GET /user` on the instance.
//!
//! A connector that cannot prove who it is signed in as is
//! not healthy, so the check is one call and one parsed
//! login. The same check validates both doors in: an OAuth
//! token from the PKCE flow and a pasted personal token are
//! both sent as a bearer token, which Forgejo, Gitea, and
//! Codeberg all accept for API calls.

use serde_json::Value;

use crate::contract::{api_base, HealthReport};
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Check the sign-in by asking the instance who the token
/// belongs to. `instance_url` is the instance address, for
/// example "https://forgejo.example.invalid".
pub fn check_health(http: &dyn Http, instance_url: &str, token: &str) -> HealthReport {
    if token.trim().is_empty() {
        return HealthReport {
            ok: false,
            detail: NOT_CONNECTED_TEXT.to_string(),
        };
    }
    let url = format!("{}/user", api_base(instance_url));
    let body = match http.get(&url, Some(token)) {
        Ok(body) => body,
        Err(err) => {
            return HealthReport {
                ok: false,
                detail: plain_http_error(&err),
            };
        }
    };
    let value: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return HealthReport {
                ok: false,
                detail: "The instance sent a reply that could not be read.".to_string(),
            };
        }
    };
    match value.get("login").and_then(Value::as_str) {
        Some(login) => HealthReport {
            ok: true,
            detail: format!("Signed in as {login}."),
        },
        None => HealthReport {
            ok: false,
            detail: "The instance's reply did not say who is signed in.".to_string(),
        },
    }
}

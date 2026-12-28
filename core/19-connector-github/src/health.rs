//! The signed-in health check: `GET /user`.
//!
//! A connector that cannot prove who it is signed in as is
//! not healthy, so the check is one call and one parsed login.

use serde_json::Value;

use crate::contract::HealthReport;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Check the sign-in by asking GitHub who the token belongs to.
pub fn check_health(http: &dyn Http, api_base: &str, token: &str) -> HealthReport {
    if token.trim().is_empty() {
        return HealthReport {
            ok: false,
            detail: NOT_CONNECTED_TEXT.to_string(),
        };
    }
    let url = format!("{}/user", api_base.trim_end_matches('/'));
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
                detail: "GitHub sent a reply that could not be read.".to_string(),
            };
        }
    };
    match value.get("login").and_then(Value::as_str) {
        Some(login) => HealthReport {
            ok: true,
            detail: format!("Signed in to GitHub as {login}."),
        },
        None => HealthReport {
            ok: false,
            detail: "GitHub's reply did not say who is signed in.".to_string(),
        },
    }
}

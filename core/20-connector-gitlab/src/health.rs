//! The signed-in health check: `GET /user` on the API base.
//!
//! A connector that cannot prove who it is signed in as is
//! not healthy, so the check is one call and one parsed login.
//! GitLab names that field `username` on the user record,
//! where GitHub names it `login`.

use serde_json::Value;

use crate::contract::HealthReport;
use crate::device_flow::api_base;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Check the sign-in by asking GitLab who the token belongs to.
///
/// `base_url` is the GitLab instance base, for example
/// "https://gitlab.com". The API base is built from it.
pub fn check_health(http: &dyn Http, base_url: &str, token: &str) -> HealthReport {
    if token.trim().is_empty() {
        return HealthReport {
            ok: false,
            detail: NOT_CONNECTED_TEXT.to_string(),
        };
    }
    let url = format!("{}/user", api_base(base_url));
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
                detail: "GitLab sent a reply that could not be read.".to_string(),
            };
        }
    };
    match value.get("username").and_then(Value::as_str) {
        Some(username) => HealthReport {
            ok: true,
            detail: format!("Signed in to GitLab as {username}."),
        },
        None => HealthReport {
            ok: false,
            detail: "GitLab's reply did not say who is signed in.".to_string(),
        },
    }
}

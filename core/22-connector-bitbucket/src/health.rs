//! The signed-in health check: `GET /user`.
//!
//! A connector that cannot prove who it is signed in as is
//! not healthy, so the check is one call and one parsed
//! display name. The call uses HTTP Basic with the account
//! email and the API token.

use serde_json::Value;

use crate::contract::HealthReport;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Check the sign-in by asking Bitbucket who the token
/// belongs to. The reply carries `display_name` and
/// `account_id`; the display name is what the report names.
pub fn check_health(http: &dyn Http, api_base: &str, email: &str, token: &str) -> HealthReport {
    if email.trim().is_empty() || token.trim().is_empty() {
        return HealthReport {
            ok: false,
            detail: NOT_CONNECTED_TEXT.to_string(),
        };
    }
    let url = format!("{}/user", api_base.trim_end_matches('/'));
    let body = match http.get_basic(&url, email, token) {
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
                detail: "Bitbucket sent a reply that could not be read.".to_string(),
            };
        }
    };
    match value.get("display_name").and_then(Value::as_str) {
        Some(display_name) => HealthReport {
            ok: true,
            detail: format!("Signed in to Bitbucket as {display_name}."),
        },
        None => HealthReport {
            ok: false,
            detail: "Bitbucket's reply did not say who is signed in.".to_string(),
        },
    }
}

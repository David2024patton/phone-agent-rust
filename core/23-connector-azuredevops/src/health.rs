//! The signed-in health check:
//! `GET /_apis/connectionData`.
//!
//! A connector that cannot prove who it is signed in as is
//! not healthy, so the check is one call and one parsed
//! display name: `authenticatedUser.providerDisplayName`.

use serde_json::Value;

use crate::auth::{self, BASIC_USER};
use crate::contract::HealthReport;
use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;

/// Check the sign-in by asking Azure DevOps who the token
/// belongs to. `api_base` is the effective base (base URL
/// plus organization).
pub fn check_health(http: &dyn Http, api_base: &str, pat: &str, api_version: &str) -> HealthReport {
    if !auth::pat_present(pat) {
        return HealthReport {
            ok: false,
            detail: NOT_CONNECTED_TEXT.to_string(),
        };
    }
    let url = format!(
        "{}/_apis/connectionData?api-version={api_version}",
        api_base.trim_end_matches('/')
    );
    let body = match http.get_basic(&url, BASIC_USER, pat) {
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
                detail: "Azure DevOps sent a reply that could not be read.".to_string(),
            };
        }
    };
    let name = value
        .get("authenticatedUser")
        .and_then(|user| user.get("providerDisplayName"))
        .and_then(Value::as_str);
    match name {
        Some(name) => HealthReport {
            ok: true,
            detail: format!("Signed in to Azure DevOps as {name}."),
        },
        None => HealthReport {
            ok: false,
            detail: "Azure DevOps reply did not say who is signed in.".to_string(),
        },
    }
}

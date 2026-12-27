//! Refresh token redemption with rotation (0.36.105,
//! settling the GitLab half of UNREAD item U23): the road
//! the original walks when a stored OAuth access token
//! nears expiry. The stored refresh token is traded at
//! the token endpoint, and the reply's fresh refresh
//! token replaces the stored one, which is the rotation:
//! the old refresh token is never used twice.
//!
//! The pattern mirrors the GitHub crate's refresh module
//! (core/19-connector-github, 0.36.46), shaped for
//! GitLab's reply reader, which accepts the JSON and
//! form-encoded shapes alike, and for GitLab's token
//! endpoint, which the caller builds from the instance
//! base URL (`{base}/oauth/token`) so a self-hosted
//! GitLab refreshes the same way. This file only builds
//! requests, reads replies, and decides when a refresh
//! is due; the caller owns the clock, the HTTP call, and
//! the vault. No token value ever reaches a diagnostic
//! or an error string here.

use crate::http::Http;
use crate::reply::{parse_reply_fields, FailureKind};

/// Grant type sent when trading a refresh token.
pub const REFRESH_TOKEN_GRANT_TYPE: &str = "refresh_token";

/// A parsed token grant from a refresh reply. The
/// caller stores both tokens in the vault, replacing
/// what was there: that replacement is the rotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshGrant {
    /// The fresh token for API calls.
    pub access_token: String,
    /// The fresh refresh token, when GitLab sent one.
    /// When it is absent the stored refresh token stays
    /// the live one; when present it replaces it.
    pub refresh_token: Option<String>,
    /// The scopes that were granted, as one string.
    pub scope: String,
    /// Seconds until the access token expires, when sent.
    pub expires_in: Option<u64>,
    /// Seconds until the refresh token expires, when sent.
    pub refresh_token_expires_in: Option<u64>,
}

/// Build the form fields for one refresh redemption:
/// client id, the refresh grant type, and the stored
/// refresh token. No client secret exists or is sent;
/// the device flow app is a public client.
pub fn build_refresh_request(client_id: &str, refresh_token: &str) -> Vec<(String, String)> {
    vec![
        ("client_id".to_string(), client_id.to_string()),
        (
            "grant_type".to_string(),
            REFRESH_TOKEN_GRANT_TYPE.to_string(),
        ),
        ("refresh_token".to_string(), refresh_token.to_string()),
    ]
}

/// What one refresh redemption decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshOutcome {
    /// The refresh token was redeemed. Store the grant;
    /// its refresh token, when present, replaces the one
    /// that was just spent.
    Done {
        /// The parsed grant.
        grant: RefreshGrant,
    },
    /// The redemption failed. The `kind` says how, in
    /// words and numbers only; the `message` is the
    /// plain-words sentence for the user. Neither field
    /// ever carries body content or a token value.
    Failed {
        /// How the redemption failed.
        kind: FailureKind,
        /// The plain-words sentence for the user.
        message: String,
    },
}

impl RefreshOutcome {
    /// The diagnostic line for a failed redemption: the
    /// kind's own line, never body content. None for a
    /// successful redemption.
    pub fn diagnostic(&self) -> Option<String> {
        match self {
            RefreshOutcome::Failed { kind, .. } => Some(kind.diagnostic()),
            RefreshOutcome::Done { .. } => None,
        }
    }
}

/// Read one refresh reply body and say what it means, in
/// either reply shape (see `crate::reply`).
pub fn parse_refresh_response(body: &str) -> RefreshOutcome {
    let fields = match parse_reply_fields(body) {
        Ok(fields) => fields,
        Err(kind) => {
            return RefreshOutcome::Failed {
                kind,
                message: "GitLab sent a reply that could not be read.".to_string(),
            };
        }
    };
    if let Some(access_token) = fields.text("access_token") {
        return RefreshOutcome::Done {
            grant: RefreshGrant {
                access_token: access_token.to_string(),
                refresh_token: fields.text("refresh_token").map(str::to_string),
                scope: fields.text("scope").unwrap_or("").to_string(),
                expires_in: fields.number("expires_in"),
                refresh_token_expires_in: fields.number("refresh_token_expires_in"),
            },
        };
    }
    match fields.text("error") {
        Some(other) => RefreshOutcome::Failed {
            kind: FailureKind::Forge {
                error_word: other.to_string(),
            },
            message: error_sentence(other),
        },
        None => RefreshOutcome::Failed {
            kind: FailureKind::Incomplete {
                missing_key: "access_token",
            },
            message: "GitLab's reply had neither a token nor a reason.".to_string(),
        },
    }
}

/// Read a refresh straight from the transport result: a
/// transport failure becomes the Transport kind, and a
/// body goes through the reply parser. This is the one
/// call the JNI layer needs.
pub fn refresh_outcome_from(result: Result<&str, &str>) -> RefreshOutcome {
    match result {
        Ok(body) => parse_refresh_response(body),
        Err(_) => RefreshOutcome::Failed {
            kind: FailureKind::Transport,
            message: "GitLab could not be reached.".to_string(),
        },
    }
}

/// Redeem a stored refresh token through the `Http`
/// seam: build the form, post it to the token endpoint,
/// read the reply.
pub fn redeem_refresh(
    http: &dyn Http,
    token_url: &str,
    client_id: &str,
    refresh_token: &str,
) -> RefreshOutcome {
    let fields = build_refresh_request(client_id, refresh_token);
    let result = http.post_form(token_url, &fields);
    refresh_outcome_from(result.as_deref().map_err(|e| e.as_str()))
}

/// Whether a stored OAuth sign-in is due for refresh:
/// an expiry at or inside the skew window from now. A
/// sign-in with no recorded expiry is never due; its
/// token is used until the API refuses it, and the
/// health check says so.
pub fn refresh_due(expires_at_ms: Option<i64>, now_ms: i64, skew_seconds: u64) -> bool {
    match expires_at_ms {
        Some(expiry) => expiry <= now_ms.saturating_add((skew_seconds as i64).saturating_mul(1000)),
        None => false,
    }
}

/// The absolute expiry instant, in milliseconds, for a
/// grant received now with `expires_in` seconds to live.
/// None when the reply carried no lifetime.
pub fn expiry_at_ms(now_ms: i64, expires_in: Option<u64>) -> Option<i64> {
    expires_in.map(|secs| now_ms.saturating_add((secs as i64).saturating_mul(1000)))
}

/// The refresh failure throttle: after a failed attempt,
/// further attempts wait out the throttle window so a
/// dead refresh token is not hammered on every screen
/// open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefreshThrottle {
    /// When the last attempt failed, in milliseconds.
    pub last_failure_ms: Option<i64>,
}

impl RefreshThrottle {
    /// True when an attempt may run now: no failure on
    /// record, or the throttle window has passed.
    pub fn allows(&self, now_ms: i64, throttle_seconds: u64) -> bool {
        match self.last_failure_ms {
            None => true,
            Some(failed_at) => {
                now_ms.saturating_sub(failed_at) >= (throttle_seconds as i64).saturating_mul(1000)
            }
        }
    }

    /// Record a failed attempt at `now_ms`.
    pub fn note_failure(&mut self, now_ms: i64) {
        self.last_failure_ms = Some(now_ms);
    }

    /// A success clears the throttle.
    pub fn note_success(&mut self) {
        self.last_failure_ms = None;
    }
}

/// Turn a GitLab refresh error word into a plain sentence.
fn error_sentence(error: &str) -> String {
    match error {
        "invalid_grant" | "bad_refresh_token" => {
            "The saved GitLab sign-in has expired. Sign in to GitLab again.".to_string()
        }
        "invalid_client" | "incorrect_client_credentials" => {
            "The app's GitLab client settings were not accepted. Check the client id in Settings."
                .to_string()
        }
        "unsupported_grant_type" => {
            "GitLab does not accept this kind of sign-in request.".to_string()
        }
        other => format!("GitLab reported a sign-in problem: {other}."),
    }
}

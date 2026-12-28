//! The OAuth device authorization grant: the sign-in where
//! the user opens a page, types a short code, and approves,
//! while the app polls until GitLab hands over a token.
//! GitLab supports this grant from version 17.1 on.
//!
//! This file only builds requests, builds endpoint URLs, and
//! reads replies. The caller owns the clock, the waiting, and
//! the HTTP calls.
//!
//! One shape difference from the GitHub connector: the caller
//! hands in the instance base URL and this file builds the
//! endpoints from it, `{base}/oauth/authorize_device` and
//! `{base}/oauth/token`, so gitlab.com and a self-hosted
//! GitLab use the same code.

use crate::reply::{parse_reply_fields, FailureKind};

/// Seconds the poll interval grows by when GitLab says the
/// app is polling too fast.
pub const SLOW_DOWN_INCREMENT_SECONDS: u64 = 5;

/// Grant type sent while polling for the device flow token.
pub const DEVICE_FLOW_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// The API base for an instance base URL:
/// `{base}/api/v4`.
pub fn api_base(base_url: &str) -> String {
    format!("{}/api/v4", base_url.trim_end_matches('/'))
}

/// The device code endpoint for an instance base URL:
/// `{base}/oauth/authorize_device`.
pub fn device_code_url(base_url: &str) -> String {
    format!("{}/oauth/authorize_device", base_url.trim_end_matches('/'))
}

/// The token endpoint for an instance base URL:
/// `{base}/oauth/token`.
pub fn token_url(base_url: &str) -> String {
    format!("{}/oauth/token", base_url.trim_end_matches('/'))
}

/// A parsed device code reply from GitLab.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeviceCodeGrant {
    /// The short code the user types on the verification page.
    pub user_code: String,
    /// The page the user opens to type the code.
    pub verification_uri: String,
    /// The long code the app polls with. Never shown to the user.
    pub device_code: String,
    /// Seconds until the code expires.
    pub expires_in: u64,
    /// Seconds GitLab asks the app to wait between polls.
    pub interval: u64,
}

/// Build the form fields for the device code request.
///
/// `scopes` are joined into the single space separated scope
/// string GitLab expects, for example "read_api read_user".
pub fn build_device_code_request(client_id: &str, scopes: &[String]) -> Vec<(String, String)> {
    vec![
        ("client_id".to_string(), client_id.to_string()),
        ("scope".to_string(), scopes.join(" ")),
    ]
}

/// Build the form fields for one poll of the token endpoint.
pub fn build_poll_request(client_id: &str, device_code: &str) -> Vec<(String, String)> {
    vec![
        ("client_id".to_string(), client_id.to_string()),
        ("device_code".to_string(), device_code.to_string()),
        ("grant_type".to_string(), DEVICE_FLOW_GRANT_TYPE.to_string()),
    ]
}

/// A device code reply that did not yield a grant. The
/// `kind` says how it failed, in words and numbers only;
/// the `message` is the plain-words sentence for the
/// user. Neither field ever carries body content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyError {
    /// How the reply failed: transport, unreadable,
    /// forge, or incomplete.
    pub kind: FailureKind,
    /// The plain-words sentence for the user.
    pub message: String,
}

impl ReplyError {
    /// The diagnostic line for this failure: the kind's
    /// own line, never body content.
    pub fn diagnostic(&self) -> String {
        self.kind.diagnostic()
    }
}

impl std::fmt::Display for ReplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ReplyError {}

/// Parse the body of a device code reply, in either
/// shape (JSON or form-encoded; see `crate::reply`).
pub fn parse_device_code_response(body: &str) -> Result<DeviceCodeGrant, ReplyError> {
    let fields = parse_reply_fields(body).map_err(|kind| ReplyError {
        kind,
        message: "GitLab sent a reply that could not be read.".to_string(),
    })?;
    if let Some(error) = fields.text("error") {
        return Err(ReplyError {
            kind: FailureKind::Forge {
                error_word: error.to_string(),
            },
            message: error_sentence(error),
        });
    }
    let text = |key: &'static str| -> Result<String, ReplyError> {
        fields
            .text(key)
            .map(str::to_string)
            .ok_or_else(|| ReplyError {
                kind: FailureKind::Incomplete { missing_key: key },
                message: format!("GitLab's reply did not include the {key}."),
            })
    };
    let number = |key: &'static str| -> Result<u64, ReplyError> {
        fields.number(key).ok_or_else(|| ReplyError {
            kind: FailureKind::Incomplete { missing_key: key },
            message: format!("GitLab's reply did not include the {key}."),
        })
    };
    Ok(DeviceCodeGrant {
        user_code: text("user_code")?,
        verification_uri: text("verification_uri")?,
        device_code: text("device_code")?,
        expires_in: number("expires_in")?,
        interval: number("interval")?,
    })
}

/// Read a device code reply straight from the transport
/// result: a transport failure becomes the Transport
/// kind, and a body goes through the reply parser. This
/// is the one call the JNI layer needs, so the kind of
/// every failure reaches it without it reading bodies.
pub fn device_code_from(result: Result<&str, &str>) -> Result<DeviceCodeGrant, ReplyError> {
    match result {
        Ok(body) => parse_device_code_response(body),
        Err(_) => Err(ReplyError {
            kind: FailureKind::Transport,
            message: "GitLab could not be reached.".to_string(),
        }),
    }
}

/// The poll clock: how long to wait between token polls.
///
/// GitLab names a starting interval and can tell the app to
/// slow down. The interval never drops below the floor the
/// caller sets, so a bad server value cannot make the app
/// poll in a tight loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollClock {
    /// Seconds to wait before the next poll.
    pub interval_seconds: u64,
}

impl PollClock {
    /// Start from the server interval, raised to `floor` when
    /// the server value is lower.
    pub fn new(server_interval: u64, floor: u64) -> Self {
        PollClock {
            interval_seconds: server_interval.max(floor),
        }
    }

    /// GitLab asked for slower polling: add the slow down step.
    pub fn on_slow_down(&mut self) {
        self.interval_seconds += SLOW_DOWN_INCREMENT_SECONDS;
    }
}

/// What one poll of the token endpoint decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollOutcome {
    /// The user has not approved yet. Keep polling.
    Pending,
    /// Polling too fast. Slow the clock down and keep polling.
    SlowDown,
    /// The user approved. The sign-in is complete.
    Done {
        /// The token for API calls.
        access_token: String,
        /// The token that can mint a fresh access token, when sent.
        refresh_token: Option<String>,
        /// The scopes that were granted, as one string.
        scope: String,
        /// Seconds until the access token expires, when
        /// sent. The shell stores the deadline so the
        /// refresh road knows when to redeem.
        expires_in: Option<u64>,
        /// Seconds until the refresh token itself
        /// expires, when sent, on the same terms.
        refresh_token_expires_in: Option<u64>,
    },
    /// The device code expired before the user approved.
    Expired,
    /// The user denied the sign-in.
    Denied,
    /// The poll failed. The `kind` says how, in words and
    /// numbers only, so the caller can log it verbatim and
    /// decide whether to keep polling (transport and
    /// unreadable are worth retrying until the code's own
    /// deadline) or end the sign-in. The `message` is the
    /// plain-words sentence for the user. Neither field
    /// ever carries body content.
    Failed {
        /// How the poll failed.
        kind: FailureKind,
        /// The plain-words sentence for the user.
        message: String,
    },
}

impl PollOutcome {
    /// The failure kind, when this outcome is a failure.
    pub fn failure_kind(&self) -> Option<&FailureKind> {
        match self {
            PollOutcome::Failed { kind, .. } => Some(kind),
            _ => None,
        }
    }

    /// The diagnostic line for a failed poll: the kind's
    /// own line, never body content. None for every other
    /// outcome.
    pub fn diagnostic(&self) -> Option<String> {
        self.failure_kind().map(FailureKind::diagnostic)
    }
}

/// Read one poll reply body and say what it means. The
/// body may be in either shape (JSON or form-encoded;
/// see `crate::reply`).
pub fn parse_poll_response(body: &str) -> PollOutcome {
    let fields = match parse_reply_fields(body) {
        Ok(fields) => fields,
        Err(kind) => {
            return PollOutcome::Failed {
                kind,
                message: "GitLab sent a reply that could not be read.".to_string(),
            };
        }
    };
    if let Some(access_token) = fields.text("access_token") {
        return PollOutcome::Done {
            access_token: access_token.to_string(),
            refresh_token: fields.text("refresh_token").map(str::to_string),
            scope: fields.text("scope").unwrap_or("").to_string(),
            expires_in: fields.number("expires_in"),
            refresh_token_expires_in: fields.number("refresh_token_expires_in"),
        };
    }
    match fields.text("error") {
        Some("authorization_pending") => PollOutcome::Pending,
        Some("slow_down") => PollOutcome::SlowDown,
        Some("expired_token") => PollOutcome::Expired,
        Some("access_denied") => PollOutcome::Denied,
        Some(other) => PollOutcome::Failed {
            kind: FailureKind::Forge {
                error_word: other.to_string(),
            },
            message: error_sentence(other),
        },
        None => PollOutcome::Failed {
            kind: FailureKind::Incomplete {
                missing_key: "access_token",
            },
            message: "GitLab's reply had neither a token nor a reason.".to_string(),
        },
    }
}

/// Read a poll straight from the transport result: a
/// transport failure becomes the Transport kind, and a
/// body goes through the reply parser. This is the one
/// call the JNI layer needs, so the kind of every failure
/// reaches it without it reading bodies.
pub fn poll_outcome_from(result: Result<&str, &str>) -> PollOutcome {
    match result {
        Ok(body) => parse_poll_response(body),
        Err(_) => PollOutcome::Failed {
            kind: FailureKind::Transport,
            message: "GitLab could not be reached.".to_string(),
        },
    }
}

/// Turn a GitLab device flow error word into a plain sentence.
fn error_sentence(error: &str) -> String {
    match error {
        "incorrect_device_code" | "invalid_grant" => {
            "The sign-in code was not accepted, or it has expired. Start the GitLab sign-in again."
                .to_string()
        }
        "incorrect_client_credentials" | "invalid_client" => {
            "The app's GitLab client settings were not accepted. Check the client id in Settings."
                .to_string()
        }
        "unsupported_grant_type" => {
            "GitLab does not accept this kind of sign-in request.".to_string()
        }
        "unauthorized_client" => {
            "Device sign-in is not allowed for this GitLab app. Check the app settings on GitLab."
                .to_string()
        }
        other => format!("GitLab reported a sign-in problem: {other}."),
    }
}

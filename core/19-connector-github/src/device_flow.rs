//! The OAuth device flow: the sign-in where the user opens a
//! page, types a short code, and approves, while the app polls
//! until GitHub hands over a token.
//!
//! This file only builds requests and reads replies. The
//! caller owns the clock, the waiting, and the HTTP calls.

use serde_json::Value;

/// Seconds the poll interval grows by when GitHub says the
/// app is polling too fast.
pub const SLOW_DOWN_INCREMENT_SECONDS: u64 = 5;

/// Grant type sent while polling for the device flow token.
pub const DEVICE_FLOW_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// A parsed device code reply from GitHub.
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
    /// Seconds GitHub asks the app to wait between polls.
    pub interval: u64,
}

/// Build the form fields for the device code request.
///
/// `scopes` are joined into the single space separated scope
/// string GitHub expects, for example "repo read:user".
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

/// Parse the body of a device code reply.
pub fn parse_device_code_response(body: &str) -> Result<DeviceCodeGrant, String> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| "GitHub sent a reply that could not be read.".to_string())?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error_sentence(error));
    }
    let text = |key: &str| -> Result<String, String> {
        value
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("GitHub's reply did not include the {key}."))
    };
    let number = |key: &str| -> Result<u64, String> {
        value
            .get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("GitHub's reply did not include the {key}."))
    };
    Ok(DeviceCodeGrant {
        user_code: text("user_code")?,
        verification_uri: text("verification_uri")?,
        device_code: text("device_code")?,
        expires_in: number("expires_in")?,
        interval: number("interval")?,
    })
}

/// The poll clock: how long to wait between token polls.
///
/// GitHub names a starting interval and can tell the app to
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

    /// GitHub asked for slower polling: add the slow down step.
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
    },
    /// The device code expired before the user approved.
    Expired,
    /// The user denied the sign-in.
    Denied,
    /// The poll failed in a way that ends the sign-in.
    Error(String),
}

/// Read one poll reply body and say what it means.
pub fn parse_poll_response(body: &str) -> PollOutcome {
    let value: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => {
            return PollOutcome::Error("GitHub sent a reply that could not be read.".to_string());
        }
    };
    if let Some(access_token) = value.get("access_token").and_then(Value::as_str) {
        return PollOutcome::Done {
            access_token: access_token.to_string(),
            refresh_token: value
                .get("refresh_token")
                .and_then(Value::as_str)
                .map(str::to_string),
            scope: value
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        };
    }
    match value.get("error").and_then(Value::as_str) {
        Some("authorization_pending") => PollOutcome::Pending,
        Some("slow_down") => PollOutcome::SlowDown,
        Some("expired_token") => PollOutcome::Expired,
        Some("access_denied") => PollOutcome::Denied,
        Some(other) => PollOutcome::Error(error_sentence(other)),
        None => PollOutcome::Error("GitHub's reply had neither a token nor a reason.".to_string()),
    }
}

/// Turn a GitHub device flow error word into a plain sentence.
fn error_sentence(error: &str) -> String {
    match error {
        "incorrect_device_code" => {
            "The sign-in code was not accepted. Start the GitHub sign-in again.".to_string()
        }
        "incorrect_client_credentials" => {
            "The app's GitHub client settings were not accepted. Check the client id in Settings."
                .to_string()
        }
        "unsupported_grant_type" => {
            "GitHub does not accept this kind of sign-in request.".to_string()
        }
        "device_flow_disabled" => {
            "Device sign-in is turned off for this GitHub app. Turn it on in the GitHub app settings."
                .to_string()
        }
        other => format!("GitHub reported a sign-in problem: {other}."),
    }
}

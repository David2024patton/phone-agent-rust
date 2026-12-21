//! The OAuth authorization code flow with PKCE: the
//! sign-in where the user approves in the browser on the
//! instance itself, the browser returns to the app with a
//! short code, and the app trades the code plus its PKCE
//! verifier for a token.
//!
//! This family has no OAuth scopes, so the authorize URL
//! carries no scope parameter. There is nothing to ask for.
//!
//! This file only builds requests and reads replies. The
//! caller owns the browser, the redirect handling, and the
//! HTTP calls, and stores the token in the KeyVault.

use serde_json::Value;

use crate::http::Http;

/// Grant type sent when trading a code for a token.
pub const AUTHORIZATION_CODE_GRANT_TYPE: &str = "authorization_code";
/// Grant type sent when trading a refresh token for a token.
pub const REFRESH_TOKEN_GRANT_TYPE: &str = "refresh_token";

/// A parsed token reply from the instance.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TokenGrant {
    /// The token for API calls.
    pub access_token: String,
    /// The token that can mint a fresh access token, when sent.
    pub refresh_token: Option<String>,
    /// Seconds until the access token expires, when sent.
    pub expires_in: Option<u64>,
    /// The token kind the instance named, usually "bearer".
    pub token_type: Option<String>,
}

/// The token endpoint for an instance address.
pub fn token_url(instance_url: &str) -> String {
    format!(
        "{}/login/oauth/access_token",
        instance_url.trim_end_matches('/')
    )
}

/// Build the page the user opens to approve the sign-in.
///
/// The shape is fixed by the family: client id, redirect
/// address, response type code, and the PKCE challenge with
/// the S256 method. No scope parameter is sent; this family
/// has no scopes.
pub fn build_authorize_url(
    instance_url: &str,
    client_id: &str,
    redirect_uri: &str,
    challenge: &str,
) -> String {
    format!(
        "{}/login/oauth/authorize?client_id={}&redirect_uri={}&response_type=code&code_challenge={}&code_challenge_method=S256",
        instance_url.trim_end_matches('/'),
        percent_encode(client_id),
        percent_encode(redirect_uri),
        percent_encode(challenge),
    )
}

/// Build the form fields for trading a code for a token.
pub fn build_token_exchange_request(
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Vec<(String, String)> {
    vec![
        ("client_id".to_string(), client_id.to_string()),
        (
            "grant_type".to_string(),
            AUTHORIZATION_CODE_GRANT_TYPE.to_string(),
        ),
        ("code".to_string(), code.to_string()),
        ("redirect_uri".to_string(), redirect_uri.to_string()),
        ("code_verifier".to_string(), code_verifier.to_string()),
    ]
}

/// Build the form fields for trading a refresh token for a
/// fresh access token.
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

/// Trade a code for a token through the `Http` seam.
pub fn exchange_code(
    http: &dyn Http,
    instance_url: &str,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<TokenGrant, String> {
    let fields = build_token_exchange_request(client_id, code, redirect_uri, code_verifier);
    let body = http
        .post_form(&token_url(instance_url), &fields)
        .map_err(|err| crate::errors::plain_http_error(&err))?;
    parse_token_response(&body)
}

/// Trade a refresh token for a fresh token through the
/// `Http` seam.
pub fn refresh_tokens(
    http: &dyn Http,
    instance_url: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<TokenGrant, String> {
    let fields = build_refresh_request(client_id, refresh_token);
    let body = http
        .post_form(&token_url(instance_url), &fields)
        .map_err(|err| crate::errors::plain_http_error(&err))?;
    parse_token_response(&body)
}

/// Parse the body of a token reply. Token replies are JSON.
pub fn parse_token_response(body: &str) -> Result<TokenGrant, String> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| "The instance sent a reply that could not be read.".to_string())?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error_sentence(error));
    }
    let access_token = value
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "The instance's reply did not include the access token.".to_string())?;
    Ok(TokenGrant {
        access_token,
        refresh_token: value
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_string),
        expires_in: value.get("expires_in").and_then(Value::as_u64),
        token_type: value
            .get("token_type")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Turn an OAuth error word into a plain sentence.
fn error_sentence(error: &str) -> String {
    match error {
        "invalid_grant" => {
            "The sign-in code was not accepted. It may have expired. Start the sign-in again."
                .to_string()
        }
        "invalid_client" => {
            "The app's client settings were not accepted. Check the client id in Settings."
                .to_string()
        }
        "invalid_request" => {
            "The instance did not accept the sign-in request. Start the sign-in again.".to_string()
        }
        "unsupported_grant_type" => {
            "The instance does not accept this kind of sign-in request.".to_string()
        }
        other => format!("The instance reported a sign-in problem: {other}."),
    }
}

/// Percent-encode a query value: every byte outside the
/// unreserved set (letters, digits, `-`, `.`, `_`, `~`)
/// becomes a `%XX` pair.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

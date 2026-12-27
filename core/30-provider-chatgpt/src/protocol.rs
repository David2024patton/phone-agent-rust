//! The ChatGPT protocol constants and the pure URL and
//! callback rules, copied from the original's
//! ChatGptProtocol. Addresses and labels arrive in a
//! [`Config`] built from the named chatgpt_ settings;
//! nothing about OpenAI is a literal in the logic below
//! beyond the fixed path segments of the protocol
//! itself.

use sha2::{Digest, Sha256};

use crate::store::Registration;

/// The managed provider id prefix. A provider whose id
/// starts with this is a ChatGPT account, never a saved
/// API provider.
pub const PROVIDER_PREFIX: &str = "chatgpt:";

/// The provider type a ChatGPT account config carries:
/// the OpenAI Responses wire.
pub const PROVIDER_TYPE: &str = "OPENAI_RESPONSES";

/// The client id placeholder on a first sign-in: the
/// authorize door dynamically registers the app and the
/// callback returns the issued client id.
pub const DYNAMIC_CLIENT_ID: &str = "dynamic_agent_client";

/// The error code the plan endpoint sends when the
/// subscription usage limit is reached. It maps to a
/// not-retryable failure.
pub const USAGE_LIMIT_CODE: &str = "subscription_sharing_usage_limit_exceeded";

/// The fallback tool namespace, used when the named
/// setting is somehow empty. The setting
/// chatgpt_tool_namespace carries the same word.
pub const NAMESPACE_DEFAULT: &str = "harness";

/// The plan access scope word, as a protocol constant
/// for shape checks (the store's Debug among them). The
/// named setting chatgpt_plan_scope carries the same
/// word and governs the connected rule in logic.
pub const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";

/// Every ChatGPT value that can change, read from the
/// named settings in core/01-config by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// The OAuth issuer, https://auth.openai.com.
    pub issuer: String,
    /// The resource base, https://api.openai.com/v1.
    pub resource: String,
    /// The requested scope string.
    pub scopes: String,
    /// The scope that marks plan access.
    pub plan_scope: String,
    /// The usage page address.
    pub usage_url: String,
    /// The agent name hint on a first sign-in.
    pub agent_name_hint: String,
    /// The tool namespace word.
    pub tool_namespace: String,
    /// The namespace description.
    pub tool_namespace_description: String,
    /// The note stamped on catalog models.
    pub model_note: String,
    /// The note stamped on verified models.
    pub verified_model_note: String,
    /// Refresh skew, in seconds.
    pub refresh_skew_secs: u64,
    /// Longest accepted token lifetime, in seconds.
    pub token_lifetime_max_secs: u64,
    /// ID token nbf leeway, in seconds.
    pub id_token_nbf_leeway_secs: u64,
}

impl Config {
    /// The authorize endpoint, off the issuer.
    pub fn authorize_endpoint(&self) -> String {
        format!("{}/api/accounts/authorize", self.issuer)
    }

    /// The token endpoint, off the issuer.
    pub fn token_endpoint(&self) -> String {
        format!("{}/api/accounts/oauth/token", self.issuer)
    }

    /// The OIDC discovery document address.
    pub fn discovery_endpoint(&self) -> String {
        format!("{}/.well-known/openid-configuration", self.issuer)
    }

    /// The responses endpoint, off the resource.
    pub fn responses_endpoint(&self) -> String {
        format!("{}/responses", self.resource)
    }

    /// The model catalog endpoint, off the resource.
    pub fn models_endpoint(&self) -> String {
        format!("{}/models", self.resource)
    }

    /// The tool namespace, never empty.
    pub fn namespace(&self) -> &str {
        if self.tool_namespace.is_empty() {
            NAMESPACE_DEFAULT
        } else {
            &self.tool_namespace
        }
    }
}

/// True when `id` names a managed ChatGPT provider.
pub fn is_provider(id: &str) -> bool {
    id.starts_with(PROVIDER_PREFIX)
}

/// The managed provider id for one client id.
pub fn provider_id(client_id: &str) -> String {
    format!("{PROVIDER_PREFIX}{client_id}")
}

/// Base64url without padding, the OAuth encoding.
pub fn encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Base64url decode, accepting the unpadded form.
pub fn decode(text: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| "invalid base64url value".to_owned())
}

/// One random OAuth value (state, nonce, or PKCE
/// verifier): 32 bytes from the caller's randomness
/// source, base64url encoded. The caller supplies the
/// bytes so this crate stays free of a platform RNG;
/// app-core fills them from the OS.
pub fn random_token(random_bytes: &[u8; 32]) -> String {
    encode(random_bytes)
}

/// The PKCE S256 challenge for a verifier.
pub fn challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    encode(&digest)
}

/// Constant-time byte equality for the callback state
/// check, matching the original's MessageDigest.isEqual.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Percent-encode one query value.
fn query_escape(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Build the authorize URL, in the original's parameter
/// order. A new account signs in through the dynamic
/// registration door with the agent name hint; a
/// reconnect carries its client id plus the ID token
/// and login hints. Hint values are parameters here and
/// are never logged by this crate.
#[allow(clippy::too_many_arguments)]
pub fn authorize_url(
    config: &Config,
    redirect_uri: &str,
    state: &str,
    nonce: &str,
    verifier: &str,
    host_id: &str,
    account: Option<&Registration>,
    id_token_hint: Option<&str>,
    login_hint: Option<&str>,
) -> String {
    let mut params: Vec<(&str, String)> = vec![
        (
            "client_id",
            account
                .map(|a| a.client_id.clone())
                .unwrap_or_else(|| DYNAMIC_CLIENT_ID.to_owned()),
        ),
        ("ext_agent_host_id", host_id.to_owned()),
        ("response_type", "code".to_owned()),
        ("redirect_uri", redirect_uri.to_owned()),
        ("scope", config.scopes.clone()),
        ("resource", config.resource.clone()),
        ("state", state.to_owned()),
        ("nonce", nonce.to_owned()),
        ("code_challenge_method", "S256".to_owned()),
        ("code_challenge", challenge(verifier)),
    ];
    if account.is_none() {
        params.push(("agent_name_hint", config.agent_name_hint.clone()));
    } else {
        if let Some(hint) = id_token_hint {
            params.push(("id_token_hint", hint.to_owned()));
        }
        if let Some(hint) = login_hint {
            params.push(("login_hint", hint.to_owned()));
        }
    }
    let query = params
        .iter()
        .map(|(k, v)| format!("{}={}", query_escape(k), query_escape(v)))
        .collect::<Vec<_>>()
        .join("&");
    format!("{}?{}", config.authorize_endpoint(), query)
}

/// Parse a URL's query parameters as (name, value)
/// pairs, in order, without percent-decoding beyond
/// the plus and percent forms form encoding uses.
fn query_params(url: &str) -> Vec<(String, String)> {
    let Some(query) = url.split_once('?').map(|(_, q)| q) else {
        return Vec::new();
    };
    let query = query.split('#').next().unwrap_or(query);
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (form_decode(name), form_decode(value))
        })
        .collect()
}

fn form_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn values<'a>(params: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    params
        .iter()
        .filter(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
        .collect()
}

/// Validate a loopback callback URL the way the
/// original's ChatGptProtocol.callback does: exactly
/// one state, compared in constant time; an error
/// parameter refuses with its own wording; exactly one
/// code; at most one client id, which must match the
/// reconnect registration when there is one. Returns
/// (code, client_id). Error text never carries a code
/// or token value.
pub fn callback(
    url: &str,
    expected_state: &str,
    returning_client: Option<&str>,
) -> Result<(String, String), String> {
    let params = query_params(url);
    let states = values(&params, "state");
    if states.len() != 1 || !constant_time_eq(states[0].as_bytes(), expected_state.as_bytes()) {
        return Err("Invalid sign-in response. Please try again.".to_owned());
    }
    if let Some(error) = values(&params, "error").first() {
        return Err(if *error == "access_denied" {
            "ChatGPT sign-in was cancelled or plan access was declined.".to_owned()
        } else {
            "ChatGPT sign-in failed. Please try again.".to_owned()
        });
    }
    let codes = values(&params, "code");
    let clients = values(&params, "client_id");
    if codes.len() != 1 || clients.len() > 1 {
        return Err("Invalid sign-in response.".to_owned());
    }
    let code = codes[0];
    if code.is_empty() {
        return Err("Sign-in did not return a code.".to_owned());
    }
    let client = match clients.first() {
        Some(c) => *c,
        None => returning_client
            .ok_or_else(|| "ChatGPT did not finish registering this app.".to_owned())?,
    };
    if client.is_empty()
        || client == DYNAMIC_CLIENT_ID
        || returning_client.is_some_and(|r| r != client)
    {
        return Err("Sign-in returned a different account registration.".to_owned());
    }
    Ok((code.to_owned(), client.to_owned()))
}

/// The trusted authentication URL rule: HTTPS, the
/// issuer's host, port 443, and no userinfo. Every URL
/// taken from a discovery document passes this before
/// use, which blocks SSRF through a manipulated
/// discovery document.
pub fn trusted_auth_url(config: &Config, url: &str) -> Result<(), String> {
    let issuer_host = config
        .issuer
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split(['/', ':'])
        .next()
        .unwrap_or("")
        .to_owned();
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Unexpected ChatGPT authentication endpoint.".to_owned())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("Unexpected ChatGPT authentication endpoint.".to_owned());
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(0)),
        None => (authority, 443),
    };
    if host != issuer_host || port != 443 {
        return Err("Unexpected ChatGPT authentication endpoint.".to_owned());
    }
    Ok(())
}

/// The user-facing error text for one plan request
/// failure, by error code and HTTP status, word for
/// word the original's requestError.
pub fn request_error(config: &Config, code: Option<&str>, status: Option<u16>) -> String {
    match (code, status) {
        (Some(USAGE_LIMIT_CODE), _) => format!(
            "ChatGPT usage limit reached. Manage usage in ChatGPT settings: {}",
            config.usage_url
        ),
        (_, Some(429)) => {
            "ChatGPT is receiving too many requests. Please try again shortly.".to_owned()
        }
        (Some("subscription_sharing_usage_unavailable"), _)
        | (Some("subscription_sharing_user_unavailable"), _) => {
            "ChatGPT is temporarily unavailable. Please try again shortly.".to_owned()
        }
        (Some("subscription_sharing_unsupported_capability"), _) => {
            "ChatGPT does not support this model or request feature. Choose another model."
                .to_owned()
        }
        (_, Some(401)) => {
            "ChatGPT sign-in expired. Reconnect in Settings > Connected accounts.".to_owned()
        }
        (_, Some(403)) => format!(
            "ChatGPT has not allowed this request. Check plan access and the selected model in ChatGPT settings: {}",
            config.usage_url
        ),
        _ => match status {
            Some(s) => format!(
                "ChatGPT could not complete this request (HTTP {s}). Please try again."
            ),
            None => "ChatGPT could not complete this request. Please try again.".to_owned(),
        },
    }
}

/// The HTTP status an in-stream error code stands for,
/// the original's errorStatus. Error events can arrive
/// inside an HTTP 200 stream; their codes still govern
/// recovery.
pub fn error_status(code: Option<&str>) -> Option<u16> {
    match code {
        Some(USAGE_LIMIT_CODE) => Some(429),
        Some("subscription_sharing_unsupported_capability") => Some(400),
        Some("subscription_sharing_invalid_user") => Some(401),
        Some("subscription_sharing_user_not_eligible")
        | Some("subscription_sharing_route_not_supported")
        | Some("chatpass_v2_scope_not_authorized")
        | Some("chatpass_v2_invalid_authorization_context") => Some(403),
        Some("subscription_sharing_usage_unavailable")
        | Some("subscription_sharing_user_unavailable") => Some(503),
        _ => None,
    }
}

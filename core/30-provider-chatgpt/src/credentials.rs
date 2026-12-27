//! Merging a token response into a registration, the
//! original's credentials rule: token type Bearer, a
//! non-blank access token, an expires_in inside the
//! named lifetime bound, and a verified identity (a new
//! ID token's, or the existing one on a refresh that
//! returned none). A different subject or issuer is
//! refused. Refresh token and scopes are inherited when
//! the response omits them (refresh responses only; a
//! sign-in response must carry its own).

use crate::idtoken::VerifiedIdentity;
use crate::protocol::Config;
use crate::store::Registration;

/// A verified identity, carried under the original's
/// name. Same shape as the ID token validator's output.
pub type Identity = VerifiedIdentity;

/// The identity for a token response that carried no
/// ID token: only a refresh (no nonce) over an already
/// verified registration may proceed this way.
pub fn inherited_identity(
    previous: &Registration,
    nonce: Option<&str>,
) -> Result<Identity, String> {
    if nonce.is_some() || previous.subject.is_none() || previous.issuer.is_none() {
        return Err("ChatGPT did not return a verified identity.".to_owned());
    }
    Ok(Identity {
        issuer: previous.issuer.clone().unwrap_or_default(),
        subject: previous.subject.clone().unwrap_or_default(),
        email: previous.email.clone(),
    })
}

/// Merge one token endpoint response into the previous
/// registration under a verified identity. `is_sign_in`
/// is true for the authorization code exchange (a nonce
/// was in play): there a missing refresh token or scope
/// is not inherited. Error text never carries a token.
pub fn merge_credentials(
    config: &Config,
    previous: &Registration,
    token_response: &serde_json::Value,
    identity: &Identity,
    is_sign_in: bool,
    now_secs: u64,
) -> Result<Registration, String> {
    if let (Some(subject), Some(issuer)) = (&previous.subject, &previous.issuer) {
        if subject != &identity.subject || issuer != &identity.issuer {
            return Err(
                "ChatGPT returned a different account. Add it as a new account.".to_owned(),
            );
        }
    }
    let token_type = token_response
        .get("token_type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !token_type.eq_ignore_ascii_case("Bearer") {
        return Err("Unsupported ChatGPT token type.".to_owned());
    }
    let access = token_response
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "ChatGPT did not return access credentials.".to_owned())?;
    let refresh = token_response
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| {
            if is_sign_in {
                None
            } else {
                previous.refresh_token.clone()
            }
        });
    let lifetime = token_response
        .get("expires_in")
        .and_then(|v| v.as_u64())
        .filter(|n| *n >= 1 && *n <= config.token_lifetime_max_secs)
        .ok_or_else(|| "Invalid ChatGPT token expiry.".to_owned())?;
    let granted: Vec<String> = match token_response.get("scope").and_then(|v| v.as_str()) {
        Some(text) => text.split_whitespace().map(str::to_owned).collect(),
        None => {
            if is_sign_in {
                Vec::new()
            } else {
                previous.scopes.clone()
            }
        }
    };
    let id_token = token_response
        .get("id_token")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .or_else(|| previous.id_token.clone());
    Ok(Registration {
        client_id: previous.client_id.clone(),
        issuer: Some(identity.issuer.clone()),
        subject: Some(identity.subject.clone()),
        email: identity.email.clone(),
        access_token: Some(access.to_owned()),
        refresh_token: refresh,
        id_token,
        expires_at: now_secs + lifetime,
        earliest_refresh_at: token_response
            .get("earliest_refresh_at")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        scopes: granted,
        models: previous.models.clone(),
        verified_models: previous.verified_models.clone(),
    })
}

/// The OAuth error code out of an error reply body:
/// error as a string, or error.code when error is an
/// object. Never the body itself.
pub fn error_code(body: &str) -> Option<String> {
    let root: serde_json::Value = serde_json::from_str(body).ok()?;
    match root.get("error") {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(serde_json::Value::Object(obj)) => {
            obj.get("code").and_then(|v| v.as_str()).map(str::to_owned)
        }
        _ => None,
    }
}

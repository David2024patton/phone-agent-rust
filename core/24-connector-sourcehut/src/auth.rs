//! The one sign-in door: a personal access token.
//!
//! SourceHut has no device flow door in this connector. The
//! user creates a personal access token in the OAuth settings
//! on meta.sr.ht, pastes it into the app, and the app stores
//! it in its own token storage. This file checks the pasted
//! value and finishes the sign-in by asking SourceHut who the
//! token belongs to.
//!
//! The token is never written to a log and never appears in
//! any formatted output from this crate.

use crate::contract::SourcehutConnector;
use crate::health::fetch_identity;
use crate::http::Http;

/// Where the token is created, in plain words for the
/// sign-in screen.
pub const TOKEN_CREATION_PLACE: &str = "the OAuth settings on meta.sr.ht";

/// Check a pasted token and return it trimmed.
///
/// An empty paste is the only local failure; whether the
/// token works is proven by the identity call, not here.
pub fn normalize_token(raw: &str) -> Result<String, String> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(format!(
            "No token was pasted. Create a personal access token in {TOKEN_CREATION_PLACE} and paste it here."
        ));
    }
    Ok(token.to_string())
}

/// Finish a token sign-in: prove the token by fetching the
/// identity it belongs to, then build the signed-in
/// connector. The recorded login is the canonical name and
/// the recorded scopes are empty, because SourceHut personal
/// access tokens carry broad access with no granted scope
/// list.
pub fn complete_token_sign_in(
    http: &dyn Http,
    meta_url: &str,
    raw_token: &str,
) -> Result<SourcehutConnector, String> {
    let token = normalize_token(raw_token)?;
    let identity = fetch_identity(http, meta_url, &token)?;
    Ok(SourcehutConnector::signed_in(
        identity.canonical_name,
        token,
    ))
}

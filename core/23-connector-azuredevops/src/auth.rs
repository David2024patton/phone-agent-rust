//! The personal access token door: the one sign-in this
//! connector builds.
//!
//! The user creates a personal access token (PAT) in Azure
//! DevOps, picks its scopes and its expiry on that page, and
//! pastes the token into the app. The app stores it in the
//! KeyVault and hands it to this crate per call. Calls
//! authenticate with HTTP Basic: the user name is empty and
//! the password is the token, sent as
//! `Basic base64(":" + pat)`.
//!
//! Microsoft also offers a device code flow on the identity
//! side, but whether it works depends on the tenant's
//! conditional access policies, so it is not built here. The
//! case page (docs/connectors/azuredevops.md) names it as
//! policy-dependent.
//!
//! The token never appears in any output or error from this
//! crate. The header builder below is the only place the token
//! is formatted into a string, and its result is a credential:
//! callers pass it to the transport and never log it.

use crate::base64;

/// The Basic user name for PAT calls: always empty.
pub const BASIC_USER: &str = "";

/// Build the `Authorization` header value for a Basic call:
/// `Basic base64(user + ":" + pass)`.
///
/// The returned string is a credential. Hand it to the
/// transport only; never show it, log it, or store it.
pub fn basic_authorization_header(user: &str, pass: &str) -> String {
    let raw = format!("{user}:{pass}");
    format!("Basic {}", base64::encode(raw.as_bytes()))
}

/// Build the header value for a PAT call, which is Basic with
/// an empty user name and the token as the password.
pub fn pat_authorization_header(pat: &str) -> String {
    basic_authorization_header(BASIC_USER, pat)
}

/// True when a token value is present enough to try a call.
pub(crate) fn pat_present(pat: &str) -> bool {
    !pat.trim().is_empty()
}

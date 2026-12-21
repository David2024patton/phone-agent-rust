//! The Bitbucket sign-in shape: a token door, and only a
//! token door.
//!
//! Bitbucket offers two ways in. The OAuth consumer flow is
//! the one this app refuses: completing it inside the app
//! would mean shipping the OAuth consumer secret in the app,
//! and this app does not carry service secrets. A secret that
//! ships in an app is not a secret anymore.
//!
//! So the door is the one that needs no secret in the app. The
//! user creates an API token in their own Atlassian account
//! (Atlassian account settings, the API tokens page) and
//! pastes it into the app together with their account email.
//! The token goes to the KeyVault; the email is plain account
//! data the shell stores as a preference.
//!
//! Bitbucket API calls then authenticate with HTTP Basic:
//! the user name is the account email, the password is the
//! API token, and the header value is
//! `Basic base64(email + ":" + token)`.
//!
//! The pair, and the header value built from it, are secrets
//! in transit. Nothing in this crate writes them into output,
//! a log string, or an error message.

use crate::base64;

/// Build the `Authorization` header value for one Bitbucket
/// call: `Basic base64(email + ":" + token)`.
///
/// The caller hands the result straight to the transport. It
/// must never be formatted into output or an error; it carries
/// the token in a readable form.
pub fn basic_authorization(email: &str, token: &str) -> String {
    let pair = format!("{email}:{token}");
    format!("Basic {}", base64::encode(pair.as_bytes()))
}

//! PKCE helpers (RFC 7636): the proof key for code exchange.
//!
//! The app makes a random code verifier, keeps it private,
//! and sends only its SHA-256 digest as the code challenge
//! when the sign-in starts. When the browser comes back with
//! the code, the app sends the verifier itself, and the
//! instance checks it against the challenge it saw earlier.
//! A stolen code is useless without the verifier.
//!
//! Making the random verifier is the caller's job; it needs
//! a random source this crate does not own. This file checks
//! a verifier's shape and turns it into a challenge.

use sha2::{Digest, Sha256};

use crate::base64::encode_base64url;

/// Shortest verifier RFC 7636 allows.
pub const VERIFIER_MIN_CHARS: usize = 43;
/// Longest verifier RFC 7636 allows.
pub const VERIFIER_MAX_CHARS: usize = 128;

/// True when `verifier` fits RFC 7636: 43 to 128 characters,
/// each one a letter, a digit, or one of `-`, `.`, `_`, `~`.
pub fn is_valid_verifier(verifier: &str) -> bool {
    (VERIFIER_MIN_CHARS..=VERIFIER_MAX_CHARS).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// Build the S256 code challenge for a verifier: the
/// base64url encoding, with no padding, of the SHA-256
/// digest of the verifier's bytes.
pub fn generate_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    encode_base64url(&digest)
}

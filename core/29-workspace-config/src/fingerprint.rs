//! The trust fingerprint: a SHA-256 digest of the exact
//! document text, the same role the original HarnessConfig
//! fingerprint plays (a digest over the trust payload).
//! Any change to the file, even one character, changes
//! the fingerprint, and a changed fingerprint asks for
//! approval again before the document takes effect.

use sha2::{Digest, Sha256};

/// The full lowercase hex fingerprint of `text`.
pub fn fingerprint(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The fingerprint of "no document", matching the
/// original save guard's absent marker.
pub fn absent_fingerprint() -> String {
    fingerprint("absent")
}

/// A short display form: the first 12 hex characters.
/// Enough for a person to compare two prompts by eye;
/// the store always keeps the full digest.
pub fn short(fingerprint: &str) -> String {
    fingerprint.chars().take(12).collect()
}

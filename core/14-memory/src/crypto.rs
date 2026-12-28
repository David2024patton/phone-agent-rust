//! Sealing and opening text, and the text hash used for
//! dedupe and forget matching.
//!
//! Every text-bearing field is sealed with AES-256-GCM: a
//! fresh random 12-byte nonce per seal, stored as
//! nonce || ciphertext in one blob. A blob that does not open
//! under the store key is reported as a wrong key, in plain
//! words, with no text attached.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::error::MemoryError;

/// Nonce length for AES-GCM seals in this crate.
pub const NONCE_LEN: usize = 12;
/// Salt length for export password keys.
pub const SALT_LEN: usize = 16;

/// Seal `text` under `key`, returning nonce || ciphertext.
pub fn seal(key: &[u8; 32], text: &str) -> Result<Vec<u8>, MemoryError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let mut nonce = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce);
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload::from(text.as_bytes()))
        .map_err(|_| MemoryError::CorruptSealed)?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Open a blob sealed by [`seal`]. A blob too short to hold a
/// nonce is corrupt; a blob that fails the GCM check means
/// the key is wrong (or the blob was tampered with, which the
/// caller cannot tell apart and does not need to).
pub fn open(key: &[u8; 32], blob: &[u8]) -> Result<String, MemoryError> {
    if blob.len() < NONCE_LEN {
        return Err(MemoryError::CorruptSealed);
    }
    let (nonce, ct) = blob.split_at(NONCE_LEN);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), Payload::from(ct))
        .map_err(|_| MemoryError::WrongKey)?;
    String::from_utf8(plain).map_err(|_| MemoryError::CorruptSealed)
}

/// The normalized text hash: sha256 hex of the text trimmed,
/// lowercased, with internal whitespace collapsed to single
/// spaces. Two texts that differ only in case or spacing hash
/// the same, which is what import dedupe and forget matching
/// want.
pub fn text_hash(text: &str) -> String {
    let normalized = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let digest = Sha256::digest(normalized.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Derive a 32-byte key from an export password with
/// PBKDF2-HMAC-SHA256.
pub fn derive_export_key(password: &str, salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations, &mut key);
    key
}

/// Random bytes for a salt or nonce.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    rand::thread_rng().fill_bytes(&mut out);
    out
}

/// Seal bytes under an explicit key and nonce, for the export
/// envelope where the nonce travels as its own field.
pub fn seal_with_nonce(
    key: &[u8; 32],
    nonce: &[u8; NONCE_LEN],
    plain: &[u8],
) -> Result<Vec<u8>, MemoryError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher
        .encrypt(Nonce::from_slice(nonce), Payload::from(plain))
        .map_err(|_| MemoryError::ExportPassword)
}

/// Open bytes sealed by [`seal_with_nonce`]. Every failure is
/// the one plain export-password error.
pub fn open_with_nonce(
    key: &[u8; 32],
    nonce: &[u8; NONCE_LEN],
    ct: &[u8],
) -> Result<Vec<u8>, MemoryError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher
        .decrypt(Nonce::from_slice(nonce), Payload::from(ct))
        .map_err(|_| MemoryError::ExportPassword)
}

/// Base64 helpers for the export envelope fields.
pub fn b64_encode(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

/// Base64 decode for the export envelope; any failure is the
/// one plain export-password error, so a malformed file and a
/// wrong password read the same from outside.
pub fn b64_decode(text: &str) -> Result<Vec<u8>, MemoryError> {
    B64.decode(text).map_err(|_| MemoryError::ExportPassword)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> [u8; 32] {
        [7u8; 32]
    }

    #[test]
    fn seal_open_round_trip() {
        let blob = seal(&key(), "David likes black coffee").unwrap();
        // The plaintext never appears in the sealed blob.
        assert!(!blob.windows(6).any(|w| w == b"coffee"));
        assert_eq!(open(&key(), &blob).unwrap(), "David likes black coffee");
    }

    #[test]
    fn two_seals_of_the_same_text_differ() {
        // A fresh nonce per seal means equal texts do not
        // produce equal blobs.
        let a = seal(&key(), "same text").unwrap();
        let b = seal(&key(), "same text").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn wrong_key_fails_plainly() {
        let blob = seal(&key(), "a secret fact").unwrap();
        let err = open(&[9u8; 32], &blob).unwrap_err();
        assert!(matches!(err, MemoryError::WrongKey));
        // The error never carries the text.
        assert!(!err.to_string().contains("secret"));
    }

    #[test]
    fn short_blob_is_corrupt_not_a_panic() {
        let err = open(&key(), &[1, 2, 3]).unwrap_err();
        assert!(matches!(err, MemoryError::CorruptSealed));
    }

    #[test]
    fn text_hash_normalizes_case_and_spacing() {
        assert_eq!(
            text_hash("  David   likes\n black coffee "),
            text_hash("david likes black coffee")
        );
        assert_ne!(text_hash("tea"), text_hash("coffee"));
    }

    #[test]
    fn export_key_derivation_is_deterministic_and_password_bound() {
        let salt = [3u8; SALT_LEN];
        let a = derive_export_key("hunter2", &salt, 1000);
        let b = derive_export_key("hunter2", &salt, 1000);
        let c = derive_export_key("hunter3", &salt, 1000);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}

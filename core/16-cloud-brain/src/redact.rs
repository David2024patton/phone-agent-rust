//! Scrubbing secrets out of text before it is shown or
//! logged.
//!
//! Three shapes are masked, each replaced by the same fixed
//! [`MASK`]:
//!
//! - The exact secret value handed in (an API key the caller
//!   knows about), when it is non-empty.
//! - A `Bearer <token>` authorization value.
//! - An `sk-` style token: `sk-` followed by a long run of
//!   token characters, standing at a word boundary. The
//!   length and boundary rules keep ordinary words that
//!   happen to contain "sk-" (like "risk-taking") untouched.
//!
//! Nothing secret survives in the output: after masking, the
//! secret value, the bearer token, and the `sk-` token are
//! gone, not shortened or partially shown.

/// The fixed replacement text for anything masked.
pub const MASK: &str = "[redacted]";

/// How many token characters must follow `sk-` before the
/// run counts as a key. Real keys are far longer; prose
/// hyphens are far shorter.
const SK_MIN_TAIL: usize = 10;

/// Redact `text`: mask the exact `secret` value (when
/// non-empty), every `Bearer <token>` value, and every
/// `sk-` style token.
pub fn redact(text: &str, secret: &str) -> String {
    let mut out = text.to_owned();
    if !secret.is_empty() {
        out = out.replace(secret, MASK);
    }
    out = mask_bearer(&out);
    mask_sk_tokens(&out)
}

/// True for the characters a token is made of.
fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')
}

/// Mask the token after every `Bearer ` (either case).
fn mask_bearer(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 7 <= bytes.len() && bytes[i..i + 7].eq_ignore_ascii_case(b"Bearer ") {
            out.extend_from_slice(&bytes[i..i + 7]);
            i += 7;
            let start = i;
            while i < bytes.len() && is_token_char(bytes[i]) {
                i += 1;
            }
            if i > start {
                out.extend_from_slice(MASK.as_bytes());
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Mask every `sk-` style token: `sk-` at a word boundary
/// followed by at least [`SK_MIN_TAIL`] token characters.
fn mask_sk_tokens(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let at_boundary = i == 0 || !is_token_char(bytes[i - 1]);
        if at_boundary && i + 3 <= bytes.len() && &bytes[i..i + 3] == b"sk-" {
            let mut end = i + 3;
            while end < bytes.len() && is_token_char(bytes[end]) {
                end += 1;
            }
            if end - (i + 3) >= SK_MIN_TAIL {
                out.extend_from_slice(MASK.as_bytes());
                i = end;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_secret_is_masked_everywhere() {
        let out = redact(
            "key is hunter2secret and again hunter2secret",
            "hunter2secret",
        );
        assert_eq!(out, format!("key is {MASK} and again {MASK}"));
        assert!(!out.contains("hunter2secret"));
    }

    #[test]
    fn empty_secret_masks_nothing_by_itself() {
        assert_eq!(redact("plain text", ""), "plain text");
    }

    #[test]
    fn bearer_token_is_masked() {
        let out = redact("Authorization: Bearer abcDEF123-token_value ok", "");
        assert_eq!(out, format!("Authorization: Bearer {MASK} ok"));
        assert!(!out.contains("abcDEF123"));
    }

    #[test]
    fn bearer_is_case_insensitive() {
        let out = redact("bearer abcdefghijklmnop", "");
        assert_eq!(out, format!("bearer {MASK}"));
    }

    #[test]
    fn sk_style_token_is_masked() {
        let out = redact("using sk-proj-abcdefghij1234567890 done", "");
        assert_eq!(out, format!("using {MASK} done"));
        assert!(!out.contains("abcdefghij"));
    }

    #[test]
    fn prose_with_sk_hyphen_survives() {
        // "risk-taking" contains "sk-" mid-word with a short
        // tail; it is prose, not a key.
        assert_eq!(redact("risk-taking is fine", ""), "risk-taking is fine");
        assert_eq!(redact("sk-short stays", ""), "sk-short stays");
    }

    #[test]
    fn all_three_shapes_together() {
        let out = redact(
            "key=K3Y; auth Bearer tok1234567890abcdef; other sk-abcdefghij0123456789",
            "K3Y",
        );
        assert!(!out.contains("K3Y"), "{out}");
        assert!(!out.contains("tok1234567890abcdef"), "{out}");
        assert!(!out.contains("sk-abcdefghij"), "{out}");
    }
}

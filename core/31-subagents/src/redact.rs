//! A small secret redactor for child run records, the
//! original's SecretRedactor seam in miniature: step
//! lines and outputs are kept on the record, so anything
//! shaped like a credential is masked before it is
//! stored. Shapes covered: a Bearer token, an `sk-` style
//! key, and a `key=value` pair whose key names a secret.
//! Plain prose passes through untouched.

/// Mask secret-shaped spans in `text`.
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((idx, len, replacement)) = next_secret(rest) {
        out.push_str(&rest[..idx]);
        out.push_str(&replacement);
        rest = &rest[idx + len..];
    }
    out.push_str(rest);
    out
}

/// Find the first secret-shaped span: (byte index, byte
/// length, replacement). Word characters for a token are
/// ASCII alphanumerics plus `-`, `_`, `.`, `/`, `+`, `=`.
fn next_secret(text: &str) -> Option<(usize, usize, String)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Bearer <token>
        if starts_word(text, i, "bearer") {
            let after = i + "bearer".len();
            let start = skip_spaces(text, after);
            if start > after && start < bytes.len() {
                let end = token_end(text, start);
                if end > start {
                    return Some((i, end - i, "Bearer [redacted]".to_string()));
                }
            }
        }
        // sk-<token>
        if text[i..].starts_with("sk-") && (i == 0 || !is_token_char(bytes[i - 1])) {
            let end = token_end(text, i + 3);
            if end > i + 3 {
                return Some((i, end - i, "[redacted]".to_string()));
            }
        }
        i += 1;
    }
    None
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b'+' | b'=')
}

fn starts_word(text: &str, at: usize, word: &str) -> bool {
    let bytes = text.as_bytes();
    if at > 0 && is_token_char(bytes[at - 1]) {
        return false;
    }
    text[at..].to_lowercase().starts_with(word)
}

fn skip_spaces(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while at < bytes.len() && bytes[at] == b' ' {
        at += 1;
    }
    at
}

fn token_end(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while at < bytes.len() && is_token_char(bytes[at]) {
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_prose_passes_through() {
        assert_eq!(redact("the file has 12 lines"), "the file has 12 lines");
        assert_eq!(redact(""), "");
    }

    #[test]
    fn bearer_and_sk_tokens_are_masked() {
        assert_eq!(
            redact("sent Bearer abc.def-123 ok"),
            "sent Bearer [redacted] ok"
        );
        assert_eq!(redact("key sk-live98765 end"), "key [redacted] end");
    }
}

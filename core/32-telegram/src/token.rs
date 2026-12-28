//! Bot token shape and redaction.
//!
//! The token is a secret. It lives in the shell's KeyVault
//! only, is handed into this crate one call at a time, and
//! is never logged, never put on a diag line, never stored
//! in the gateway record, and never serialized into a
//! settings or backup document. The connection record in
//! setup.rs carries it only inside the vault payload the
//! shell encrypts, and its Debug form prints the bot id
//! alone, exactly the original's shape.

/// True when `token` has the BotFather shape: 1 to 20
/// digits, a colon, then 20 to 200 base64url characters.
/// The original's validTelegramToken, ported.
pub fn valid_token(token: &str) -> bool {
    let Some((head, tail)) = token.split_once(':') else {
        return false;
    };
    !head.is_empty()
        && head.len() <= 20
        && head.bytes().all(|b| b.is_ascii_digit())
        && tail.len() >= 20
        && tail.len() <= 200
        && tail
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// True when `name` is a bot username Telegram accepts:
/// 5 to 32 word characters.
pub fn valid_bot_username(name: &str) -> bool {
    name.len() >= 5
        && name.len() <= 32
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Replace every occurrence of the token in `text` with a
/// plain marker, so an error or an outgoing reply can never
/// carry it. An empty token changes nothing.
pub fn redact(text: &str, token: &str) -> String {
    if token.is_empty() {
        return text.to_string();
    }
    text.replace(token, "[redacted]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_shape_matches_botfather() {
        assert!(valid_token("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11"));
        assert!(!valid_token(""));
        assert!(!valid_token("no-colon-here-1234567890"));
        assert!(!valid_token("abc:ABC-DEF1234ghIkl-zyx57W2v1u123ew11"));
        assert!(!valid_token("123456:short"));
        assert!(!valid_token("123456:has space in the tail value here"));
        assert!(!valid_token(":ABC-DEF1234ghIkl-zyx57W2v1u123ew11"));
    }

    #[test]
    fn username_shape() {
        assert!(valid_bot_username("alpha_bot"));
        assert!(!valid_bot_username("bot"));
        assert!(!valid_bot_username("has-dash-bot"));
    }

    #[test]
    fn redact_strips_the_token() {
        let token = "123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11";
        let out = redact(&format!("call https://x/bot{token}/getMe failed"), token);
        assert!(!out.contains(token));
        assert!(out.contains("[redacted]"));
        assert_eq!(redact("plain", ""), "plain");
    }
}

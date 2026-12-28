//! Reading an OAuth reply body in either shape it can
//! arrive in.
//!
//! GitLab answers the device authorization endpoints form-encoded
//! by default; JSON comes only when the request carries an
//! Accept header asking for it. On the phone those answers
//! intermittently arrive form-encoded even when JSON was
//! asked for, so every reply is read both ways: JSON first,
//! then form-encoded, with the same keys either way.
//!
//! A body neither reader can use is reported by kind only:
//! its byte length and whether its first byte was the JSON
//! opener. The body itself is never copied into an error,
//! a diagnostic, or a log line, because a form-encoded
//! success body begins with the token itself.

/// The keys an OAuth device flow reply can carry, in
/// either shape. A body carrying none of these is not a
/// reply this reader can use.
const KNOWN_KEYS: [&str; 11] = [
    "access_token",
    "refresh_token",
    "scope",
    "error",
    "user_code",
    "device_code",
    "verification_uri",
    "expires_in",
    "refresh_token_expires_in",
    "interval",
    "token_type",
];

/// How reading or fetching a reply failed, told in words
/// and numbers only, never body content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureKind {
    /// The HTTP call itself failed; no body arrived.
    Transport,
    /// A body arrived but neither reader could read it.
    /// Carries only its byte length and whether its first
    /// byte was the JSON opener.
    Unreadable {
        /// Byte length of the body that could not be read.
        body_len: usize,
        /// True when the body's first byte was the JSON
        /// opener `{`.
        first_byte_json: bool,
    },
    /// The forge answered readably and named its own
    /// error word.
    Forge {
        /// The forge's own error word, for example
        /// `incorrect_device_code`.
        error_word: String,
    },
    /// The reply was readable but a field the flow needs
    /// was not in it.
    Incomplete {
        /// The name of the missing field. The names are
        /// this crate's own key names, never body content.
        missing_key: &'static str,
    },
}

impl FailureKind {
    /// The one-word name of the kind: "transport",
    /// "unreadable", "forge", or "incomplete". The JNI
    /// layer passes this word to the shell and logs it
    /// verbatim for a failed poll.
    pub fn name(&self) -> &'static str {
        match self {
            FailureKind::Transport => "transport",
            FailureKind::Unreadable { .. } => "unreadable",
            FailureKind::Forge { .. } => "forge",
            FailureKind::Incomplete { .. } => "incomplete",
        }
    }

    /// The forge's own error word, when the kind is Forge.
    pub fn error_word(&self) -> Option<&str> {
        match self {
            FailureKind::Forge { error_word } => Some(error_word),
            _ => None,
        }
    }

    /// Build the Unreadable kind for a body neither reader
    /// could read. Only the length and the first byte
    /// class are kept; the body itself is dropped here and
    /// never carried further.
    pub fn unreadable(body: &str) -> Self {
        FailureKind::Unreadable {
            body_len: body.len(),
            first_byte_json: body.trim_start().starts_with('{'),
        }
    }

    /// The diagnostic line for this kind: the kind word,
    /// and for an unreadable body its byte length and
    /// first byte class, and for a forge failure the
    /// forge's error word. Never any body content, so a
    /// line built from a success-shaped body still carries
    /// no token.
    pub fn diagnostic(&self) -> String {
        match self {
            FailureKind::Transport => "failure kind transport".to_string(),
            FailureKind::Unreadable {
                body_len,
                first_byte_json,
            } => format!(
                "failure kind unreadable, body {body_len} bytes, first byte {}",
                if *first_byte_json {
                    "json opener"
                } else {
                    "not json opener"
                }
            ),
            FailureKind::Forge { error_word } => {
                format!("failure kind forge, error word {error_word}")
            }
            FailureKind::Incomplete { missing_key } => {
                format!("failure kind incomplete, missing key {missing_key}")
            }
        }
    }
}

/// One OAuth reply, read into plain key and value pairs,
/// whichever shape it arrived in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyFields {
    pairs: Vec<(String, String)>,
}

impl ReplyFields {
    /// The text value for `key`, when the reply carried it.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// The whole-number value for `key`, when the reply
    /// carried one. Form-encoded numbers arrive as text
    /// and JSON numbers as numbers; both are stored as
    /// text here, so one reader serves both shapes.
    pub fn number(&self, key: &str) -> Option<u64> {
        self.text(key)
            .and_then(|value| value.trim().parse::<u64>().ok())
    }
}

/// Read a reply body in either shape: JSON first, then
/// form-encoded. Fails with the Unreadable kind when
/// neither shape yields at least one known OAuth key.
pub fn parse_reply_fields(body: &str) -> Result<ReplyFields, FailureKind> {
    if let Some(fields) = from_json(body) {
        return Ok(fields);
    }
    if let Some(fields) = from_form(body) {
        return Ok(fields);
    }
    Err(FailureKind::unreadable(body))
}

/// Read the JSON shape: an object carrying at least one
/// known key with a string or number value.
fn from_json(body: &str) -> Option<ReplyFields> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let object = value.as_object()?;
    let mut pairs = Vec::new();
    for key in KNOWN_KEYS {
        match object.get(key) {
            Some(serde_json::Value::String(text)) => {
                pairs.push((key.to_string(), text.clone()));
            }
            Some(serde_json::Value::Number(number)) => {
                pairs.push((key.to_string(), number.to_string()));
            }
            _ => {}
        }
    }
    if pairs.is_empty() {
        None
    } else {
        Some(ReplyFields { pairs })
    }
}

/// Read the form-encoded shape: `key=value` pairs joined
/// by `&`, with percent decoding and `+` read as a space,
/// keeping only the known keys. A part with no `=` is
/// skipped rather than failing the whole body, and the
/// shape counts as read only when at least one known key
/// was found.
fn from_form(body: &str) -> Option<ReplyFields> {
    let mut pairs = Vec::new();
    for part in body.split('&') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let key = form_decode(key);
        if !KNOWN_KEYS.contains(&key.as_str()) {
            continue;
        }
        pairs.push((key, form_decode(value)));
    }
    if pairs.is_empty() {
        None
    } else {
        Some(ReplyFields { pairs })
    }
}

/// Decode one form-encoded piece: `+` is a space, `%XX`
/// is the byte named by two hex digits, and anything else
/// (including a stray `%`) passes through as written.
fn form_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = hex_value(bytes[i + 1]);
                let lo = hex_value(bytes[i + 2]);
                match (hi, lo) {
                    (Some(hi), Some(lo)) => {
                        out.push(hi * 16 + lo);
                        i += 3;
                    }
                    _ => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The value of one hex digit, or None for any other byte.
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

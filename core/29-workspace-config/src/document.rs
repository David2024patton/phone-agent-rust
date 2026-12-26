//! The bounded JSON / JSONC document parser: a port of
//! the original ConfigDocument reader.
//!
//! JSONC (a .jsonc file) allows line and block comments
//! and trailing commas; plain JSON does not, and a
//! trailing comma in a .json file is an error, matching
//! the original. Duplicate property names are refused.
//! Nesting and array sizes are capped by the named
//! settings. Errors carry the source name plus a line
//! and column, like the original HarnessConfigException,
//! and never carry document text.

use serde_json::{Map, Value};

/// One parse failure: where, and what shape of problem.
/// The detail text names the rule, never the content.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentError {
    /// The source label (usually the file name).
    pub source: String,
    /// 1-based line of the failure.
    pub line: usize,
    /// 1-based column of the failure.
    pub column: usize,
    /// Plain-words detail naming the broken rule.
    pub detail: String,
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.source, self.line, self.column, self.detail
        )
    }
}

impl std::error::Error for DocumentError {}

/// The caps the parser enforces, read from pa-config
/// settings by the caller.
#[derive(Debug, Clone, Copy)]
pub struct DocumentCaps {
    /// Largest document, in bytes.
    pub max_bytes: u64,
    /// Deepest nesting level.
    pub max_depth: u32,
    /// Most entries in one array.
    pub max_array_entries: u32,
}

impl DocumentCaps {
    /// Build the caps from the app settings.
    pub fn from_settings(settings: &pa_config::Settings) -> Self {
        Self {
            max_bytes: settings.workspace_config_max_bytes,
            max_depth: settings.workspace_config_max_depth,
            max_array_entries: settings.workspace_config_max_array_entries,
        }
    }
}

/// Parse `text` as one config document. `jsonc` is true
/// for a .jsonc source. The root must be an object, as in
/// the original. A leading byte order mark is dropped.
pub fn parse(
    text: &str,
    source: &str,
    jsonc: bool,
    caps: DocumentCaps,
) -> Result<Value, DocumentError> {
    if text.len() as u64 > caps.max_bytes {
        return Err(DocumentError {
            source: source.to_owned(),
            line: 1,
            column: 1,
            detail: format!("Configuration exceeds {} KiB.", caps.max_bytes / 1024),
        });
    }
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader {
        chars: body.chars().collect(),
        pos: 0,
        source: source.to_owned(),
        comments: jsonc,
        caps,
    };
    reader.read_root()
}

struct Reader {
    chars: Vec<char>,
    pos: usize,
    source: String,
    comments: bool,
    caps: DocumentCaps,
}

impl Reader {
    fn fail<T>(&self, detail: &str, at: usize) -> Result<T, DocumentError> {
        let prefix: String = self.chars.iter().take(at).collect();
        let line = prefix.matches('\n').count() + 1;
        let column = at - prefix.rfind('\n').map(|i| i + 1).unwrap_or(0) + 1;
        Err(DocumentError {
            source: self.source.clone(),
            line,
            column,
            detail: detail.to_owned(),
        })
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn starts_with(&self, word: &str) -> bool {
        word.chars()
            .enumerate()
            .all(|(i, c)| self.chars.get(self.pos + i) == Some(&c))
    }

    fn skip(&mut self) -> Result<(), DocumentError> {
        loop {
            match self.peek() {
                Some(c) if c == ' ' || c == '\t' || c == '\r' || c == '\n' => {
                    self.pos += 1;
                }
                Some('/') if self.comments && self.starts_with("//") => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some('/') if self.comments && self.starts_with("/*") => {
                    let start = self.pos;
                    self.pos += 2;
                    let mut closed = false;
                    while self.pos < self.chars.len() {
                        if self.starts_with("*/") {
                            self.pos += 2;
                            closed = true;
                            break;
                        }
                        self.pos += 1;
                    }
                    if !closed {
                        return self.fail("Unclosed comment.", start);
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn read_root(&mut self) -> Result<Value, DocumentError> {
        self.skip()?;
        let result = self.value(0)?;
        self.skip()?;
        if self.pos != self.chars.len() {
            return self.fail("Unexpected content after configuration.", self.pos);
        }
        if !result.is_object() {
            return self.fail("Configuration must be an object.", 0);
        }
        Ok(result)
    }

    fn quoted(&mut self) -> Result<String, DocumentError> {
        let start = self.pos;
        self.pos += 1; // opening quote
        let mut raw = String::from("\"");
        let mut escaped = false;
        while let Some(c) = self.peek() {
            self.pos += 1;
            raw.push(c);
            if c < ' ' {
                return self.fail("Unescaped control character in string.", self.pos - 1);
            }
            if !escaped && c == '"' {
                return match serde_json::from_str::<String>(&raw) {
                    Ok(parsed) => Ok(parsed),
                    Err(_) => self.fail("Invalid string escape.", start),
                };
            }
            escaped = !escaped && c == '\\';
        }
        self.fail("Unclosed string.", start)
    }

    fn value(&mut self, depth: u32) -> Result<Value, DocumentError> {
        if depth > self.caps.max_depth {
            return self.fail(
                &format!(
                    "Configuration nesting exceeds {} levels.",
                    self.caps.max_depth
                ),
                self.pos,
            );
        }
        self.skip()?;
        let start = self.pos;
        let Some(c) = self.peek() else {
            return self.fail("Expected a value.", self.pos);
        };
        match c {
            '{' => {
                self.pos += 1;
                self.skip()?;
                let mut fields = Map::new();
                while let Some(c) = self.peek() {
                    if c == '}' {
                        break;
                    }
                    if c != '"' {
                        return self.fail("Expected a quoted property name.", self.pos);
                    }
                    let key_at = self.pos;
                    let key = self.quoted()?;
                    if fields.contains_key(&key) {
                        return self.fail(&format!("Duplicate property '{key}'."), key_at);
                    }
                    self.skip()?;
                    if self.peek() != Some(':') {
                        return self.fail("Expected ':' after property.", self.pos);
                    }
                    self.pos += 1;
                    let item = self.value(depth + 1)?;
                    fields.insert(key, item);
                    self.skip()?;
                    if self.peek() == Some('}') {
                        break;
                    }
                    if self.peek() != Some(',') {
                        return self.fail("Expected ',' or '}'.", self.pos);
                    }
                    self.pos += 1;
                    self.skip()?;
                    if !self.comments && self.peek() == Some('}') {
                        return self.fail("Trailing commas require .jsonc.", self.pos);
                    }
                }
                if self.peek() != Some('}') {
                    return self.fail("Unclosed object.", start);
                }
                self.pos += 1;
                Ok(Value::Object(fields))
            }
            '[' => {
                self.pos += 1;
                self.skip()?;
                let mut items = Vec::new();
                while let Some(c) = self.peek() {
                    if c == ']' {
                        break;
                    }
                    let item = self.value(depth + 1)?;
                    items.push(item);
                    if items.len() as u32 > self.caps.max_array_entries {
                        return self.fail(
                            &format!(
                                "An array may contain at most {} entries.",
                                self.caps.max_array_entries
                            ),
                            self.pos,
                        );
                    }
                    self.skip()?;
                    if self.peek() == Some(']') {
                        break;
                    }
                    if self.peek() != Some(',') {
                        return self.fail("Expected ',' or ']'.", self.pos);
                    }
                    self.pos += 1;
                    self.skip()?;
                    if !self.comments && self.peek() == Some(']') {
                        return self.fail("Trailing commas require .jsonc.", self.pos);
                    }
                }
                if self.peek() != Some(']') {
                    return self.fail("Unclosed array.", start);
                }
                self.pos += 1;
                Ok(Value::Array(items))
            }
            '"' => Ok(Value::String(self.quoted()?)),
            _ => {
                let token_start = self.pos;
                while let Some(c) = self.peek() {
                    if matches!(c, ',' | ']' | '}' | ' ' | '\t' | '\r' | '\n' | '/') {
                        break;
                    }
                    self.pos += 1;
                }
                if self.pos == token_start {
                    return self.fail("Expected a JSON value.", token_start);
                }
                let token: String = self.chars[token_start..self.pos].iter().collect();
                match serde_json::from_str::<Value>(&token) {
                    Ok(v) if !v.is_string() => Ok(v),
                    _ => self.fail("Invalid JSON value.", token_start),
                }
            }
        }
    }
}

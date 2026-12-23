//! The tokenizer for the bounded CEL subset.
//!
//! Produces the token stream the parser consumes: literals
//! (string, bytes, int, uint, double), identifiers and the
//! keywords `true`, `false`, `null`, `in`, and the
//! operators and punctuation of the subset. String escapes
//! follow the CEL spec (`\n`, `\xHH`, `\uHHHH`,
//! `\UHHHHHHHH`, up-to-three-digit octal, and the one
//! letter escapes); raw strings (`r"..."`) take their
//! contents literally. `//` line comments are skipped, as
//! in CEL. Anything outside this alphabet is a lex error,
//! never a panic.

use crate::error::MappingError;

/// One token. Literal payloads are already decoded.
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Question,
    Dot,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    Minus,
    Plus,
    Star,
    Slash,
    Percent,
    Ident(String),
    Str(String),
    Bytes(Vec<u8>),
    Int(i64),
    Uint(u64),
    Double(f64),
    True,
    False,
    Null,
    In,
    Eof,
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
}

pub fn lex(source: &str) -> Result<Vec<Token>, MappingError> {
    let mut lexer = Lexer {
        chars: source.chars().collect(),
        pos: 0,
    };
    let mut tokens = Vec::new();
    loop {
        let token = lexer.next_token()?;
        let done = token == Token::Eof;
        tokens.push(token);
        if done {
            return Ok(tokens);
        }
    }
}

fn err(message: &str) -> MappingError {
    MappingError::new(message)
}

impl Lexer {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek2(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_space_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.pos += 1;
                }
                Some('/') if self.peek2() == Some('/') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                _ => return,
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, MappingError> {
        self.skip_space_and_comments();
        let c = match self.peek() {
            None => return Ok(Token::Eof),
            Some(c) => c,
        };
        match c {
            '(' => single(self, Token::LParen),
            ')' => single(self, Token::RParen),
            '[' => single(self, Token::LBracket),
            ']' => single(self, Token::RBracket),
            '{' => single(self, Token::LBrace),
            '}' => single(self, Token::RBrace),
            ',' => single(self, Token::Comma),
            ':' => single(self, Token::Colon),
            '?' => single(self, Token::Question),
            '.' => single(self, Token::Dot),
            '+' => single(self, Token::Plus),
            '-' => single(self, Token::Minus),
            '*' => single(self, Token::Star),
            '%' => single(self, Token::Percent),
            '/' => single(self, Token::Slash),
            '=' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::EqEq)
                } else {
                    Err(err("Unexpected '='; equality is '=='."))
                }
            }
            '!' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::NotEq)
                } else {
                    Ok(Token::Bang)
                }
            }
            '<' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::Le)
                } else {
                    Ok(Token::Lt)
                }
            }
            '>' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::Ge)
                } else {
                    Ok(Token::Gt)
                }
            }
            '&' => {
                self.pos += 1;
                if self.peek() == Some('&') {
                    self.pos += 1;
                    Ok(Token::AndAnd)
                } else {
                    Err(err("Unexpected '&'; logical and is '&&'."))
                }
            }
            '|' => {
                self.pos += 1;
                if self.peek() == Some('|') {
                    self.pos += 1;
                    Ok(Token::OrOr)
                } else {
                    Err(err("Unexpected '|'; logical or is '||'."))
                }
            }
            '"' | '\'' => {
                self.pos += 1;
                Ok(Token::Str(self.read_string(c, false)?))
            }
            c if c.is_ascii_digit() => self.read_number(),
            c if c.is_ascii_alphabetic() || c == '_' => self.read_word(),
            _ => Err(err("Unexpected character in expression.")),
        }
    }

    /// Identifiers, keywords, and the prefixed literals
    /// (`r"..."` raw strings, `b"..."` bytes, and their
    /// combinations) all start with a letter.
    fn read_word(&mut self) -> Result<Token, MappingError> {
        // Prefixed literal? The prefix is one or two letters
        // immediately followed by a quote.
        let rest: String = self.chars[self.pos..].iter().take(3).collect();
        let lower = rest.to_lowercase();
        for prefix in ["br", "rb", "b", "r"] {
            if lower.starts_with(prefix) {
                let quote_at = self.pos + prefix.len();
                if let Some(q) = self.chars.get(quote_at) {
                    if *q == '"' || *q == '\'' {
                        let raw = prefix.contains('r');
                        let quote = *q;
                        self.pos = quote_at + 1;
                        if prefix.contains('b') {
                            return Ok(Token::Bytes(self.read_bytes(quote, raw)?));
                        }
                        return Ok(Token::Str(self.read_string(quote, raw)?));
                    }
                }
            }
        }
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let word: String = self.chars[start..self.pos].iter().collect();
        Ok(match word.as_str() {
            "true" => Token::True,
            "false" => Token::False,
            "null" => Token::Null,
            "in" => Token::In,
            _ => Token::Ident(word),
        })
    }

    fn read_number(&mut self) -> Result<Token, MappingError> {
        let start = self.pos;
        // Hex integer.
        if self.peek() == Some('0') && matches!(self.peek2(), Some('x') | Some('X')) {
            self.pos += 2;
            let digits_start = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_hexdigit() || c == '_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let text: String = self.chars[digits_start..self.pos]
                .iter()
                .filter(|c| **c != '_')
                .collect();
            if text.is_empty() {
                return Err(err("Invalid number."));
            }
            if matches!(self.peek(), Some('u') | Some('U')) {
                self.pos += 1;
                return match u64::from_str_radix(&text, 16) {
                    Ok(v) => Ok(Token::Uint(v)),
                    Err(_) => Err(err("Number is out of range.")),
                };
            }
            return match i64::from_str_radix(&text, 16) {
                Ok(v) => Ok(Token::Int(v)),
                Err(_) => Err(err("Number is out of range.")),
            };
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let mut is_double = false;
        // Fractional part, but only when a digit follows the
        // dot, so `1.foo` still lexes as int, dot, ident.
        if self.peek() == Some('.') && self.peek2().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            is_double = true;
            self.pos += 1;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() || c == '_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            let mut look = self.pos + 1;
            if matches!(self.chars.get(look), Some('+') | Some('-')) {
                look += 1;
            }
            if self
                .chars
                .get(look)
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
            {
                is_double = true;
                self.pos = look;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() || c == '_' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        let text: String = self.chars[start..self.pos]
            .iter()
            .filter(|c| **c != '_')
            .collect();
        if !is_double && matches!(self.peek(), Some('u') | Some('U')) {
            self.pos += 1;
            return match text.parse::<u64>() {
                Ok(v) => Ok(Token::Uint(v)),
                Err(_) => Err(err("Number is out of range.")),
            };
        }
        if is_double {
            return match text.parse::<f64>() {
                Ok(v) => Ok(Token::Double(v)),
                Err(_) => Err(err("Invalid number.")),
            };
        }
        match text.parse::<i64>() {
            Ok(v) => Ok(Token::Int(v)),
            Err(_) => Err(err("Number is out of range.")),
        }
    }

    /// Read a string body after the opening quote. In raw
    /// mode the contents are literal up to the closing
    /// quote; otherwise CEL escapes are decoded.
    fn read_string(&mut self, quote: char, raw: bool) -> Result<String, MappingError> {
        let mut out = String::new();
        loop {
            let c = match self.bump() {
                None => return Err(err("Unterminated string.")),
                Some(c) => c,
            };
            if c == quote {
                return Ok(out);
            }
            if raw {
                out.push(c);
                continue;
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            let esc = match self.bump() {
                None => return Err(err("Unterminated string.")),
                Some(e) => e,
            };
            match esc {
                'a' => out.push('\u{7}'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'v' => out.push('\u{b}'),
                '\\' => out.push('\\'),
                '\'' => out.push('\''),
                '"' => out.push('"'),
                '?' => out.push('?'),
                'x' | 'X' => {
                    let v = self.read_hex(2)?;
                    match char::from_u32(v) {
                        Some(ch) => out.push(ch),
                        None => return Err(err("Invalid escape in string.")),
                    }
                }
                'u' => {
                    let v = self.read_hex(4)?;
                    match char::from_u32(v) {
                        Some(ch) => out.push(ch),
                        None => return Err(err("Invalid escape in string.")),
                    }
                }
                'U' => {
                    let v = self.read_hex(8)?;
                    match char::from_u32(v) {
                        Some(ch) => out.push(ch),
                        None => return Err(err("Invalid escape in string.")),
                    }
                }
                c if c.is_ascii_digit() && c <= '7' => {
                    // Octal escape: up to three digits total.
                    let mut v = c.to_digit(8).unwrap_or(0);
                    for _ in 0..2 {
                        match self.peek() {
                            Some(d) if d.is_ascii_digit() && d <= '7' => {
                                v = v * 8 + d.to_digit(8).unwrap_or(0);
                                self.pos += 1;
                            }
                            _ => break,
                        }
                    }
                    match char::from_u32(v) {
                        Some(ch) => out.push(ch),
                        None => return Err(err("Invalid escape in string.")),
                    }
                }
                _ => return Err(err("Invalid escape in string.")),
            }
        }
    }

    /// Read a bytes body after the opening quote: escape
    /// sequences produce single bytes, other characters
    /// their UTF-8 bytes.
    fn read_bytes(&mut self, quote: char, raw: bool) -> Result<Vec<u8>, MappingError> {
        let mut out = Vec::new();
        loop {
            let c = match self.bump() {
                None => return Err(err("Unterminated string.")),
                Some(c) => c,
            };
            if c == quote {
                return Ok(out);
            }
            if raw || c != '\\' {
                let mut buf = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                continue;
            }
            let esc = match self.bump() {
                None => return Err(err("Unterminated string.")),
                Some(e) => e,
            };
            match esc {
                'a' => out.push(7),
                'b' => out.push(8),
                'f' => out.push(12),
                'n' => out.push(b'\n'),
                'r' => out.push(b'\r'),
                't' => out.push(b'\t'),
                'v' => out.push(11),
                '\\' => out.push(b'\\'),
                '\'' => out.push(b'\''),
                '"' => out.push(b'"'),
                '?' => out.push(b'?'),
                'x' | 'X' => {
                    let v = self.read_hex(2)?;
                    out.push(v as u8);
                }
                'u' => {
                    let v = self.read_hex(4)?;
                    match char::from_u32(v) {
                        Some(ch) => {
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        None => return Err(err("Invalid escape in string.")),
                    }
                }
                'U' => {
                    let v = self.read_hex(8)?;
                    match char::from_u32(v) {
                        Some(ch) => {
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        None => return Err(err("Invalid escape in string.")),
                    }
                }
                c if c.is_ascii_digit() && c <= '7' => {
                    let mut v = c.to_digit(8).unwrap_or(0);
                    for _ in 0..2 {
                        match self.peek() {
                            Some(d) if d.is_ascii_digit() && d <= '7' => {
                                v = v * 8 + d.to_digit(8).unwrap_or(0);
                                self.pos += 1;
                            }
                            _ => break,
                        }
                    }
                    out.push(v as u8);
                }
                _ => return Err(err("Invalid escape in string.")),
            }
        }
    }

    fn read_hex(&mut self, digits: usize) -> Result<u32, MappingError> {
        let mut v: u32 = 0;
        for _ in 0..digits {
            match self.bump() {
                Some(c) if c.is_ascii_hexdigit() => {
                    v = v * 16 + c.to_digit(16).unwrap_or(0);
                }
                _ => return Err(err("Invalid escape in string.")),
            }
        }
        Ok(v)
    }
}

fn single(lexer: &mut Lexer, token: Token) -> Result<Token, MappingError> {
    lexer.pos += 1;
    Ok(token)
}

//! The secret redactor: a port of the original
//! SecretRedactor rules, narrowed to what config values
//! need.
//!
//! Two rules of the road, carried over from the
//! original: match on a vendor prefix or a credential
//! shaped name, never on entropy (a random looking
//! string rule would swallow commit SHAs and hashes),
//! and keep every scan linear.
//!
//! On top of the shape rules, a document's own sensitive
//! values (strings sitting under credential shaped keys,
//! and values a key marks sensitive) are replaced
//! verbatim wherever they appear, the way the original
//! HarnessConfig.redact replaces its sensitiveValues.

use std::collections::BTreeSet;

/// Words that make an identifier a credential holder,
/// matched per `_` / `-` / `.` segment, as in the
/// original: `ANTHROPIC_API_KEY` qualifies, `monkey`
/// and `keyboard` do not.
const CREDENTIAL_WORDS: &[&str] = &[
    "key",
    "keys",
    "apikey",
    "secret",
    "secrets",
    "secretkey",
    "token",
    "tokens",
    "accesstoken",
    "credential",
    "credentials",
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "authkey",
    "accesskey",
    "privatekey",
    "signingkey",
    "sessionkey",
];

/// Password words: the value may be short, so the
/// password rule fires on any non-space value. `pwd` is
/// excluded on purpose, as in the original: PWD in env
/// output is a directory.
const PASSWORD_WORDS: &[&str] = &["password", "passwd", "passphrase", "passcode"];

/// Vendor prefixes whose tail is a secret: (prefix,
/// minimum tail length). Tails are token characters.
const PREFIXES: &[(&str, usize)] = &[
    ("sk-ant-", 12),
    ("sk-proj-", 12),
    ("sk-or-v1-", 12),
    ("sk-", 10),
    ("gsk_", 16),
    ("xai-", 16),
    ("pplx-", 16),
    ("fw_", 16),
    ("r8_", 16),
    ("hf_", 16),
    ("tgp_v1_", 12),
    ("tvly-", 12),
    ("fc-", 24),
    ("jina_", 24),
    ("AIza", 20),
    ("ya29.", 20),
    ("dop_v1_", 64),
    ("sbp_", 24),
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("github_pat_", 20),
    ("glpat-", 16),
    ("npm_", 32),
    ("dckr_pat_", 16),
    ("napi-", 32),
    ("lin_api_", 24),
    ("sk_live_", 16),
    ("sk_test_", 16),
    ("rk_live_", 16),
    ("rk_test_", 16),
    ("whsec_", 16),
    ("xoxb-", 10),
    ("xoxa-", 10),
    ("xoxp-", 10),
    ("xoxr-", 10),
    ("xoxs-", 10),
];

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+' | '/')
}

fn segments(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(['_', '-', '.'])
        .map(str::to_owned)
        .collect()
}

/// True when `name` holds a credential by its shape.
pub fn is_credential_name(name: &str) -> bool {
    segments(name)
        .iter()
        .any(|s| CREDENTIAL_WORDS.contains(&s.as_str()))
}

fn is_password_name(name: &str) -> bool {
    segments(name)
        .iter()
        .any(|s| PASSWORD_WORDS.contains(&s.as_str()))
}

/// Collect a document's sensitive values: every string
/// of at least 4 characters sitting under a credential
/// shaped key, anywhere in the tree. These are replaced
/// verbatim by [`redact_with`], as the original replaces
/// its sensitiveValues set.
pub fn sensitive_values(value: &serde_json::Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_sensitive(value, false, &mut out);
    out
}

fn collect_sensitive(
    value: &serde_json::Value,
    under_credential: bool,
    out: &mut BTreeSet<String>,
) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                collect_sensitive(item, under_credential || is_credential_name(key), out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_sensitive(item, under_credential, out);
            }
        }
        serde_json::Value::String(text)
            if under_credential && text.len() >= 4 && !text.trim().is_empty() =>
        {
            out.insert(text.clone());
        }
        _ => {}
    }
}

/// Redact `text` with the shape rules alone.
pub fn redact(text: &str, marker: &str) -> String {
    redact_with(text, marker, &BTreeSet::new())
}

/// Redact `text`: shape rules first, then the known
/// sensitive values verbatim, longest first so a value
/// that contains another is removed whole.
pub fn redact_with(text: &str, marker: &str, sensitive: &BTreeSet<String>) -> String {
    let mut out = redact_pem(text, marker);
    out = redact_prefixes(&out, marker);
    out = redact_jwt_and_bearer(&out, marker);
    out = redact_url_userinfo(&out, marker);
    out = redact_assignments(&out, marker);
    let mut values: Vec<&String> = sensitive.iter().filter(|v| v.len() >= 4).collect();
    values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    for value in values {
        out = out.replace(value.as_str(), marker);
    }
    out
}

fn redact_pem(text: &str, marker: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let Some(begin) = rest.find("-----BEGIN ") else {
            out.push_str(rest);
            return out;
        };
        let Some(end_rel) = rest[begin..].find("-----END ") else {
            out.push_str(rest);
            return out;
        };
        let end_start = begin + end_rel;
        let Some(close_rel) = rest[end_start..].find("-----") else {
            out.push_str(rest);
            return out;
        };
        // Only key blocks are secrets; a certificate block
        // is public and stays readable.
        let header = &rest[begin..end_start];
        if header.contains("PRIVATE KEY") {
            out.push_str(&rest[..begin]);
            out.push_str(marker);
            rest = &rest[end_start + close_rel + 5..];
        } else {
            out.push_str(&rest[..end_start + close_rel + 5]);
            rest = &rest[end_start + close_rel + 5..];
        }
    }
}

fn redact_prefixes(text: &str, marker: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let mut replaced = false;
        if i == 0 || !is_token_char(chars[i - 1]) {
            for (prefix, min_tail) in PREFIXES {
                let pchars: Vec<char> = prefix.chars().collect();
                if chars[i..].starts_with(&pchars) {
                    let tail_start = i + pchars.len();
                    let mut tail_end = tail_start;
                    while tail_end < chars.len() && is_token_char(chars[tail_end]) {
                        tail_end += 1;
                    }
                    if tail_end - tail_start >= *min_tail {
                        out.push_str(marker);
                        i = tail_end;
                        replaced = true;
                        break;
                    }
                }
            }
        }
        if !replaced {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn redact_jwt_and_bearer(text: &str, marker: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_inclusive(|c: char| c.is_whitespace()) {
        let trimmed = word.trim_end();
        let suffix = &word[trimmed.len()..];
        let lower = trimmed.to_lowercase();
        let secret_shaped = (lower.starts_with("bearer") && trimmed.len() > 6)
            || (lower.starts_with("basic") && trimmed.len() > 5)
            || (trimmed.starts_with("eyJ") && trimmed.matches('.').count() >= 2);
        if secret_shaped {
            out.push_str(marker);
        } else {
            out.push_str(trimmed);
        }
        out.push_str(suffix);
    }
    out
}

fn redact_url_userinfo(text: &str, marker: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let Some(scheme_end) = rest.find("://") else {
            out.push_str(rest);
            return out;
        };
        let after = &rest[scheme_end + 3..];
        let Some(at) = after.find('@') else {
            out.push_str(rest);
            return out;
        };
        let userinfo = &after[..at];
        let host_part = &after[at..];
        let host_clean = !host_part[1..]
            .chars()
            .next()
            .map(|c| c.is_whitespace())
            .unwrap_or(true);
        if userinfo.contains(':')
            && userinfo.chars().filter(|c| !c.is_whitespace()).count() >= 7
            && !userinfo.contains(char::is_whitespace)
            && host_clean
        {
            out.push_str(&rest[..scheme_end + 3]);
            out.push_str(marker);
            rest = &after[at..];
        } else {
            out.push_str(&rest[..scheme_end + 3]);
            rest = after;
        }
    }
}

/// The NAME = value / NAME: value rules. A credential
/// shaped name redacts a token value of 16 or more
/// characters; a password name redacts any value of 3
/// or more. One linear pass over words.
fn redact_assignments(text: &str, marker: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        out.push_str(&redact_assignment_line(line, marker));
    }
    out
}

fn redact_assignment_line(line: &str, marker: &str) -> String {
    let bytes: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        // Find a name token.
        let name_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], '_' | '-' | '.'))
        {
            i += 1;
        }
        if i == name_start {
            if i < bytes.len() {
                out.push(bytes[i]);
                i += 1;
            }
            continue;
        }
        let name: String = bytes[name_start..i].iter().collect();
        let mut j = i;
        if j < bytes.len() && (bytes[j] == '"' || bytes[j] == '\'') {
            j += 1;
        }
        while j < bytes.len() && (bytes[j] == ' ' || bytes[j] == '\t') {
            j += 1;
        }
        if j >= bytes.len() || (bytes[j] != '=' && bytes[j] != ':') {
            out.push_str(&name);
            continue;
        }
        j += 1;
        while j < bytes.len() && (bytes[j] == ' ' || bytes[j] == '\t') {
            j += 1;
        }
        if j < bytes.len() && (bytes[j] == '"' || bytes[j] == '\'') {
            j += 1;
        }
        let value_start = j;
        while j < bytes.len() && is_token_char(bytes[j]) {
            j += 1;
        }
        let value_len = j - value_start;
        let credential = is_credential_name(&name);
        let password = is_password_name(&name);
        let secret = (credential && value_len >= 16) || (password && value_len >= 3);
        out.push_str(&name);
        out.extend(bytes[i..value_start].iter());
        if secret {
            out.push_str(marker);
        } else {
            out.extend(bytes[value_start..j].iter());
        }
        i = j;
    }
    out
}

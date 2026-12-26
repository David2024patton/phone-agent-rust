//! Reading a door's "the request is too long for this
//! model" error: the marker lists and the number
//! patterns, copied verbatim from the original's
//! ContextOverflow.kt (lines 10-38). The patterns are
//! hand scanners, not a regex crate: the six limit
//! patterns and the five counted-token patterns are
//! fixed shapes, and a scanner per shape keeps this
//! module free of a new dependency while matching the
//! original's first-match-in-order rule exactly.
//!
//! Case rule, also the original's: the two JSON-shaped
//! patterns ("max_input_tokens": N and
//! "estimated_tokens": N) match case-sensitively; every
//! other pattern matches case-insensitively.

use pa_config::Settings;

/// The overflow markers (ContextOverflow.kt:10-15).
const OVERFLOW_MARKERS: &[&str] = &[
    "context_length_exceeded",
    "maximum context length",
    "context length exceeded",
    "context window",
    "prompt is too long",
    "input is too long",
    "exceeds the maximum number of tokens",
    "exceeds the available context size",
    "max_input_tokens",
    "reduce the length of the messages",
    "input token count",
];

/// The rate limit markers, checked first
/// (ContextOverflow.kt:18): "too many tokens per minute"
/// is a rate limit, and compacting would not help.
const RATE_LIMIT_MARKERS: &[&str] = &["rate limit", "rate_limit", "per minute", "per day", "quota"];

/// True when the message is a context overflow and not
/// a rate limit (ContextOverflow.kt:41-46). A blank or
/// missing message is never an overflow.
pub fn is_overflow(message: Option<&str>) -> bool {
    let Some(message) = message else {
        return false;
    };
    if message.trim().is_empty() {
        return false;
    }
    let lower = message.to_lowercase();
    if RATE_LIMIT_MARKERS.iter().any(|m| lower.contains(m)) {
        return false;
    }
    OVERFLOW_MARKERS.iter().any(|m| lower.contains(m))
}

/// The input window the error names, or None when it
/// names none or the named number is below the floor
/// (ContextOverflow.kt:49-54). Patterns are tried in
/// the original's specificity order, first match wins;
/// a match below the floor does not stop the search,
/// the next pattern is tried, exactly as the original's
/// firstNotNullOfOrNull over takeIf does. The floor is
/// the named setting overflow_min_limit_tokens (the
/// original's MIN_LIMIT, 4096): below it a parsed
/// number is more likely a reply cap or noise.
pub fn reported_limit(message: Option<&str>, settings: &Settings) -> Option<u64> {
    if !is_overflow(message) {
        return None;
    }
    let message = message.unwrap_or("");
    let floor = settings.overflow_min_limit_tokens;
    LIMIT_PATTERNS
        .iter()
        .filter_map(|pattern| pattern(message))
        .find(|value| *value >= floor)
}

/// The tokens the server counted for the rejected
/// request, or None when it does not say
/// (ContextOverflow.kt:57-62). Same order rule as the
/// limit; a counted value must be above 0.
pub fn reported_tokens(message: Option<&str>) -> Option<u64> {
    if !is_overflow(message) {
        return None;
    }
    let message = message.unwrap_or("");
    COUNTED_PATTERNS
        .iter()
        .filter_map(|pattern| pattern(message))
        .find(|value| *value > 0)
}

/// One limit pattern: the whole message in, the first
/// captured number out.
type Pattern = fn(&str) -> Option<u64>;

/// The six limit patterns in the original's order
/// (ContextOverflow.kt:22-29).
const LIMIT_PATTERNS: &[Pattern] = &[
    limit_max_input_tokens_json,
    limit_maximum_context_length_is,
    limit_tokens_over_maximum,
    limit_maximum_number_allowed,
    limit_available_context_size,
    limit_context_window_or_length,
];

/// The five counted patterns in the original's order
/// (ContextOverflow.kt:32-38).
const COUNTED_PATTERNS: &[Pattern] = &[
    counted_estimated_tokens_json,
    counted_messages_are_tokens,
    counted_requested_tokens,
    counted_prompt_is_too_long,
    counted_input_token_count,
];

// -- the limit patterns -----------------------------------

/// `"max_input_tokens"\s*:\s*(\d+)`, case-sensitive.
fn limit_max_input_tokens_json(message: &str) -> Option<u64> {
    let chars: Vec<char> = message.chars().collect();
    let at = find_sub(&chars, "\"max_input_tokens\"", false)?;
    let mut i = skip_ws(&chars, at + "\"max_input_tokens\"".chars().count());
    i = expect(&chars, i, ':')?;
    i = skip_ws(&chars, i);
    read_digits(&chars, i).map(|(value, _)| value)
}

/// `maximum context length is\s+(\d+)`, case-insensitive.
fn limit_maximum_context_length_is(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let at = find_sub(&chars, "maximum context length is", true)?;
    let i = skip_ws(&chars, at + "maximum context length is".chars().count());
    read_digits(&chars, i).map(|(value, _)| value)
}

/// `tokens\s*>\s*(\d+)\s*maximum`, case-insensitive.
fn limit_tokens_over_maximum(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let mut from = 0;
    while let Some(at) = find_from(&chars, "tokens", from) {
        let mut i = skip_ws(&chars, at + "tokens".chars().count());
        if let Some(after) = expect(&chars, i, '>') {
            i = skip_ws(&chars, after);
            if let Some((value, after_digits)) = read_digits(&chars, i) {
                let tail = skip_ws(&chars, after_digits);
                if starts_with(&chars, tail, "maximum") {
                    return Some(value);
                }
            }
        }
        from = at + 1;
    }
    None
}

/// `maximum number of tokens allowed\s*\((\d+)\)`,
/// case-insensitive.
fn limit_maximum_number_allowed(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let at = find_sub(&chars, "maximum number of tokens allowed", true)?;
    let mut i = skip_ws(
        &chars,
        at + "maximum number of tokens allowed".chars().count(),
    );
    i = expect(&chars, i, '(')?;
    let (value, after) = read_digits(&chars, i)?;
    expect(&chars, after, ')')?;
    Some(value)
}

/// `available context size\s*\((\d+)\s*tokens?\)`,
/// case-insensitive.
fn limit_available_context_size(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let at = find_sub(&chars, "available context size", true)?;
    let mut i = skip_ws(&chars, at + "available context size".chars().count());
    i = expect(&chars, i, '(')?;
    let (value, after) = read_digits(&chars, i)?;
    let mut tail = skip_ws(&chars, after);
    if !starts_with(&chars, tail, "token") {
        return None;
    }
    tail += "token".chars().count();
    if chars.get(tail) == Some(&'s') {
        tail += 1;
    }
    tail = skip_ws(&chars, tail);
    expect(&chars, tail, ')')?;
    Some(value)
}

/// `context (?:window|length) (?:is|of)\s+(\d+)`,
/// case-insensitive.
fn limit_context_window_or_length(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let mut from = 0;
    while let Some(at) = find_from(&chars, "context ", from) {
        let mut i = at + "context ".chars().count();
        if starts_with(&chars, i, "window") {
            i += "window".chars().count();
        } else if starts_with(&chars, i, "length") {
            i += "length".chars().count();
        } else {
            from = at + 1;
            continue;
        }
        i = skip_ws(&chars, i);
        if starts_with(&chars, i, "is") {
            i += 2;
        } else if starts_with(&chars, i, "of") {
            i += 2;
        } else {
            from = at + 1;
            continue;
        }
        i = skip_ws(&chars, i);
        if let Some((value, _)) = read_digits(&chars, i) {
            return Some(value);
        }
        from = at + 1;
    }
    None
}

// -- the counted patterns ---------------------------------

/// `"estimated_tokens"\s*:\s*(\d+)`, case-sensitive.
fn counted_estimated_tokens_json(message: &str) -> Option<u64> {
    let chars: Vec<char> = message.chars().collect();
    let at = find_sub(&chars, "\"estimated_tokens\"", false)?;
    let mut i = skip_ws(&chars, at + "\"estimated_tokens\"".chars().count());
    i = expect(&chars, i, ':')?;
    i = skip_ws(&chars, i);
    read_digits(&chars, i).map(|(value, _)| value)
}

/// `messages (?:are|resulted in) (?:about\s+)?(\d+)\s*tokens`,
/// case-insensitive.
fn counted_messages_are_tokens(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let mut from = 0;
    while let Some(at) = find_from(&chars, "messages ", from) {
        let mut i = at + "messages ".chars().count();
        if starts_with(&chars, i, "are") {
            i += "are".chars().count();
        } else if starts_with(&chars, i, "resulted in") {
            i += "resulted in".chars().count();
        } else {
            from = at + 1;
            continue;
        }
        i = skip_ws(&chars, i);
        if starts_with(&chars, i, "about") {
            i = skip_ws(&chars, i + "about".chars().count());
        }
        if let Some((value, after)) = read_digits(&chars, i) {
            let tail = skip_ws(&chars, after);
            if starts_with(&chars, tail, "tokens") {
                return Some(value);
            }
        }
        from = at + 1;
    }
    None
}

/// `requested (?:about\s+)?(\d+)\s*tokens`,
/// case-insensitive.
fn counted_requested_tokens(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let mut from = 0;
    while let Some(at) = find_from(&chars, "requested", from) {
        let mut i = skip_ws(&chars, at + "requested".chars().count());
        if starts_with(&chars, i, "about") {
            i = skip_ws(&chars, i + "about".chars().count());
        }
        if let Some((value, after)) = read_digits(&chars, i) {
            let tail = skip_ws(&chars, after);
            if starts_with(&chars, tail, "tokens") {
                return Some(value);
            }
        }
        from = at + 1;
    }
    None
}

/// `prompt is too long:\s*(\d+)\s*tokens`,
/// case-insensitive.
fn counted_prompt_is_too_long(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let at = find_sub(&chars, "prompt is too long:", true)?;
    let i = skip_ws(&chars, at + "prompt is too long:".chars().count());
    let (value, after) = read_digits(&chars, i)?;
    let tail = skip_ws(&chars, after);
    if starts_with(&chars, tail, "tokens") {
        Some(value)
    } else {
        None
    }
}

/// `input token count\s*\((\d+)\)`, case-insensitive.
fn counted_input_token_count(message: &str) -> Option<u64> {
    let chars: Vec<char> = lower_chars(message);
    let at = find_sub(&chars, "input token count", true)?;
    let mut i = skip_ws(&chars, at + "input token count".chars().count());
    i = expect(&chars, i, '(')?;
    let (value, after) = read_digits(&chars, i)?;
    expect(&chars, after, ')')?;
    Some(value)
}

// -- scanner helpers --------------------------------------

fn lower_chars(message: &str) -> Vec<char> {
    message.to_lowercase().chars().collect()
}

fn starts_with(chars: &[char], at: usize, needle: &str) -> bool {
    let needle: Vec<char> = needle.chars().collect();
    chars.len() >= at + needle.len() && chars[at..at + needle.len()] == needle[..]
}

fn find_sub(chars: &[char], needle: &str, _lowered: bool) -> Option<usize> {
    find_from(chars, needle, 0)
}

fn find_from(chars: &[char], needle: &str, from: usize) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    if needle.is_empty() || chars.len() < needle.len() {
        return None;
    }
    let mut i = from;
    while i + needle.len() <= chars.len() {
        if chars[i..i + needle.len()] == needle[..] {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn skip_ws(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn expect(chars: &[char], i: usize, want: char) -> Option<usize> {
    if chars.get(i) == Some(&want) {
        Some(i + 1)
    } else {
        None
    }
}

fn read_digits(chars: &[char], i: usize) -> Option<(u64, usize)> {
    let mut value: u64 = 0;
    let mut at = i;
    while at < chars.len() && chars[at].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add(chars[at] as u64 - '0' as u64);
        at += 1;
    }
    if at == i {
        None
    } else {
        Some((value, at))
    }
}

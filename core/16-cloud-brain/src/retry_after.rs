//! Reading a door's Retry-After ask, the original's
//! ProviderRetryAfter.kt shape: an explicit delay only,
//! never a reset time inferred from a generic 429.
//!
//! Three sources, in the retrier's order: the `Retry-After`
//! HTTP header (a plain seconds number, or an RFC 1123 date
//! converted to seconds from now), then the JSON body keys
//! `retry_after_seconds` / `retryAfterSeconds` searched
//! recursively through `error`, `metadata`, and `details`
//! to depth 4, then the in-stream failure field (the shell
//! carries that one itself; it lands in the same field of
//! the step outcome). A value counts only when it is
//! finite, non-negative, and at most one year of seconds.

use serde_json::Value;

/// The largest Retry-After value that counts, in seconds:
/// one year, the original's bound.
pub const MAX_RETRY_AFTER_SECONDS: f64 = 31_536_000.0;

/// Depth cap for the recursive body search.
const MAX_DEPTH: u32 = 4;

/// One seconds value from its text form: finite, in
/// `0..=MAX_RETRY_AFTER_SECONDS`, rounded up. `None` when
/// the text is not such a number.
fn retry_seconds(text: &str) -> Option<u64> {
    let v: f64 = text.trim().parse().ok()?;
    if v.is_finite() && (0.0..=MAX_RETRY_AFTER_SECONDS).contains(&v) {
        Some(v.ceil() as u64)
    } else {
        None
    }
}

/// The body's Retry-After, searched from the top-level
/// object: the two key spellings first, then recursively
/// through `error`, `metadata`, and `details` to depth 4.
/// A JSON number value counts the same as its text form.
pub fn body_retry_after_seconds(body: &str) -> Option<u64> {
    let v: Value = serde_json::from_str(body).ok()?;
    search(&v, 0)
}

fn search(value: &Value, depth: u32) -> Option<u64> {
    if depth > MAX_DEPTH {
        return None;
    }
    let obj = value.as_object()?;
    for key in ["retry_after_seconds", "retryAfterSeconds"] {
        if let Some(field) = obj.get(key) {
            let text = match field {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            };
            if let Some(seconds) = text.and_then(|t| retry_seconds(&t)) {
                return Some(seconds);
            }
        }
    }
    for key in ["error", "metadata", "details"] {
        if let Some(inner) = obj.get(key) {
            if let Some(seconds) = search(inner, depth + 1) {
                return Some(seconds);
            }
        }
    }
    None
}

/// The header's Retry-After: a plain seconds number, or an
/// RFC 1123 date (`Wed, 21 Oct 2015 07:28:00 GMT`)
/// converted to seconds from `now_ms` (never negative).
/// `None` when the header carries neither form, or a date
/// more than a year out.
pub fn header_retry_after_seconds(value: &str, now_ms: i64) -> Option<u64> {
    let trimmed = value.trim();
    if let Some(seconds) = retry_seconds(trimmed) {
        return Some(seconds);
    }
    let deadline_ms = parse_rfc1123_ms(trimmed)?;
    let diff = (deadline_ms - now_ms).max(0) as f64 / 1000.0;
    if diff <= MAX_RETRY_AFTER_SECONDS {
        Some(diff.ceil() as u64)
    } else {
        None
    }
}

/// Parse an RFC 1123 date to epoch milliseconds. The day
/// of week name is skipped, not checked, matching the
/// original's formatter behavior. `None` on any field
/// that does not parse or is out of range.
fn parse_rfc1123_ms(text: &str) -> Option<i64> {
    // "Wed, 21 Oct 2015 07:28:00 GMT"
    let after_comma = text.split_once(',').map(|(_, rest)| rest.trim())?;
    let mut parts = after_comma.split_whitespace();
    let day: i64 = parts.next()?.parse().ok()?;
    let month = match parts.next()? {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i64 = parts.next()?.parse().ok()?;
    let time = parts.next()?;
    let mut hms = time.split(':');
    let hour: i64 = hms.next()?.parse().ok()?;
    let minute: i64 = hms.next()?.parse().ok()?;
    let second: i64 = hms.next()?.parse().ok()?;
    if !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000)
}

/// Days since 1970-01-01 for a civil date (Howard
/// Hinnant's algorithm, public domain arithmetic).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_top_level_keys_both_spellings() {
        assert_eq!(
            body_retry_after_seconds(r#"{"retry_after_seconds": 25}"#),
            Some(25)
        );
        assert_eq!(
            body_retry_after_seconds(r#"{"retryAfterSeconds": "7"}"#),
            Some(7)
        );
        assert_eq!(
            body_retry_after_seconds(r#"{"retry_after_seconds": 2.5}"#),
            Some(3)
        );
    }

    #[test]
    fn body_search_recurses_through_named_objects() {
        let body = r#"{"error":{"metadata":{"details":{"retry_after_seconds": 9}}}}"#;
        assert_eq!(body_retry_after_seconds(body), Some(9));
        // Past depth 4 the search stops.
        let deep =
            r#"{"error":{"error":{"error":{"error":{"error":{"retry_after_seconds": 9}}}}}}"#;
        assert_eq!(body_retry_after_seconds(deep), None);
    }

    #[test]
    fn body_rejects_out_of_range_and_junk() {
        assert_eq!(
            body_retry_after_seconds(r#"{"retry_after_seconds": -1}"#),
            None
        );
        assert_eq!(
            body_retry_after_seconds(r#"{"retry_after_seconds": 99999999}"#),
            None
        );
        assert_eq!(body_retry_after_seconds("not json"), None);
        assert_eq!(body_retry_after_seconds(r#"{"other": 5}"#), None);
    }

    #[test]
    fn header_plain_seconds() {
        assert_eq!(header_retry_after_seconds("10", 0), Some(10));
        assert_eq!(header_retry_after_seconds(" 3.2 ", 0), Some(4));
        assert_eq!(header_retry_after_seconds("-5", 0), None);
        assert_eq!(header_retry_after_seconds("soon", 0), None);
    }

    #[test]
    fn header_rfc1123_date() {
        // Wed, 21 Oct 2015 07:28:00 GMT is 1445412480 s.
        let now_ms = 1_445_412_480_000 - 60_000;
        assert_eq!(
            header_retry_after_seconds("Wed, 21 Oct 2015 07:28:00 GMT", now_ms),
            Some(60)
        );
        // A date in the past is zero, never negative.
        assert_eq!(
            header_retry_after_seconds("Wed, 21 Oct 2015 07:28:00 GMT", now_ms + 120_000),
            Some(0)
        );
        assert_eq!(
            header_retry_after_seconds("Wed, 99 Oct 2015 07:28:00 GMT", 0),
            None
        );
        assert_eq!(header_retry_after_seconds("21 Oct 2015", 0), None);
    }
}

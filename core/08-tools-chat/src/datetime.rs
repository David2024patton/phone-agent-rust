//! The datetime tool: date and time math by hand, using the
//! days from civil algorithm. No date library.
//!
//! Actions, picked by the "action" argument:
//! now: the phone time, formatted in UTC and in the phone zone.
//! add: an ISO date or datetime plus an amount and a unit
//! (days, hours, or minutes).
//! diff: the span between two ISO dates or datetimes.
//! weekday: the weekday name of an ISO date.

use serde_json::Value;

use crate::host::IntentHost;
use crate::tools::ChatToolOutcome;

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Days from the civil date (Howard Hinnant's algorithm).
/// Day 0 is 1970-01-01.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// The civil date for a day count from 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// The weekday name for a day count from 1970-01-01, which
/// was a Thursday.
pub fn weekday_name(days: i64) -> &'static str {
    let index = (days + 4).rem_euclid(7) as usize;
    WEEKDAYS[index]
}

/// A parsed ISO date or datetime, as seconds from the epoch
/// plus the pieces it was written with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsoMoment {
    /// Seconds since 1970-01-01 00:00:00, in the written zone.
    pub epoch_seconds: i64,
    /// True when the input carried a time of day.
    pub has_time: bool,
}

/// Parse an ISO date (2026-12-20) or datetime
/// (2026-12-20T15:04 or 2026-12-20 15:04:05). A trailing Z or
/// numeric offset is accepted and ignored: the value is read
/// as written.
pub fn parse_iso(text: &str) -> Result<IsoMoment, String> {
    let text = text.trim();
    let (date_part, time_part) = match text.split_once(['T', ' ']) {
        Some((d, t)) => (d, Some(t)),
        None => (text, None),
    };
    let mut date = date_part.split('-');
    let year: i64 = date
        .next()
        .and_then(|p| p.parse().ok())
        .ok_or_else(|| format!("The date {text} could not be read."))?;
    let month: u32 = date
        .next()
        .and_then(|p| p.parse().ok())
        .ok_or_else(|| format!("The date {text} could not be read."))?;
    let day: u32 = date
        .next()
        .and_then(|p| p.parse().ok())
        .ok_or_else(|| format!("The date {text} could not be read."))?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return Err(format!("The date {text} is not a real calendar date."));
    }
    let days = days_from_civil(year, month, day);
    let mut seconds = days * 86_400;
    let mut has_time = false;
    if let Some(time) = time_part {
        let time = time.trim_end_matches('Z');
        let time = match time.find(['+', '-']) {
            // Cut a trailing numeric zone offset, but not the
            // minus signs of the date (already split off).
            Some(idx) if idx > 0 => &time[..idx],
            _ => time,
        };
        let mut parts = time.split(':');
        let hour: i64 = parts
            .next()
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| format!("The time in {text} could not be read."))?;
        let minute: i64 = parts
            .next()
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| format!("The time in {text} could not be read."))?;
        let second: i64 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) {
            return Err(format!("The time in {text} is not a real time of day."));
        }
        seconds += hour * 3600 + minute * 60 + second;
        has_time = true;
    }
    Ok(IsoMoment {
        epoch_seconds: seconds,
        has_time,
    })
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Format epoch milliseconds as a plain sentence piece in a
/// zone offset: "Sunday, December 20, 2026 at 3:04 PM".
pub fn format_epoch_ms(epoch_ms: i64, offset_minutes: i32) -> String {
    let shifted = epoch_ms + i64::from(offset_minutes) * 60_000;
    format_epoch_seconds(shifted.div_euclid(1000))
}

/// Format epoch seconds as "Sunday, December 20, 2026 at
/// 3:04 PM", in the zone the seconds are already shifted to.
pub fn format_epoch_seconds(epoch_seconds: i64) -> String {
    let days = epoch_seconds.div_euclid(86_400);
    let secs = epoch_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs / 3600;
    let minute = (secs % 3600) / 60;
    let (hour12, ampm) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!(
        "{}, {} {}, {} at {}:{:02} {}",
        weekday_name(days),
        MONTHS[(month - 1) as usize],
        day,
        year,
        hour12,
        minute,
        ampm
    )
}

/// Format epoch seconds as an ISO date or datetime.
pub fn format_iso(epoch_seconds: i64, with_time: bool) -> String {
    let days = epoch_seconds.div_euclid(86_400);
    let secs = epoch_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    if with_time {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            year,
            month,
            day,
            secs / 3600,
            (secs % 3600) / 60,
            secs % 60
        )
    } else {
        format!("{year:04}-{month:02}-{day:02}")
    }
}

/// Run the datetime tool.
pub fn run(arguments: &Value, host: &dyn IntentHost) -> ChatToolOutcome {
    let Some(action) = arguments.get("action").and_then(Value::as_str) else {
        return ChatToolOutcome::error(
            "The datetime tool needs an action: now, add, diff, or weekday.",
        );
    };
    match action {
        "now" => run_now(host),
        "add" => run_add(arguments),
        "diff" => run_diff(arguments),
        "weekday" => run_weekday(arguments),
        other => ChatToolOutcome::error(format!(
            "The datetime action {other} is not known. Use now, add, diff, or weekday."
        )),
    }
}

fn run_now(host: &dyn IntentHost) -> ChatToolOutcome {
    match host.phone_time() {
        Ok(time) => {
            let utc = format_epoch_ms(time.epoch_ms, 0);
            let local = format_epoch_ms(time.epoch_ms, time.offset_minutes);
            ChatToolOutcome::ok(format!(
                "The phone time is {local} ({}) which is {utc} UTC.",
                time.zone
            ))
        }
        Err(reason) => ChatToolOutcome::error(reason),
    }
}

fn run_add(arguments: &Value) -> ChatToolOutcome {
    let Some(date_text) = arguments.get("date").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The add action needs a date to start from.");
    };
    let Some(amount) = arguments.get("amount").and_then(Value::as_i64) else {
        return ChatToolOutcome::error("The add action needs an amount to add.");
    };
    let Some(unit) = arguments.get("unit").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The add action needs a unit: days, hours, or minutes.");
    };
    let unit_seconds = match unit {
        "days" => 86_400,
        "hours" => 3_600,
        "minutes" => 60,
        other => {
            return ChatToolOutcome::error(format!(
                "The unit {other} is not known. Use days, hours, or minutes."
            ))
        }
    };
    match parse_iso(date_text) {
        Ok(moment) => {
            let result = moment.epoch_seconds + amount * unit_seconds;
            ChatToolOutcome::ok(format!(
                "{} plus {} {} is {} ({}).",
                date_text,
                amount,
                unit,
                format_iso(result, moment.has_time),
                format_epoch_seconds(result)
            ))
        }
        Err(reason) => ChatToolOutcome::error(reason),
    }
}

fn run_diff(arguments: &Value) -> ChatToolOutcome {
    let (Some(start_text), Some(end_text)) = (
        arguments.get("start").and_then(Value::as_str),
        arguments.get("end").and_then(Value::as_str),
    ) else {
        return ChatToolOutcome::error("The diff action needs a start and an end date.");
    };
    let start = match parse_iso(start_text) {
        Ok(m) => m,
        Err(reason) => return ChatToolOutcome::error(reason),
    };
    let end = match parse_iso(end_text) {
        Ok(m) => m,
        Err(reason) => return ChatToolOutcome::error(reason),
    };
    let span = end.epoch_seconds - start.epoch_seconds;
    let sign = if span < 0 { " earlier, a span of" } else { "" };
    let span = span.abs();
    let days = span / 86_400;
    let hours = (span % 86_400) / 3_600;
    let minutes = (span % 3_600) / 60;
    ChatToolOutcome::ok(format!(
        "{end_text} is{sign} {days} days, {hours} hours, and {minutes} minutes from {start_text}."
    ))
}

fn run_weekday(arguments: &Value) -> ChatToolOutcome {
    let Some(date_text) = arguments.get("date").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The weekday action needs a date.");
    };
    match parse_iso(date_text) {
        Ok(moment) => {
            let days = moment.epoch_seconds.div_euclid(86_400);
            ChatToolOutcome::ok(format!("{date_text} is a {}.", weekday_name(days)))
        }
        Err(reason) => ChatToolOutcome::error(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;

    #[test]
    fn known_weekdays() {
        // 2026-12-20 is a Sunday.
        let moment = parse_iso("2026-12-20").unwrap();
        assert_eq!(
            weekday_name(moment.epoch_seconds.div_euclid(86_400)),
            "Sunday"
        );
        // 1970-01-01 was a Thursday.
        assert_eq!(weekday_name(0), "Thursday");
        // 2000-01-01 was a Saturday.
        let moment = parse_iso("2000-01-01").unwrap();
        assert_eq!(
            weekday_name(moment.epoch_seconds.div_euclid(86_400)),
            "Saturday"
        );
        // 2024-02-29 was a Thursday.
        let moment = parse_iso("2024-02-29").unwrap();
        assert_eq!(
            weekday_name(moment.epoch_seconds.div_euclid(86_400)),
            "Thursday"
        );
    }

    #[test]
    fn civil_round_trip_on_edges() {
        for (y, m, d) in [
            (1970, 1, 1),
            (2024, 2, 29),
            (2023, 2, 28),
            (2026, 12, 31),
            (2027, 1, 1),
            (1900, 3, 1),
            (2000, 2, 29),
        ] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d), "{y}-{m}-{d}");
        }
    }

    #[test]
    fn invalid_dates_are_refused() {
        assert!(parse_iso("2023-02-29").is_err());
        assert!(parse_iso("2026-13-01").is_err());
        assert!(parse_iso("2026-04-31").is_err());
        assert!(parse_iso("not a date").is_err());
        assert!(parse_iso("2026-12-20T25:00").is_err());
    }

    #[test]
    fn add_crosses_month_and_leap_edges() {
        let host = FakeHost::new();
        let out = run(
            &serde_json::json!({"action": "add", "date": "2026-01-31", "amount": 1, "unit": "days"}),
            &host,
        );
        assert!(out.text.contains("2026-02-01"), "{}", out.text);
        let out = run(
            &serde_json::json!({"action": "add", "date": "2024-02-28", "amount": 1, "unit": "days"}),
            &host,
        );
        assert!(out.text.contains("2024-02-29"), "{}", out.text);
        let out = run(
            &serde_json::json!({"action": "add", "date": "2026-12-20T23:30:00", "amount": 2, "unit": "hours"}),
            &host,
        );
        assert!(out.text.contains("2026-12-21T01:30:00"), "{}", out.text);
        let out = run(
            &serde_json::json!({"action": "add", "date": "2026-12-20", "amount": -1, "unit": "days"}),
            &host,
        );
        assert!(out.text.contains("2026-12-19"), "{}", out.text);
    }

    #[test]
    fn diff_reports_days_and_hours() {
        let host = FakeHost::new();
        let out = run(
            &serde_json::json!({"action": "diff", "start": "2026-12-20", "end": "2026-12-25"}),
            &host,
        );
        assert!(out.text.contains("5 days, 0 hours"), "{}", out.text);
        let out = run(
            &serde_json::json!({"action": "diff", "start": "2026-12-20T00:00", "end": "2026-12-21T12:30"}),
            &host,
        );
        assert!(
            out.text.contains("1 days, 12 hours, and 30 minutes"),
            "{}",
            out.text
        );
    }

    #[test]
    fn weekday_action_and_now_action() {
        let host = FakeHost::new();
        let out = run(
            &serde_json::json!({"action": "weekday", "date": "2026-12-20"}),
            &host,
        );
        assert_eq!(out.text, "2026-12-20 is a Sunday.");
        let out = run(&serde_json::json!({"action": "now"}), &host);
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("America/New_York"), "{}", out.text);
        assert!(out.text.contains("UTC"), "{}", out.text);
    }
}

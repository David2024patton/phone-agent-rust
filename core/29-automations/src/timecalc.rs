//! Calendar math for schedules, in local time. The
//! caller passes the epoch instant and the device's UTC
//! offset in seconds; everything here is pure arithmetic
//! on those two values, so tests can pin any moment.
//! This mirrors core/29-standing-jobs timecalc on
//! purpose: at the 0.36.53 join the two modules share
//! one calendar, and keeping the same shapes and the
//! same test pins makes that join a move, not a rewrite.
//!
//! Weekday indexes run Monday 0 to Sunday 6. Day counts
//! run from 1970-01-01, which was a Thursday.

use crate::model::AutoSchedule;

/// Weekday names by index, Monday first.
pub const WEEKDAY_NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Month names by month number minus one.
pub const MONTH_NAMES: [&str; 12] = [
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

/// Milliseconds in one day.
pub const DAY_MS: i64 = 86_400_000;

/// Milliseconds in one hour.
pub const HOUR_MS: i64 = 3_600_000;

/// The local day count and the milliseconds into the
/// local day for an epoch instant under a UTC offset.
pub fn local_parts(now_ms: i64, utc_offset_secs: i64) -> (i64, i64) {
    let local = now_ms + utc_offset_secs * 1000;
    let day = local.div_euclid(DAY_MS);
    (day, local.rem_euclid(DAY_MS))
}

/// The weekday index (Monday 0) of a day count.
pub fn weekday_of(day: i64) -> u8 {
    // Day 0, 1970-01-01, was a Thursday, index 3.
    (day + 3).rem_euclid(7) as u8
}

/// The epoch instant of a local day at a minute of day,
/// under a UTC offset.
pub fn instant_of(day: i64, minute_of_day: u32, utc_offset_secs: i64) -> i64 {
    day * DAY_MS + i64::from(minute_of_day) * 60_000 - utc_offset_secs * 1000
}

/// A clock time in plain words: "8:00 AM", "12:30 PM".
pub fn clock_words(minute_of_day: u32) -> String {
    let minute_of_day = minute_of_day % 1440;
    let hour24 = minute_of_day / 60;
    let minute = minute_of_day % 60;
    let (hour12, suffix) = match hour24 {
        0 => (12, "AM"),
        1..=11 => (hour24, "AM"),
        12 => (12, "PM"),
        _ => (hour24 - 12, "PM"),
    };
    format!("{hour12}:{minute:02} {suffix}")
}

/// A date in plain words: "Monday, December 28".
pub fn date_words(day: i64) -> String {
    let (_year, month, dom) = civil_from_days(day);
    format!(
        "{}, {} {}",
        WEEKDAY_NAMES[weekday_of(day) as usize],
        MONTH_NAMES[(month - 1) as usize],
        dom
    )
}

/// An instant in plain words, local: "Monday, December
/// 28 at 8:00 AM".
pub fn instant_words(at_ms: i64, utc_offset_secs: i64) -> String {
    let (day, into) = local_parts(at_ms, utc_offset_secs);
    let minute = (into / 60_000) as u32;
    format!("{} at {}", date_words(day), clock_words(minute))
}

/// Civil date from a day count, Howard Hinnant's
/// algorithm, the same one core/08-tools-chat uses.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

/// Whether a daily or weekly schedule fires on the
/// given weekday index (Monday 0 to Sunday 6). Manual,
/// Once, and Hourly fire on no weekday pattern.
pub fn fires_on(schedule: &AutoSchedule, weekday: u8) -> bool {
    match schedule {
        AutoSchedule::Daily { .. } => true,
        AutoSchedule::Weekly { days, .. } => days.contains(&weekday),
        _ => false,
    }
}

/// The minute of day a daily or weekly schedule fires
/// at; 0 for the other kinds.
pub fn minute_of_day(schedule: &AutoSchedule) -> u32 {
    match schedule {
        AutoSchedule::Daily { minute_of_day } => *minute_of_day,
        AutoSchedule::Weekly { minute_of_day, .. } => *minute_of_day,
        _ => 0,
    }
}

/// The most recent instant a daily or weekly schedule
/// fired at, at or before `now_ms`, or None when none
/// has passed in the last eight days.
pub fn latest_daily_weekly(
    schedule: &AutoSchedule,
    now_ms: i64,
    utc_offset_secs: i64,
) -> Option<i64> {
    let (today, _) = local_parts(now_ms, utc_offset_secs);
    for sub in 0..8 {
        let day = today - sub;
        if !fires_on(schedule, weekday_of(day)) {
            continue;
        }
        let at = instant_of(day, minute_of_day(schedule), utc_offset_secs);
        if at <= now_ms {
            return Some(at);
        }
    }
    None
}

/// The next instant a daily or weekly schedule fires
/// at, strictly after `now_ms`. Searches eight days
/// out, which always covers a weekly schedule.
pub fn next_daily_weekly(schedule: &AutoSchedule, now_ms: i64, utc_offset_secs: i64) -> i64 {
    let (today, _) = local_parts(now_ms, utc_offset_secs);
    for add in 0..8 {
        let day = today + add;
        if !fires_on(schedule, weekday_of(day)) {
            continue;
        }
        let at = instant_of(day, minute_of_day(schedule), utc_offset_secs);
        if at > now_ms {
            return at;
        }
    }
    instant_of(today + 1, minute_of_day(schedule), utc_offset_secs)
}

/// The most recent hourly due instant at or before
/// `now_ms`, for an hourly workflow armed (anchored) at
/// `armed_from_ms`: the anchor plus whole hours. None
/// when the first hour has not completed yet, matching
/// the original's next time of save plus one hour.
pub fn latest_hourly(armed_from_ms: i64, now_ms: i64) -> Option<i64> {
    if now_ms < armed_from_ms + HOUR_MS {
        return None;
    }
    let elapsed = now_ms - armed_from_ms;
    Some(armed_from_ms + (elapsed / HOUR_MS) * HOUR_MS)
}

/// The next hourly due instant strictly after `now_ms`.
pub fn next_hourly(armed_from_ms: i64, now_ms: i64) -> i64 {
    if now_ms < armed_from_ms + HOUR_MS {
        return armed_from_ms + HOUR_MS;
    }
    let elapsed = now_ms - armed_from_ms;
    armed_from_ms + (elapsed / HOUR_MS + 1) * HOUR_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-26 is a Saturday. 07:00 EST is 12:00 UTC.
    const SAT_0700_EST: i64 = 1_798_286_400_000;
    const EST: i64 = -5 * 3600;

    #[test]
    fn weekday_math() {
        assert_eq!(weekday_of(0), 3);
        let (day, _) = local_parts(SAT_0700_EST, EST);
        assert_eq!(WEEKDAY_NAMES[weekday_of(day) as usize], "Saturday");
        assert_eq!(date_words(day), "Saturday, December 26");
        assert_eq!(
            instant_words(SAT_0700_EST, EST),
            "Saturday, December 26 at 7:00 AM"
        );
    }

    #[test]
    fn clock_words_read_plainly() {
        assert_eq!(clock_words(0), "12:00 AM");
        assert_eq!(clock_words(8 * 60), "8:00 AM");
        assert_eq!(clock_words(12 * 60 + 30), "12:30 PM");
        assert_eq!(clock_words(13 * 60 + 5), "1:05 PM");
    }

    #[test]
    fn daily_latest_and_next() {
        let s = AutoSchedule::Daily { minute_of_day: 480 };
        assert_eq!(
            latest_daily_weekly(&s, SAT_0700_EST, EST),
            Some(SAT_0700_EST - 23 * HOUR_MS)
        );
        assert_eq!(
            next_daily_weekly(&s, SAT_0700_EST, EST),
            SAT_0700_EST + HOUR_MS
        );
    }

    #[test]
    fn weekly_skips_other_days() {
        let s = AutoSchedule::Weekly {
            minute_of_day: 480,
            days: vec![0],
        };
        assert_eq!(
            next_daily_weekly(&s, SAT_0700_EST, EST),
            SAT_0700_EST + 2 * DAY_MS + HOUR_MS
        );
        assert_eq!(
            latest_daily_weekly(&s, SAT_0700_EST, EST),
            Some(SAT_0700_EST - 5 * DAY_MS + HOUR_MS)
        );
    }

    #[test]
    fn hourly_anchor_math() {
        let anchor = SAT_0700_EST;
        assert_eq!(latest_hourly(anchor, anchor + 30 * 60_000), None);
        assert_eq!(next_hourly(anchor, anchor), anchor + HOUR_MS);
        let later = anchor + 2 * HOUR_MS + 10 * 60_000;
        assert_eq!(latest_hourly(anchor, later), Some(anchor + 2 * HOUR_MS));
        assert_eq!(next_hourly(anchor, later), anchor + 3 * HOUR_MS);
    }
}

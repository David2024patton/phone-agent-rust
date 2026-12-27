//! Period windows in the original's shape: Today,
//! 1 week, 1 month, Lifetime. A dated window runs from
//! local midnight at the start of the first day through
//! local midnight after the last day, where local time
//! is UTC plus the offset the shell passes in. Lifetime
//! is unbounded. Day counts come from the named
//! settings in core/01-config through [`UsageConfig`];
//! a count under 1 falls back to the original's length
//! for that period, never to an empty window.

use crate::model::UsageConfig;

/// One screen period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// The Today period.
    Today,
    /// The 1 week period.
    Week,
    /// The 1 month period.
    Month,
    /// The Lifetime period.
    Lifetime,
}

impl Period {
    /// The wire key the shell sends.
    pub fn key(self) -> &'static str {
        match self {
            Period::Today => "today",
            Period::Week => "week",
            Period::Month => "month",
            Period::Lifetime => "lifetime",
        }
    }

    /// The label in the original's words.
    pub fn label(self) -> &'static str {
        match self {
            Period::Today => "Today",
            Period::Week => "1 week",
            Period::Month => "1 month",
            Period::Lifetime => "Lifetime",
        }
    }

    /// Parse a wire key; an unknown key reads as the
    /// original's default period, 1 week.
    pub fn from_key(key: &str) -> Period {
        match key {
            "today" => Period::Today,
            "month" => Period::Month,
            "lifetime" => Period::Lifetime,
            _ => Period::Week,
        }
    }

    /// The day count for a dated period from the named
    /// settings, with the original's lengths as the
    /// fallback for a value under 1. Lifetime has none.
    fn days(self, cfg: &UsageConfig) -> Option<i64> {
        let (value, fallback) = match self {
            Period::Today => (cfg.today_days, 1),
            Period::Week => (cfg.week_days, 7),
            Period::Month => (cfg.month_days, 30),
            Period::Lifetime => return None,
        };
        Some(if value >= 1 { value } else { fallback })
    }
}

/// One period's window in epoch milliseconds:
/// `since_ms` inclusive, `until_ms` exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// Window start, inclusive.
    pub since_ms: i64,
    /// Window end, exclusive.
    pub until_ms: i64,
}

impl Window {
    /// Whether an instant falls in the window. An
    /// instant of 0 or earlier is undated: it counts
    /// only in the unbounded Lifetime window, never in
    /// a dated one, so undated activity is never
    /// attributed to a recent period it may not
    /// belong to.
    pub fn contains(&self, ms: i64) -> bool {
        if ms <= 0 {
            return self.since_ms <= 0 && self.until_ms == i64::MAX;
        }
        ms >= self.since_ms && ms < self.until_ms
    }
}

const DAY_MS: i64 = 86_400_000;

/// The window for `period` anchored at `now_ms`, with
/// local time at UTC plus `tz_offset_minutes`.
pub fn window_for(
    period: Period,
    now_ms: i64,
    tz_offset_minutes: i64,
    cfg: &UsageConfig,
) -> Window {
    let Some(days) = period.days(cfg) else {
        return Window {
            since_ms: 0,
            until_ms: i64::MAX,
        };
    };
    let offset_ms = tz_offset_minutes.saturating_mul(60_000);
    let local_now = now_ms.saturating_add(offset_ms);
    let local_day_start = local_now.div_euclid(DAY_MS).saturating_mul(DAY_MS);
    let since_local = local_day_start.saturating_sub((days - 1).saturating_mul(DAY_MS));
    let until_local = local_day_start.saturating_add(DAY_MS);
    Window {
        since_ms: since_local.saturating_sub(offset_ms),
        until_ms: until_local.saturating_sub(offset_ms),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> UsageConfig {
        UsageConfig::default()
    }

    #[test]
    fn lifetime_is_unbounded_and_holds_undated_instants() {
        let w = window_for(Period::Lifetime, 1_700_000_000_000, 0, &cfg());
        assert_eq!(w.since_ms, 0);
        assert_eq!(w.until_ms, i64::MAX);
        assert!(w.contains(0));
        assert!(w.contains(1_700_000_000_000));
    }

    #[test]
    fn today_at_utc_is_the_calendar_day() {
        // 2026-12-27 13:51 UTC in ms.
        let now = 1_798_000_000_000_i64;
        let w = window_for(Period::Today, now, 0, &cfg());
        let day_start = now.div_euclid(DAY_MS) * DAY_MS;
        assert_eq!(w.since_ms, day_start);
        assert_eq!(w.until_ms, day_start + DAY_MS);
        assert!(w.contains(now));
        assert!(!w.contains(day_start - 1));
        assert!(!w.contains(0));
    }

    #[test]
    fn week_covers_seven_local_days_with_a_negative_offset() {
        // UTC-5 (EST): local midnight is 05:00 UTC. Local time
        // is UTC plus the signed offset, so the local reading
        // of the window start is since_ms - 300 * 60_000; the
        // earlier form of this assertion added the offset
        // magnitude instead and double-counted the 5 hours.
        let now = 1_798_000_000_000_i64;
        let w = window_for(Period::Week, now, -300, &cfg());
        assert_eq!(w.until_ms - w.since_ms, 7 * DAY_MS);
        assert_eq!((w.since_ms - 300 * 60_000) % DAY_MS, 0);
        assert!(w.contains(now));
    }

    #[test]
    fn week_covers_seven_local_days_with_a_positive_offset() {
        // UTC+5:30: local midnight is 18:30 UTC the day
        // before. The local reading of the window start is
        // since_ms + 330 * 60_000 (the signed offset again).
        let now = 1_798_000_000_000_i64;
        let w = window_for(Period::Week, now, 330, &cfg());
        assert_eq!(w.until_ms - w.since_ms, 7 * DAY_MS);
        assert_eq!((w.since_ms + 330 * 60_000) % DAY_MS, 0);
        assert!(w.contains(now));
    }

    #[test]
    fn month_covers_thirty_days_and_bad_counts_fall_back() {
        let now = 1_798_000_000_000_i64;
        let w = window_for(Period::Month, now, 0, &cfg());
        assert_eq!(w.until_ms - w.since_ms, 30 * DAY_MS);
        let bad = UsageConfig {
            week_days: 0,
            ..UsageConfig::default()
        };
        let w2 = window_for(Period::Week, now, 0, &bad);
        assert_eq!(w2.until_ms - w2.since_ms, 7 * DAY_MS);
    }

    #[test]
    fn keys_and_labels_match_the_original() {
        assert_eq!(Period::from_key("today"), Period::Today);
        assert_eq!(Period::from_key("nonsense"), Period::Week);
        assert_eq!(Period::Month.label(), "1 month");
        assert_eq!(Period::Lifetime.key(), "lifetime");
    }
}

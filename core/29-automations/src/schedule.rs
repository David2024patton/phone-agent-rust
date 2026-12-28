//! Schedule words, the due rule, and next-due reads.
//!
//! The due rule is the standing jobs due rule, widened
//! to the original's schedule kinds: a workflow comes
//! due when its latest scheduled instant has passed, the
//! workflow is enabled, the workflow was armed before
//! that instant, and no run has covered that instant
//! yet. There is no background execution: a due workflow
//! is found when the app runs and checks, and it starts
//! then, as a sequence of ordinary agent runs. A workflow
//! that came due while the app was closed is late, and
//! its run record says so in plain words.

use crate::model::{AutoSchedule, Workflow};
use crate::timecalc;

/// The schedule in plain words, the way the workflow
/// list shows it: "Manual only", "Once, Monday, December
/// 28 at 8:00 AM", "Every hour", "Daily at 8:00 AM", or
/// "Every Monday and Wednesday at 8:00 AM".
pub fn schedule_words(schedule: &AutoSchedule, utc_offset_secs: i64) -> String {
    match schedule {
        AutoSchedule::Manual => "Manual only".to_owned(),
        AutoSchedule::Once { at_ms } => {
            format!("Once, {}", timecalc::instant_words(*at_ms, utc_offset_secs))
        }
        AutoSchedule::Hourly => "Every hour".to_owned(),
        AutoSchedule::Daily { minute_of_day } => {
            format!("Daily at {}", timecalc::clock_words(*minute_of_day))
        }
        AutoSchedule::Weekly {
            minute_of_day,
            days,
        } => {
            let names: Vec<&str> = days
                .iter()
                .map(|d| timecalc::WEEKDAY_NAMES[*d as usize % 7])
                .collect();
            format!(
                "Every {} at {}",
                join_words(&names),
                timecalc::clock_words(*minute_of_day)
            )
        }
    }
}

/// Join plain words the English way: "a", "a and b",
/// "a, b, and c". The same helper standing jobs carries.
pub fn join_words(parts: &[&str]) -> String {
    match parts.len() {
        0 => String::new(),
        1 => parts[0].to_owned(),
        2 => format!("{} and {}", parts[0], parts[1]),
        _ => {
            let mut out = parts[..parts.len() - 1].join(", ");
            out.push_str(", and ");
            out.push_str(parts[parts.len() - 1]);
            out
        }
    }
}

/// The latest scheduled instant at or before `now_ms`
/// for this workflow's schedule, or None when no
/// scheduled instant has passed since arming. Manual
/// workflows never come due.
pub fn latest_due(workflow: &Workflow, now_ms: i64, utc_offset_secs: i64) -> Option<i64> {
    match &workflow.schedule {
        AutoSchedule::Manual => None,
        AutoSchedule::Once { at_ms } => {
            if *at_ms <= now_ms {
                Some(*at_ms)
            } else {
                None
            }
        }
        AutoSchedule::Hourly => timecalc::latest_hourly(workflow.armed_from_ms, now_ms),
        AutoSchedule::Daily { .. } | AutoSchedule::Weekly { .. } => {
            timecalc::latest_daily_weekly(&workflow.schedule, now_ms, utc_offset_secs)
        }
    }
}

/// Whether the workflow is due at `now_ms`, and for
/// which scheduled instant. See the module notes for
/// the rule.
pub fn due_at(workflow: &Workflow, now_ms: i64, utc_offset_secs: i64) -> Option<i64> {
    if !workflow.enabled {
        return None;
    }
    let latest = latest_due(workflow, now_ms, utc_offset_secs)?;
    if latest < workflow.armed_from_ms {
        return None;
    }
    if let Some(covered) = workflow.last_covered_ms {
        if covered >= latest {
            return None;
        }
    }
    Some(latest)
}

/// The next instant this workflow comes due, strictly
/// after `now_ms`, or None for a manual workflow, a
/// once workflow whose instant has passed or is already
/// covered, and a paused workflow.
pub fn next_due(workflow: &Workflow, now_ms: i64, utc_offset_secs: i64) -> Option<i64> {
    if !workflow.enabled {
        return None;
    }
    match &workflow.schedule {
        AutoSchedule::Manual => None,
        AutoSchedule::Once { at_ms } => {
            if *at_ms > now_ms && workflow.last_covered_ms.is_none_or(|c| c < *at_ms) {
                Some(*at_ms)
            } else {
                None
            }
        }
        AutoSchedule::Hourly => Some(timecalc::next_hourly(workflow.armed_from_ms, now_ms)),
        AutoSchedule::Daily { .. } | AutoSchedule::Weekly { .. } => Some(
            timecalc::next_daily_weekly(&workflow.schedule, now_ms, utc_offset_secs),
        ),
    }
}

/// The next due instant in plain words, for the list:
/// "today at 8:00 AM", "tomorrow at 8:00 AM", or the
/// full date words further out. Empty when the workflow
/// has no next due.
pub fn next_due_words(workflow: &Workflow, now_ms: i64, utc_offset_secs: i64) -> String {
    let Some(next) = next_due(workflow, now_ms, utc_offset_secs) else {
        return String::new();
    };
    let (today, _) = timecalc::local_parts(now_ms, utc_offset_secs);
    let (day, into) = timecalc::local_parts(next, utc_offset_secs);
    let clock = timecalc::clock_words((into / 60_000) as u32);
    if day == today {
        format!("today at {clock}")
    } else if day == today + 1 {
        format!("tomorrow at {clock}")
    } else {
        timecalc::instant_words(next, utc_offset_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Step;

    const SAT_0700_EST: i64 = 1_798_286_400_000; // 2026-12-26 07:00 EST
    const EST: i64 = -5 * 3600;

    fn workflow(schedule: AutoSchedule, armed_from_ms: i64) -> Workflow {
        Workflow {
            id: "wf-1".to_owned(),
            name: "W".to_owned(),
            steps: vec![Step::Prompt {
                text: "do it".to_owned(),
            }],
            schedule,
            enabled: true,
            created_ms: armed_from_ms,
            armed_from_ms,
            last_covered_ms: None,
            last_run: None,
        }
    }

    #[test]
    fn words_read_plainly() {
        assert_eq!(schedule_words(&AutoSchedule::Manual, EST), "Manual only");
        assert_eq!(schedule_words(&AutoSchedule::Hourly, EST), "Every hour");
        assert_eq!(
            schedule_words(&AutoSchedule::Daily { minute_of_day: 480 }, EST),
            "Daily at 8:00 AM"
        );
        assert_eq!(
            schedule_words(
                &AutoSchedule::Weekly {
                    minute_of_day: 480,
                    days: vec![0, 2]
                },
                EST
            ),
            "Every Monday and Wednesday at 8:00 AM"
        );
        assert_eq!(
            schedule_words(
                &AutoSchedule::Once {
                    at_ms: SAT_0700_EST + timecalc::DAY_MS
                },
                EST
            ),
            "Once, Sunday, December 27 at 7:00 AM"
        );
    }

    #[test]
    fn due_rule_covers_each_kind() {
        // Daily 8:00 armed yesterday at 7:00: at 7:00
        // today it is due for yesterday's 8:00 (armed
        // before it, not yet covered), the standing jobs
        // rule. Once that instant is covered, today's
        // 8:00 is the due instant when it passes.
        let daily = workflow(
            AutoSchedule::Daily { minute_of_day: 480 },
            SAT_0700_EST - timecalc::DAY_MS,
        );
        assert_eq!(
            due_at(&daily, SAT_0700_EST, EST),
            Some(SAT_0700_EST - 23 * timecalc::HOUR_MS)
        );
        let mut daily = daily.clone();
        daily.last_covered_ms = Some(SAT_0700_EST - 23 * timecalc::HOUR_MS);
        assert_eq!(due_at(&daily, SAT_0700_EST, EST), None);
        let at_eight = SAT_0700_EST + timecalc::HOUR_MS;
        assert_eq!(due_at(&daily, at_eight, EST), Some(at_eight));
        // Covered: the same instant never fires twice.
        let mut covered = daily.clone();
        covered.last_covered_ms = Some(at_eight);
        assert_eq!(due_at(&covered, at_eight + 1000, EST), None);
        // Paused: never due.
        let mut paused = daily.clone();
        paused.enabled = false;
        assert_eq!(due_at(&paused, at_eight, EST), None);
        // Armed after the instant: never fires for it.
        let late_armed = workflow(AutoSchedule::Daily { minute_of_day: 480 }, at_eight + 1000);
        assert_eq!(due_at(&late_armed, at_eight + 2000, EST), None);
    }

    #[test]
    fn once_and_hourly_due() {
        let once = workflow(
            AutoSchedule::Once {
                at_ms: SAT_0700_EST + 5000,
            },
            SAT_0700_EST,
        );
        assert_eq!(due_at(&once, SAT_0700_EST, EST), None);
        assert_eq!(
            due_at(&once, SAT_0700_EST + 5000, EST),
            Some(SAT_0700_EST + 5000)
        );
        let hourly = workflow(AutoSchedule::Hourly, SAT_0700_EST);
        assert_eq!(due_at(&hourly, SAT_0700_EST + 30 * 60_000, EST), None);
        assert_eq!(
            due_at(&hourly, SAT_0700_EST + timecalc::HOUR_MS, EST),
            Some(SAT_0700_EST + timecalc::HOUR_MS)
        );
        let manual = workflow(AutoSchedule::Manual, SAT_0700_EST);
        assert_eq!(
            due_at(&manual, SAT_0700_EST + 99 * timecalc::DAY_MS, EST),
            None
        );
    }

    #[test]
    fn next_due_words_are_plain() {
        let daily = workflow(
            AutoSchedule::Daily { minute_of_day: 480 },
            SAT_0700_EST - timecalc::DAY_MS,
        );
        assert_eq!(
            next_due_words(&daily, SAT_0700_EST, EST),
            "today at 8:00 AM"
        );
        let at_eight = SAT_0700_EST + timecalc::HOUR_MS;
        assert_eq!(next_due_words(&daily, at_eight, EST), "tomorrow at 8:00 AM");
        let manual = workflow(AutoSchedule::Manual, SAT_0700_EST);
        assert_eq!(next_due_words(&manual, SAT_0700_EST, EST), "");
    }
}

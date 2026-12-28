//! The pure brief assembly: due check, since the last
//! brief filtering, line building, caps, and speech text.
//!
//! Clock free: the shell passes the local date, the
//! local minutes of day, and the current time in
//! milliseconds in. Every refusal or fallback is a plain
//! words note on the log callback, never a panic and
//! never a silent guess.

use pa_approvals::ActionClass;

use crate::model::{Brief, BriefInputs, RunFact};
use crate::schedule::StandingJobs;

/// The brief time used when the named setting does not
/// parse. Matches the core/01-config default.
pub const DEFAULT_BRIEF_TIME: &str = "07:30";

/// The brief's slice of the named settings, built by the
/// caller from core/01-config so this crate stays free
/// of a config dependency, the approvals crate pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BriefConfig {
    /// The `assistant_brief_enabled` switch.
    pub enabled: bool,
    /// The `assistant_brief_time` setting, "HH:MM".
    pub brief_time: String,
    /// The `assistant_brief_max_runs` cap.
    pub max_runs: u32,
    /// The `assistant_brief_max_approval_kinds` cap.
    pub max_approval_kinds: u32,
}

/// Parse an "HH:MM" clock time into minutes of day.
/// Anything else is None: the caller falls back to the
/// named default and logs the fallback, never guesses.
pub fn parse_brief_time(text: &str) -> Option<u32> {
    let (hour, minute) = text.trim().split_once(':')?;
    if hour.len() > 2 || minute.len() != 2 {
        return None;
    }
    let hour: u32 = hour.parse().ok()?;
    let minute: u32 = minute.parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(hour * 60 + minute)
}

/// Whether a brief is due at this local time: the switch
/// is on and the brief time has been reached or crossed
/// today. A brief time that does not parse falls back to
/// [`DEFAULT_BRIEF_TIME`] with a note on the log.
pub fn brief_due(config: &BriefConfig, minutes_of_day: u32, log: &dyn Fn(&str)) -> bool {
    if !config.enabled {
        return false;
    }
    let due_at = parse_brief_time(&config.brief_time).unwrap_or_else(|| {
        log(&format!(
            "brief: the assistant_brief_time setting {:?} does not parse, using {DEFAULT_BRIEF_TIME}",
            config.brief_time
        ));
        parse_brief_time(DEFAULT_BRIEF_TIME).unwrap_or(450)
    });
    minutes_of_day >= due_at
}

/// The outcome word the brief names one run state with.
/// Live states are not outcomes and return None: a run
/// still going is not a brief fact.
fn outcome_word(state: &str) -> Option<&'static str> {
    match state {
        "done" => Some("finished"),
        "failed" => Some("failed"),
        "stopped" => Some("stopped"),
        "interrupted" => Some("interrupted"),
        _ => None,
    }
}

/// One run's brief line: named with its outcome, and an
/// interrupted run named with its last step.
fn run_line(run: &RunFact, outcome: &str) -> String {
    if outcome == "interrupted" && run.last_step > 0 {
        format!(
            "Run {} was interrupted at step {}.",
            run.run_id, run.last_step
        )
    } else {
        format!("Run {} {outcome}.", run.run_id)
    }
}

/// The plain label for one waiting ask kind: the action
/// class word with its underscores spaced, a plan ask
/// named as a plan, and an unstamped record named as a
/// plain approval. Class words are validated against
/// core/12-approvals so a word the ladder never issued
/// cannot leak onto the card as if it were a kind.
fn kind_label(kind: &str) -> String {
    if kind.is_empty() {
        return "approval".to_owned();
    }
    if kind == "plan" {
        return "plan approval".to_owned();
    }
    match serde_json::from_str::<ActionClass>(&format!("\"{kind}\"")) {
        Ok(class) => class.as_str().replace('_', " "),
        Err(_) => "approval".to_owned(),
    }
}

/// Assemble one brief from the gathered inputs. `today`
/// is the shell's local date as "YYYY-MM-DD", `now_ms`
/// the current time, and `last_brief_ms` the store
/// watermark (0 when no brief has ever been assembled).
/// The caller decides due-ness first (see [`brief_due`])
/// and owns saving the result (see `store`).
pub fn assemble(
    inputs: &BriefInputs,
    jobs: &dyn StandingJobs,
    config: &BriefConfig,
    today: &str,
    now_ms: i64,
    last_brief_ms: i64,
    log: &dyn Fn(&str),
) -> Brief {
    let pal_name = if inputs.pal_name.trim().is_empty() {
        log("brief: no active Pro, the brief speaks as Alpha83");
        "Alpha83".to_owned()
    } else {
        inputs.pal_name.trim().to_owned()
    };

    // Runs since the last brief, newest first as stored,
    // outcomes only. A run that ended exactly at the
    // watermark was in that brief and is not repeated.
    let mut run_lines: Vec<String> = Vec::new();
    let mut total_runs = 0usize;
    for run in &inputs.runs {
        let Some(outcome) = outcome_word(&run.state) else {
            continue;
        };
        if run.ended_ms <= last_brief_ms {
            continue;
        }
        total_runs += 1;
        if (run_lines.len() as u32) < config.max_runs.max(1) {
            run_lines.push(run_line(run, outcome));
        }
    }

    let mut lines: Vec<String> = Vec::new();
    if total_runs == 0 {
        lines.push("Runs: nothing finished or was interrupted since the last brief.".to_owned());
    } else {
        lines.extend(run_lines);
        if total_runs > config.max_runs.max(1) as usize {
            let extra = total_runs - config.max_runs.max(1) as usize;
            lines.push(format!("And {extra} more runs since the last brief."));
        }
    }

    // Waiting approvals: counted, and named by kind, with
    // the tools named inside each kind when known.
    if inputs.waiting.is_empty() {
        lines.push("Approvals: nothing is waiting for your answer.".to_owned());
    } else {
        let mut kinds: Vec<(String, Vec<String>)> = Vec::new();
        for ask in &inputs.waiting {
            let label = kind_label(&ask.kind);
            match kinds.iter_mut().find(|(name, _)| *name == label) {
                Some((_, tools)) => {
                    if !ask.tool.is_empty() && !tools.contains(&ask.tool) {
                        tools.push(ask.tool.clone());
                    }
                }
                None => {
                    let tools = if ask.tool.is_empty() {
                        Vec::new()
                    } else {
                        vec![ask.tool.clone()]
                    };
                    kinds.push((label, tools));
                }
            }
        }
        let cap = config.max_approval_kinds.max(1) as usize;
        let named: Vec<String> = kinds
            .iter()
            .take(cap)
            .map(|(label, tools)| {
                if tools.is_empty() {
                    label.clone()
                } else {
                    format!("{label} ({})", tools.join(", "))
                }
            })
            .collect();
        let mut line = format!(
            "Approvals: {} waiting: {}.",
            inputs.waiting.len(),
            named.join(", ")
        );
        if kinds.len() > cap {
            line = format!(
                "Approvals: {} waiting: {}, and {} more kinds.",
                inputs.waiting.len(),
                named.join(", "),
                kinds.len() - cap
            );
        }
        lines.push(line);
    }

    lines.push(jobs.brief_line(today, last_brief_ms));

    let empty = total_runs == 0 && inputs.waiting.is_empty();
    if empty {
        lines.insert(
            0,
            "Nothing new since the last brief, and nothing is waiting.".to_owned(),
        );
    }

    let speech_text = format!(
        "Morning brief for {today}, from {pal_name}. {}",
        lines.join(" ")
    );
    log(&format!(
        "brief: assembled for {today}: {total_runs} run(s), {} waiting approval(s), empty {empty}",
        inputs.waiting.len()
    ));
    Brief {
        date: today.to_owned(),
        pal_name,
        lines,
        speech_text,
        starters: inputs.starters.clone(),
        empty,
        assembled_ms: now_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WaitingAsk;
    use crate::schedule::PlaybookSchedule;

    fn config() -> BriefConfig {
        BriefConfig {
            enabled: true,
            brief_time: "07:30".to_owned(),
            max_runs: 8,
            max_approval_kinds: 6,
        }
    }

    fn no_log(_: &str) {}

    #[test]
    fn brief_time_parsing_and_due_check() {
        assert_eq!(parse_brief_time("07:30"), Some(450));
        assert_eq!(parse_brief_time("0:00"), Some(0));
        assert_eq!(parse_brief_time("23:59"), Some(1439));
        assert_eq!(parse_brief_time("24:00"), None);
        assert_eq!(parse_brief_time("7:60"), None);
        assert_eq!(parse_brief_time("morning"), None);
        let cfg = config();
        assert!(!brief_due(&cfg, 449, &no_log));
        assert!(brief_due(&cfg, 450, &no_log));
        assert!(brief_due(&cfg, 1439, &no_log));
        let off = BriefConfig {
            enabled: false,
            ..config()
        };
        assert!(!brief_due(&off, 1439, &no_log));
        let bad = BriefConfig {
            brief_time: "whenever".to_owned(),
            ..config()
        };
        assert!(!brief_due(&bad, 449, &no_log));
        assert!(brief_due(&bad, 450, &no_log));
    }

    #[test]
    fn seeded_gate_brief_names_runs_and_the_waiting_count() {
        // The spec gate: seeded run records, a waiting
        // approval, and the brief time crossed.
        let inputs = BriefInputs {
            pal_name: "Scout".to_owned(),
            starters: vec!["Check my week".to_owned()],
            runs: vec![
                RunFact {
                    run_id: "r2".to_owned(),
                    state: "interrupted".to_owned(),
                    ended_ms: 2_000,
                    last_step: 4,
                    interrupted_note: "The app stopped during step 4.".to_owned(),
                },
                RunFact {
                    run_id: "r1".to_owned(),
                    state: "done".to_owned(),
                    ended_ms: 1_500,
                    last_step: 0,
                    interrupted_note: String::new(),
                },
                RunFact {
                    run_id: "r0".to_owned(),
                    state: "done".to_owned(),
                    ended_ms: 500,
                    last_step: 0,
                    interrupted_note: String::new(),
                },
                RunFact {
                    run_id: "r3".to_owned(),
                    state: "running".to_owned(),
                    ended_ms: 2_500,
                    last_step: 0,
                    interrupted_note: String::new(),
                },
            ],
            waiting: vec![WaitingAsk {
                kind: "world_acting".to_owned(),
                tool: "send_message".to_owned(),
            }],
            playbooks: vec!["Week check".to_owned()],
        };
        let jobs = PlaybookSchedule {
            playbook_names: inputs.playbooks.clone(),
        };
        let brief = assemble(
            &inputs,
            &jobs,
            &config(),
            "2026-12-26",
            3_000,
            1_000,
            &no_log,
        );
        assert!(!brief.empty);
        assert_eq!(brief.date, "2026-12-26");
        assert_eq!(brief.pal_name, "Scout");
        assert!(
            brief.lines.iter().any(|l| l == "Run r1 finished."),
            "{:?}",
            brief.lines
        );
        assert!(
            brief
                .lines
                .iter()
                .any(|l| l == "Run r2 was interrupted at step 4."),
            "{:?}",
            brief.lines
        );
        // r0 ended before the watermark and r3 is still
        // live: neither is a brief fact.
        assert!(
            !brief.lines.iter().any(|l| l.contains("r0")),
            "{:?}",
            brief.lines
        );
        assert!(
            !brief.lines.iter().any(|l| l.contains("r3")),
            "{:?}",
            brief.lines
        );
        assert!(
            brief
                .lines
                .iter()
                .any(|l| l.contains("Approvals: 1 waiting")
                    && l.contains("world acting")
                    && l.contains("send_message")),
            "{:?}",
            brief.lines
        );
        assert!(
            brief.lines.iter().any(|l| l.contains("none scheduled")),
            "{:?}",
            brief.lines
        );
        assert_eq!(brief.starters, vec!["Check my week".to_owned()]);
        assert!(
            brief.speech_text.contains("from Scout"),
            "{}",
            brief.speech_text
        );
        assert!(
            brief.speech_text.contains("Run r1 finished."),
            "{}",
            brief.speech_text
        );
    }

    #[test]
    fn empty_store_shows_an_honest_empty_brief() {
        let inputs = BriefInputs {
            pal_name: "Scout".to_owned(),
            starters: Vec::new(),
            runs: Vec::new(),
            waiting: Vec::new(),
            playbooks: Vec::new(),
        };
        let jobs = PlaybookSchedule {
            playbook_names: Vec::new(),
        };
        let brief = assemble(&inputs, &jobs, &config(), "2026-12-26", 3_000, 0, &no_log);
        assert!(brief.empty);
        assert_eq!(
            brief.lines[0],
            "Nothing new since the last brief, and nothing is waiting."
        );
        assert!(brief
            .lines
            .iter()
            .any(|l| l.contains("nothing finished or was interrupted")));
        assert!(brief
            .lines
            .iter()
            .any(|l| l.contains("nothing is waiting for your answer")));
        // No invented runs, no invented counts.
        assert!(
            !brief.speech_text.contains("Run r"),
            "{}",
            brief.speech_text
        );
    }

    #[test]
    fn run_cap_counts_the_overflow() {
        let runs: Vec<RunFact> = (0..10)
            .map(|i| RunFact {
                run_id: format!("r{i}"),
                state: "done".to_owned(),
                ended_ms: 2_000 + i,
                last_step: 0,
                interrupted_note: String::new(),
            })
            .collect();
        let inputs = BriefInputs {
            pal_name: String::new(),
            starters: Vec::new(),
            runs,
            waiting: Vec::new(),
            playbooks: Vec::new(),
        };
        let jobs = PlaybookSchedule {
            playbook_names: Vec::new(),
        };
        let brief = assemble(&inputs, &jobs, &config(), "2026-12-26", 9_999, 0, &no_log);
        assert_eq!(brief.pal_name, "Alpha83");
        assert!(brief
            .lines
            .iter()
            .any(|l| l == "And 2 more runs since the last brief."));
    }
}

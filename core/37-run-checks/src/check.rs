//! The app facing API: run the enabled packs over a set
//! of changed files and shape the result for the run
//! record.
//!
//! [`check_files`] is a pure function. The caller reads
//! the files (this crate never touches the filesystem),
//! passes their snapshots in, and gets a [`CheckReport`]
//! back: the pass or fail read at the caller's severity
//! threshold, counts by severity, the findings and
//! refusals, the engine stats, and the one line
//! verification text the run summary shows. Diagnostics
//! ride the `log` closure, the same shape
//! core/26-output-rules uses; [`check_files_plain`] is
//! the no-log variant.

use serde::{Deserialize, Serialize};

use crate::config::CheckConfig;
use crate::evaluate;
use crate::packs;
use crate::types::{
    EngineFinding, EvalRequest, Refusal, Rule, SnapFile, Snapshot, Stats, SCHEMA_VERSION,
};

/// Finding counts grouped by severity word. Severities
/// the engine does not name (anything outside low,
/// medium, high, critical) land in `other`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeverityCounts {
    pub low: usize,
    pub medium: usize,
    pub high: usize,
    pub critical: usize,
    pub other: usize,
}

impl SeverityCounts {
    /// Total findings across every bucket.
    pub fn total(&self) -> usize {
        self.low + self.medium + self.high + self.critical + self.other
    }

    fn add(&mut self, severity: &str) {
        match severity_rank(severity) {
            1 => self.low += 1,
            2 => self.medium += 1,
            3 => self.high += 1,
            4 => self.critical += 1,
            _ => self.other += 1,
        }
    }

    fn at_or_above(&self, threshold_rank: u8) -> usize {
        let mut n = 0;
        if threshold_rank <= 1 {
            n += self.low;
        }
        if threshold_rank <= 2 {
            n += self.medium;
        }
        if threshold_rank <= 3 {
            n += self.high;
        }
        if threshold_rank <= 4 {
            n += self.critical;
        }
        n
    }
}

/// The shaped result of one check run, ready to store in
/// the run record and to render on the checks screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckReport {
    /// True when at least one pack was requested, so the
    /// engine actually ran. An empty pack list reports
    /// `ran: false` and the plain passed line.
    pub ran: bool,
    /// True when any finding ranks at or above the fail
    /// severity threshold.
    pub failed: bool,
    /// Counts over every finding, before the record cap.
    pub counts: SeverityCounts,
    /// The findings, capped at the config's
    /// `max_findings_in_record`. Counts are computed
    /// before this cap, so they can exceed its length.
    pub findings: Vec<EngineFinding>,
    /// Rules the engine declined to evaluate, with the
    /// reason for each.
    pub refusals: Vec<Refusal>,
    /// Deterministic engine statistics.
    pub stats: Stats,
    /// The one line verification text for the run
    /// summary. Shapes are pinned in the crate tests.
    pub verification_line: String,
}

/// Severity rank: low 1, medium 2, high 3, critical 4,
/// anything else 0. Matching is case insensitive and
/// ignores surrounding whitespace.
pub fn severity_rank(severity: &str) -> u8 {
    match severity.trim().to_ascii_lowercase().as_str() {
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        "critical" => 4,
        _ => 0,
    }
}

/// The rank a fail severity string resolves to. An
/// unrecognized value reads as "high", the settled
/// default, so a bad stored value fails closed at the
/// usual threshold instead of at rank 0 (which would fail
/// every run) or rank 5 (which would pass everything).
pub fn fail_threshold_rank(fail_severity: &str) -> u8 {
    let rank = severity_rank(fail_severity);
    if rank == 0 {
        severity_rank("high")
    } else {
        rank
    }
}

/// Build the verification line from the counts, the fail
/// read, and the threshold rank. See the crate tests for
/// the pinned shapes.
fn verification_line(counts: &SeverityCounts, failed: bool, threshold_rank: u8) -> String {
    if failed {
        let mut parts: Vec<String> = Vec::new();
        for (word, n) in [
            ("critical", counts.critical),
            ("high", counts.high),
            ("medium", counts.medium),
            ("low", counts.low),
        ] {
            if severity_rank(word) >= threshold_rank && n > 0 {
                parts.push(format!("{n} {word}"));
            }
        }
        format!("Checks failed · {}", parts.join(", "))
    } else if counts.total() > 0 {
        let total = counts.total();
        if total == 1 {
            "Checks passed · 1 finding".to_string()
        } else {
            format!("Checks passed · {total} findings")
        }
    } else {
        "Checks passed".to_string()
    }
}

/// Truncate file content to at most `max_bytes` on a
/// character boundary, and keep `size_bytes` honest.
fn cap_file(mut file: SnapFile, max_bytes: usize) -> SnapFile {
    if file.content.len() > max_bytes {
        let mut end = max_bytes;
        while end > 0 && !file.content.is_char_boundary(end) {
            end -= 1;
        }
        file.content.truncate(end);
    }
    file.size_bytes = file.content.len();
    file
}

/// Run the packs named in `pack_ids` over `files` and
/// shape the report. `fail_severity` is one of low,
/// medium, high, critical; anything else reads as high.
/// `log` receives one line per refusal and one summary
/// line, through the caller's diagnostic channel.
pub fn check_files(
    files: Vec<SnapFile>,
    pack_ids: &[String],
    fail_severity: &str,
    config: &CheckConfig,
    log: &dyn Fn(&str),
) -> CheckReport {
    let threshold_rank = fail_threshold_rank(fail_severity);

    let mut rules: Vec<Rule> = Vec::new();
    for pack_id in pack_ids {
        rules.extend(packs::pack_rules(pack_id));
    }

    let capped_files: Vec<SnapFile> = files
        .into_iter()
        .take(config.max_files_per_run)
        .map(|f| cap_file(f, config.max_file_bytes))
        .collect();

    let request = EvalRequest {
        schema_version: SCHEMA_VERSION.to_string(),
        snapshot: Snapshot {
            schema_version: SCHEMA_VERSION.to_string(),
            run_id: String::new(),
            target_kind: String::new(),
            files: capped_files,
            http: None,
            manifests: None,
        },
        rules,
        config: Some(config.engine_config()),
    };
    let result = evaluate(&request);

    let mut counts = SeverityCounts::default();
    for finding in &result.findings {
        counts.add(&finding.severity);
    }
    let failed = counts.at_or_above(threshold_rank) > 0;
    let line = verification_line(&counts, failed, threshold_rank);

    for refusal in &result.refusals {
        log(&format!(
            "run checks: rule {} refused: {}",
            refusal.rule_id, refusal.reason
        ));
    }
    log(&format!(
        "run checks: {} ({} findings, {} rules evaluated, {} refusals)",
        line,
        counts.total(),
        result.stats.rules_evaluated,
        result.refusals.len()
    ));

    let mut findings = result.findings;
    findings.truncate(config.max_findings_in_record);

    CheckReport {
        ran: !pack_ids.is_empty(),
        failed,
        counts,
        findings,
        refusals: result.refusals,
        stats: result.stats,
        verification_line: line,
    }
}

/// [`check_files`] without a diagnostics sink, mirroring
/// the plain and with-log pair in pa-output-rules.
pub fn check_files_plain(
    files: Vec<SnapFile>,
    pack_ids: &[String],
    fail_severity: &str,
    config: &CheckConfig,
) -> CheckReport {
    check_files(files, pack_ids, fail_severity, config, &|_| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(low: usize, medium: usize, high: usize, critical: usize) -> SeverityCounts {
        SeverityCounts {
            low,
            medium,
            high,
            critical,
            other: 0,
        }
    }

    #[test]
    fn severity_ranks_are_the_settled_ladder() {
        assert_eq!(severity_rank("low"), 1);
        assert_eq!(severity_rank("medium"), 2);
        assert_eq!(severity_rank("high"), 3);
        assert_eq!(severity_rank("critical"), 4);
        assert_eq!(severity_rank("blocker"), 0);
        assert_eq!(severity_rank(""), 0);
        assert_eq!(severity_rank(" High "), 3);
    }

    #[test]
    fn unrecognized_fail_severity_reads_as_high() {
        assert_eq!(fail_threshold_rank("low"), 1);
        assert_eq!(fail_threshold_rank("medium"), 2);
        assert_eq!(fail_threshold_rank("high"), 3);
        assert_eq!(fail_threshold_rank("critical"), 4);
        assert_eq!(fail_threshold_rank("bogus"), 3);
        assert_eq!(fail_threshold_rank(""), 3);
    }

    #[test]
    fn threshold_edge_is_inclusive() {
        // A finding exactly at the threshold fails the
        // run; one rung below it does not.
        let c = counts(0, 0, 1, 0);
        assert_eq!(c.at_or_above(fail_threshold_rank("high")), 1);
        assert_eq!(c.at_or_above(fail_threshold_rank("critical")), 0);
        let c = counts(1, 1, 0, 0);
        assert_eq!(c.at_or_above(fail_threshold_rank("medium")), 1);
        assert_eq!(c.at_or_above(fail_threshold_rank("low")), 2);
    }

    #[test]
    fn failed_line_lists_at_or_above_threshold_critical_first() {
        let c = counts(3, 5, 2, 1);
        assert_eq!(
            verification_line(&c, true, fail_threshold_rank("high")),
            "Checks failed · 1 critical, 2 high"
        );
        assert_eq!(
            verification_line(&c, true, fail_threshold_rank("critical")),
            "Checks failed · 1 critical"
        );
        assert_eq!(
            verification_line(&c, true, fail_threshold_rank("low")),
            "Checks failed · 1 critical, 2 high, 5 medium, 3 low"
        );
    }

    #[test]
    fn passed_line_shapes_are_pinned() {
        assert_eq!(
            verification_line(&counts(0, 2, 1, 0), false, 3),
            "Checks passed · 3 findings"
        );
        assert_eq!(
            verification_line(&counts(1, 0, 0, 0), false, 3),
            "Checks passed · 1 finding"
        );
        assert_eq!(
            verification_line(&counts(0, 0, 0, 0), false, 3),
            "Checks passed"
        );
    }
}

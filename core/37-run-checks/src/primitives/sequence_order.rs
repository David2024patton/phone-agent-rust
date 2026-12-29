//! The `sequence_order` primitive (spec sections 3 and
//! 3.1): verifies relative ordering of two statement patterns
//! within one file. The rule names a `first_pattern` (the
//! statement that must come first) and a
//! `must_precede_pattern` (the statement it must precede).
//! A finding fires for every first_pattern match that starts
//! after the first must_precede_pattern match: in the seed
//! rule's terms, a /health handler registered after tenant or
//! database middleware exists in the file.

use serde::Deserialize;

use crate::glob::file_selected;
use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, compile_regex, finding, line_of};

#[derive(Debug, Deserialize)]
struct SequenceSpec {
    #[serde(default)]
    file_globs: Vec<String>,
    #[serde(default)]
    exclude_globs: Vec<String>,
    first_pattern: String,
    must_precede_pattern: String,
    #[serde(default)]
    message: String,
}

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: SequenceSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid sequence_order spec: {e}"),
            });
            return;
        }
    };
    let first_re = match compile_regex(&spec.first_pattern, cfg) {
        Ok(r) => r,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("first_pattern: {e}"),
            });
            return;
        }
    };
    let precede_re = match compile_regex(&spec.must_precede_pattern, cfg) {
        Ok(r) => r,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("must_precede_pattern: {e}"),
            });
            return;
        }
    };
    let (per_file_cap, total_cap) = caps(rule, cfg);
    let mut total = 0usize;
    for file in &snap.files {
        if total >= total_cap {
            break;
        }
        if !file_selected(&spec.file_globs, &spec.exclude_globs, &file.path) {
            continue;
        }
        let precede_at = match precede_re.find(&file.content) {
            Some(m) => m.start(),
            None => continue,
        };
        let mut in_file = 0usize;
        for m in first_re.find_iter(&file.content) {
            if in_file >= per_file_cap || total >= total_cap {
                break;
            }
            if m.start() <= precede_at {
                continue;
            }
            let (line, quote) = line_of(&file.content, m.start());
            findings.push(finding(rule, &file.path, line, quote, &spec.message));
            in_file += 1;
            total += 1;
        }
    }
}

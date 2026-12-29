//! The deterministic primitives: the six the spec declares
//! (section 3) plus walker_diff, the dual-viewport primitive
//! added with TODO T-I.17, and ast_taint, the engine v2
//! primitive (section 7, T-I.14). An unknown primitive name
//! is refused by the dispatcher in lib.rs with a named
//! reason, never silently skipped, and each primitive
//! refuses a rule whose spec body does not fit its own shape.

pub mod ast_taint;
pub mod ci_workflow;
pub mod html_dom;
pub mod http_header;
pub mod pattern;
pub mod sequence_order;
pub mod supply_chain;
pub mod walker_diff;

use regex::{Regex, RegexBuilder};

use crate::types::{EngineFinding, ResolvedConfig, Rule};

/// Compile a rule regex under the engine's AST size cap. The
/// regex crate is a finite automaton engine, so a compiled
/// pattern always runs in linear time (spec section 4, ReDoS
/// row); the size cap bounds compile memory.
pub fn compile_regex(pat: &str, cfg: &ResolvedConfig) -> Result<Regex, String> {
    RegexBuilder::new(pat)
        .size_limit(cfg.regex_size_limit_bytes)
        .dfa_size_limit(cfg.regex_size_limit_bytes)
        .build()
        .map_err(|e| format!("regex does not compile under the engine size cap: {e}"))
}

/// The 1-based line number of a byte offset, and the line's
/// text trimmed and capped, for use as a finding quote.
pub fn line_of(content: &str, byte_offset: usize) -> (usize, String) {
    let upto = byte_offset.min(content.len());
    let line_no = content[..upto].bytes().filter(|b| *b == b'\n').count() + 1;
    let start = content[..upto].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let end = content[upto..]
        .find('\n')
        .map(|i| upto + i)
        .unwrap_or(content.len());
    let raw = content[start..end].trim();
    let quote: String = raw.chars().take(300).collect();
    (line_no, quote)
}

/// Build one finding from a rule and a location.
pub fn finding(
    rule: &Rule,
    path: &str,
    line: usize,
    quote: String,
    message: &str,
) -> EngineFinding {
    EngineFinding {
        rule_id: rule.id.clone(),
        checklist_id: rule.checklist_id.clone(),
        lens: rule.lens.clone(),
        severity: rule.severity.clone(),
        title: rule.title.clone(),
        message: message.to_string(),
        path: path.to_string(),
        line,
        quote,
    }
}

/// Per-file and per-rule caps for one rule, resolved against
/// the engine config defaults.
pub fn caps(rule: &Rule, cfg: &ResolvedConfig) -> (usize, usize) {
    (
        rule.limits
            .max_matches_per_file
            .unwrap_or(cfg.max_matches_per_file),
        rule.limits
            .max_total_matches
            .unwrap_or(cfg.max_matches_per_rule),
    )
}

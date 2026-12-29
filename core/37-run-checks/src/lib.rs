//! Module 37-run-checks: the built-in run checks
//! (Phase 16, deterministic layer).
//!
//! A deterministic rule engine that runs on device at
//! zero model tokens over a Code run's changed files. Its
//! result becomes the run's real verification text,
//! replacing the string the model used to supply about
//! its own work.
//!
//! Provenance: this crate is a port of the Critic
//! Workbench deterministic rule engine (the engine crate
//! of David's private Critic Workbench, imported on
//! branch import/critic-workbench-2026-12-28). The wire
//! types, the glob matcher, the eight primitives, the
//! seed rule records, and the eval core below are the
//! workbench engine's, ported whole. The workbench's
//! WASM and C ABI host shells, its CLI harness, its Go
//! server, and its critic panel are not ported: the app
//! calls this engine as a native Rust crate, and the
//! panel stays David's private system.
//!
//! The eval core is a pure function at heart:
//! (snapshot, rules) in, result out. No network, no
//! filesystem, no environment access anywhere in this
//! crate, which is what lets the same code run inside a
//! zero capability sandbox. Everything the app layer
//! needs sits in [`check`]: pack based evaluation over
//! changed files, shaped into a report with a one line
//! verification text. Named limits live in [`config`];
//! no limit is hard coded at a call site. Diagnostics
//! ride the `log` callback the caller passes to
//! [`check::check_files`]; the crate carries no telemetry
//! of its own and no vendor telemetry is involved.

pub mod check;
pub mod config;
pub mod glob;
pub mod packs;
pub mod primitives;
pub mod seeds;
pub mod types;

pub use check::{
    check_files, check_files_plain, fail_threshold_rank, severity_rank, CheckReport, SeverityCounts,
};
pub use config::CheckConfig;

use types::{EngineFinding, EngineResult, EvalRequest, Refusal, Rule, Snapshot, Stats};

/// A primitive evaluator.
type PrimFn = fn(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &types::ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
);

/// Compile-time sorted primitive dispatch table:
/// lookups are a binary search over a const slice.
const PRIMITIVES: &[(&str, PrimFn)] = &[
    ("ast_taint", primitives::ast_taint::eval),
    ("ci_workflow", primitives::ci_workflow::eval),
    ("html_dom", primitives::html_dom::eval),
    ("http_header", primitives::http_header::eval),
    ("pattern", primitives::pattern::eval),
    ("sequence_order", primitives::sequence_order::eval),
    ("supply_chain", primitives::supply_chain::eval),
    ("walker_diff", primitives::walker_diff::eval),
];

/// Primitives the spec declares but this build does not
/// implement. They refuse with a named reason (see
/// evaluate). All six section 3 primitives are implemented
/// as of the workbench engine's release 1.16.0, so the
/// list is empty; it stays as the mechanism for any
/// future declared primitive.
const DECLARED_NOT_IMPLEMENTED: &[&str] = &[];

fn dispatch(primitive: &str) -> Option<PrimFn> {
    PRIMITIVES
        .binary_search_by_key(&primitive, |e| e.0)
        .ok()
        .map(|i| PRIMITIVES[i].1)
}

/// Evaluate a parsed request. Deterministic: findings and
/// refusals are sorted before return, and the stats carry
/// no timings, so identical inputs produce byte identical
/// results on every build.
pub fn evaluate(req: &EvalRequest) -> EngineResult {
    let cfg = req.config.clone().unwrap_or_default().resolved();
    let mut findings: Vec<EngineFinding> = Vec::new();
    let mut refusals: Vec<Refusal> = Vec::new();
    let mut stats = Stats {
        files_scanned: req.snapshot.files.len(),
        ..Stats::default()
    };
    for rule in &req.rules {
        if rule.status != "active" {
            stats.rules_skipped_inactive += 1;
            continue;
        }
        match dispatch(&rule.primitive) {
            Some(f) => {
                stats.rules_evaluated += 1;
                f(rule, &req.snapshot, &cfg, &mut findings, &mut refusals);
            }
            None => {
                let reason = if DECLARED_NOT_IMPLEMENTED.contains(&rule.primitive.as_str()) {
                    format!(
                        "primitive {} is declared in the spec but not implemented in this engine build",
                        rule.primitive
                    )
                } else {
                    format!("unknown primitive {}", rule.primitive)
                };
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason,
                });
            }
        }
    }
    findings.sort_by(|a, b| {
        a.path
            .cmp(&b.path)
            .then(a.line.cmp(&b.line))
            .then(a.rule_id.cmp(&b.rule_id))
            .then(a.quote.cmp(&b.quote))
    });
    refusals.sort_by(|a, b| a.rule_id.cmp(&b.rule_id).then(a.reason.cmp(&b.reason)));
    stats.rules_refused = refusals.len();
    EngineResult {
        schema_version: types::SCHEMA_VERSION.to_string(),
        error: None,
        findings,
        refusals,
        stats,
    }
}

/// The byte level entry point: eval request JSON in,
/// engine result JSON out. A malformed request yields a
/// result with `error` set, never a panic.
pub fn eval_rules_json(input: &[u8]) -> Vec<u8> {
    let result = match serde_json::from_slice::<EvalRequest>(input) {
        Ok(req) => evaluate(&req),
        Err(e) => EngineResult::error(format!("invalid eval request: {e}")),
    };
    serde_json::to_vec(&result).unwrap_or_else(|_| {
        br#"{"schema_version":"1.0","error":"result serialization failed","findings":[],"refusals":[],"stats":{"rules_evaluated":0,"rules_refused":0,"rules_skipped_inactive":0,"files_scanned":0}}"#.to_vec()
    })
}

#[cfg(test)]
mod tests;

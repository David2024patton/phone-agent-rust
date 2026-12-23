//! Module 28-reasoning-cel: the bounded CEL evaluator for
//! custom reasoning mappings (NG10 release R4).
//!
//! One job: parse, bound, cache, and evaluate a reasoning
//! mapping expression against a single string variable,
//! `reasoningLevel`, and convert the result to a JSON
//! object under the original AndroidHarness conversion
//! rules. It is the engine the custom reasoning editor
//! (NG10 release R5) will call at save time, at preview
//! time, and at request build time when a custom config is
//! in play. Nothing calls it in production paths yet, and
//! it changes no app behavior: native reasoning picks never
//! touch it, exactly as in the original, where CEL runs
//! only on the custom path (`llm/Llm.kt`,
//! `llm/ReasoningMapping.kt`).
//!
//! Build-or-adopt, settled by the spike recorded in
//! docs/DRIFT-0.36.18.md: the plan's first choice was the
//! `cel` crate (cel-rust) behind this crate's bounds, but
//! the spike showed three of the original's bounds cannot
//! be enforced around cel-rust 0.10 (its parser overflows
//! the stack and aborts the process on deeply nested
//! input, with no depth option; its evaluator has no
//! comprehension iteration hook; its `matches` compiles
//! regexes at the regex crate's default size, beyond
//! reach). Per the plan's fixed branch rule, this crate is
//! therefore a bounded subset interpreter with the same
//! public surface and the same bounds, enforced in its own
//! parser, evaluator, and converter.
//!
//! The subset: literals (null, bool, int, uint, double,
//! string, bytes), the one variable, list and map
//! construction, indexing and field selection, ternary,
//! equality and ordering comparisons, `in`, logical and
//! arithmetic operators with checked integer math, and the
//! functions `dyn`, `size`, `contains`, `startsWith`,
//! `endsWith`. That covers every expression the original's
//! own machinery produces (the inherited mappings in
//! `llm/ReasoningDefaults.kt`) with room to spare.
//! Comprehensions and regex are not in the language at
//! all, so their bounds (1,000 iterations, 1,000 program
//! size) hold by construction; any expression reaching for
//! them, or for anything else outside the subset, is
//! refused with the original's error prefix rather than
//! evaluated loosely.
//!
//! Safety shape, plainly: the evaluator sees exactly one
//! variable, a string. No app state, no network, no
//! filesystem, no clock, no randomness. Every bound is
//! structural (character counts, parse depth, node count,
//! result size and depth), never a timeout, so no
//! expression can loop, recurse, or allocate without
//! limit, and no watchdog kill exists anywhere in the
//! design. A failing expression fails with a plain reason;
//! it never silently falls back.
//!
//! Diagnostics ride the `log` callback on the `_with_log`
//! entry points, the shape core/03-downloader and
//! core/26-output-rules use: every refusal states its
//! reason through the caller's diagnostics channel. The
//! crate carries no telemetry of its own, like
//! core/25-tools-workspace and core/26-output-rules, and
//! no vendor telemetry is involved anywhere. Every bound
//! is a named constant in [`config`], readable by a
//! dashboard; nothing is hard coded in the machinery.

mod ast;
mod cache;
pub mod config;
mod convert;
mod error;
mod eval;
mod lexer;
mod merge;
mod parser;
mod value;
mod wire;

pub use config::Bounds;
pub use error::MappingError;
pub use merge::merge;
pub use wire::wire_level;

use cache::ProgramCache;
use serde_json::{Map, Value as Json};

static CACHE: ProgramCache = ProgramCache::new();

/// Evaluate a mapping expression at one level and return
/// the JSON object it produces, under the default bounds.
///
/// The level is wire-normalized before it is bound, as the
/// original's evaluate does, so `X-High`, `x_high`, and
/// `EXTRA HIGH` all reach the expression as `xhigh`.
pub fn evaluate(expression: &str, level: &str) -> Result<Map<String, Json>, MappingError> {
    evaluate_with_bounds(expression, level, &Bounds::default())
}

/// [`evaluate`], with the refusal reason also stated
/// through the caller's diagnostics channel.
pub fn evaluate_with_log(
    expression: &str,
    level: &str,
    log: &dyn Fn(&str),
) -> Result<Map<String, Json>, MappingError> {
    let out = evaluate(expression, level);
    if let Err(e) = &out {
        log(&e.to_string());
    }
    out
}

/// Evaluate a mapping expression at one level under
/// explicit bounds.
pub fn evaluate_with_bounds(
    expression: &str,
    level: &str,
    bounds: &Bounds,
) -> Result<Map<String, Json>, MappingError> {
    evaluate_inner(expression, level, bounds).map_err(|e| cut_error(e, bounds))
}

/// Validate a mapping expression by evaluating it against
/// EVERY level in `levels`, under the default bounds: the
/// original validates the effective mapping against every
/// configured level before accepting it, not just the
/// selected one, and so does this. The first failure is
/// the refusal.
pub fn validate(expression: &str, levels: &[&str]) -> Result<(), MappingError> {
    validate_with_bounds(expression, levels, &Bounds::default())
}

/// [`validate`], with the refusal reason also stated
/// through the caller's diagnostics channel.
pub fn validate_with_log(
    expression: &str,
    levels: &[&str],
    log: &dyn Fn(&str),
) -> Result<(), MappingError> {
    let out = validate(expression, levels);
    if let Err(e) = &out {
        log(&e.to_string());
    }
    out
}

/// Validate a mapping expression under explicit bounds.
pub fn validate_with_bounds(
    expression: &str,
    levels: &[&str],
    bounds: &Bounds,
) -> Result<(), MappingError> {
    for level in levels {
        evaluate_with_bounds(expression, level, bounds)?;
    }
    Ok(())
}

fn evaluate_inner(
    expression: &str,
    level: &str,
    bounds: &Bounds,
) -> Result<Map<String, Json>, MappingError> {
    // Both of the original's length checks, before the
    // cache: code points (its CEL option) and UTF-16 units
    // (its Kotlin String.length gate).
    if expression.chars().count() > bounds.max_expression_chars
        || expression.encode_utf16().count() > bounds.max_expression_utf16_units
    {
        return Err(MappingError::new(format!(
            "Mapping must be at most {} characters.",
            thousands(bounds.max_expression_chars)
        )));
    }
    let program = CACHE.get_or_parse(expression, bounds)?;
    let value = eval::eval(&program, &wire_level(level))?;
    let json = convert::to_json(&value, 0, bounds)?;
    let object = match json {
        Json::Object(map) => map,
        _ => {
            return Err(MappingError::new(
                "The CEL expression must return a JSON object.",
            ))
        }
    };
    let serialized =
        serde_json::to_string(&Json::Object(object.clone())).unwrap_or_else(|_| String::new());
    if serialized.encode_utf16().count() > bounds.max_result_chars {
        return Err(MappingError::new("Mapping result is too large."));
    }
    Ok(object)
}

/// Cut an error's inner message to the active error
/// bound, the way the original cuts with `take(500)`.
fn cut_error(error: MappingError, bounds: &Bounds) -> MappingError {
    MappingError::new(MappingError::cut(error.inner(), bounds.max_error_chars))
}

/// 8192 in the original's message is written `8,192`;
/// format bound values the same way.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

//! Critic deterministic rule engine core.
//!
//! A pure function at heart: (TargetSnapshot, RuleSet) JSON
//! bytes in, EngineResult JSON bytes out. No network, no
//! filesystem, no environment access anywhere in the crate,
//! which is what lets the same build run inside the zero
//! capability wazero sandbox on the server (spec sections 2
//! and 4). Two ABI shells sit at the bottom of this file: the
//! wasm shell (alloc, dealloc, eval_rules, seed_rules) on
//! wasm32 builds, and the native C ABI (critic_eval_rules,
//! critic_free_output, spec 2.5) on every other target, which
//! is the snap-on SDK surface of libcritic_engine.so.
//! Everything above the shells is target independent and
//! unit tested natively.

#[cfg(target_arch = "wasm32")]
mod cshim;
pub mod glob;
pub mod primitives;
pub mod seeds;
pub mod types;

use types::{EngineFinding, EngineResult, EvalRequest, Refusal, Rule, Snapshot, Stats};

/// A primitive evaluator.
type PrimFn = fn(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &types::ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
);

/// Compile-time sorted primitive dispatch table (spec 2.3):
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
/// as of release 1.16.0, so the list is empty; it stays as
/// the mechanism for any future declared primitive.
const DECLARED_NOT_IMPLEMENTED: &[&str] = &[];

fn dispatch(primitive: &str) -> Option<PrimFn> {
    PRIMITIVES
        .binary_search_by_key(&primitive, |e| e.0)
        .ok()
        .map(|i| PRIMITIVES[i].1)
}

/// Evaluate a parsed request. Deterministic: findings and
/// refusals are sorted before return, and the stats carry no
/// timings, so the native and wasm builds produce byte
/// identical results for identical inputs (the differential
/// parity gate, spec 2.3).
pub fn evaluate(req: &EvalRequest) -> EngineResult {
    let cfg = req
        .config
        .clone()
        .unwrap_or_default()
        .resolved();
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

/// The byte-level entry point every host uses: eval request
/// JSON in, engine result JSON out. A malformed request
/// yields a result with `error` set, never a panic.
pub fn eval_rules_json(input: &[u8]) -> Vec<u8> {
    let result = match serde_json::from_slice::<EvalRequest>(input) {
        Ok(req) => evaluate(&req),
        Err(e) => EngineResult::error(format!("invalid eval request: {e}")),
    };
    serde_json::to_vec(&result).unwrap_or_else(|_| {
        br#"{"schema_version":"1.0","error":"result serialization failed","findings":[],"refusals":[],"stats":{"rules_evaluated":0,"rules_refused":0,"rules_skipped_inactive":0,"files_scanned":0}}"#.to_vec()
    })
}

// ----------------------------------------------------------------
// WASM ABI shell (spec 2.5), wasm32 builds only. The host
// writes the request into a buffer from alloc, calls
// eval_rules, reads the packed (out_ptr << 32) | out_len
// result, then returns both buffers through dealloc.
// seed_rules exposes the built-in seed pack so the host
// hydrates its rule store from this one source.

#[cfg(target_arch = "wasm32")]
fn leak_bytes(bytes: Vec<u8>) -> u64 {
    let len = bytes.len();
    let mut buf = Vec::<u8>::with_capacity(len);
    buf.extend_from_slice(&bytes);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ((ptr as u64) << 32) | (len as u64)
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn alloc(len: u32) -> u32 {
    let mut buf = Vec::<u8>::with_capacity(len as usize);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr as u32
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn dealloc(ptr: u32, len: u32) {
    if ptr == 0 || len == 0 {
        return;
    }
    unsafe {
        let _ = Vec::from_raw_parts(ptr as *mut u8, 0, len as usize);
    }
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn eval_rules(input_ptr: u32, input_len: u32) -> u64 {
    let input = unsafe { std::slice::from_raw_parts(input_ptr as *const u8, input_len as usize) };
    leak_bytes(eval_rules_json(input))
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn seed_rules() -> u64 {
    leak_bytes(seeds::seed_rules_json().into_bytes())
}

// ----------------------------------------------------------------
// Native C ABI shell (spec 2.5), the snap-on SDK surface of
// libcritic_engine.so / libcritic_engine.a (TODO T-I.20).
// Two functions only: critic_eval_rules evaluates one eval
// request JSON document and hands the caller an owned
// buffer with the EngineResult JSON; critic_free_output
// returns that buffer. The library keeps no state between
// calls and reaches nothing outside the two buffers: no
// filesystem, no network, no environment, the same fail
// closed character as the wasm build. A malformed request
// yields a result with `error` set, never a panic and never
// a null buffer, so a host can always read why.

/// Serializes an engine error result for the C ABI shell,
/// mirroring eval_rules_json's error path.
#[cfg(not(target_arch = "wasm32"))]
fn error_result_bytes(message: &str) -> Vec<u8> {
    let result = EngineResult::error(message.to_string());
    serde_json::to_vec(&result).unwrap_or_else(|_| {
        br#"{"schema_version":"1.0","error":"result serialization failed","findings":[],"refusals":[],"stats":{"rules_evaluated":0,"rules_refused":0,"rules_skipped_inactive":0,"files_scanned":0}}"#.to_vec()
    })
}

/// Evaluates one eval request JSON document (spec 2.5).
///
/// # Safety
/// `input_ptr` must point to `input_len` readable bytes (it
/// may be null only when `input_len` is 0), and `out_len`
/// must point to writable memory for one `usize`. On return
/// `*out_len` holds the result length and the returned
/// buffer is owned by the caller, who must return it through
/// critic_free_output with the same length. The function
/// returns null only when `out_len` is null, because then
/// the result length has nowhere to go.
#[cfg(not(target_arch = "wasm32"))]
#[no_mangle]
pub extern "C" fn critic_eval_rules(
    input_ptr: *const u8,
    input_len: usize,
    out_len: *mut usize,
) -> *mut u8 {
    if out_len.is_null() {
        return std::ptr::null_mut();
    }
    let out = if input_ptr.is_null() && input_len > 0 {
        error_result_bytes("invalid eval request: null input pointer with nonzero length")
    } else if input_len == 0 {
        eval_rules_json(&[])
    } else {
        let input = unsafe { std::slice::from_raw_parts(input_ptr, input_len) };
        eval_rules_json(input)
    };
    let len = out.len();
    if len == 0 {
        unsafe { *out_len = 0 };
        return std::ptr::null_mut();
    }
    // into_boxed_slice drops any excess capacity, so the
    // allocation behind the pointer is exactly len bytes and
    // critic_free_output can rebuild the Vec from (ptr, len).
    let mut boxed = out.into_boxed_slice();
    let ptr = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    unsafe { *out_len = len };
    ptr
}

/// Returns a buffer handed out by critic_eval_rules.
///
/// # Safety
/// `ptr` and `len` must be exactly a pair critic_eval_rules
/// returned, and the buffer must not be used after this
/// call. A null pointer or a zero length is a no-op.
#[cfg(not(target_arch = "wasm32"))]
#[no_mangle]
pub extern "C" fn critic_free_output(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    unsafe {
        let _ = Vec::from_raw_parts(ptr, len, len);
    }
}

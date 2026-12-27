//! Module 18-provider-router: David's router. Hands a
//! conversation to the next model when a free model hits
//! its limit or fails, seamlessly, under the guardrails in
//! PLAN.md section 10.
//!
//! Phase 2 router core: the pure-Rust decision half. The
//! shell owns the HTTP calls; this crate owns the walk:
//!
//! - `candidate`: one door on the shelf, as candidate JSON.
//! - `outcome`: what the shell reports after an attempt,
//!   and the router's reading of what kind it was.
//! - `decision`: one decision, rendered as decision JSON.
//! - `session`: the per-turn state machine (`begin`,
//!   `report`, `backoff_snapshot`) the shell drives.
//! - `config`: the router's named settings as JSON, for
//!   the timeouts and delays the shell must honor.
//!
//! The rules, in one place: quota exhaustion switches at
//! once and takes the whole provider out for the session;
//! an ordinary rate limit retries the same door a bounded
//! number of times first; a failure after the first token
//! is never switched or resent; a refusal is the content,
//! not the door, and fails at once; a candidate whose
//! window cannot hold the conversation is never attempted;
//! switches per turn are capped, and past the shelf the
//! turn falls to the on-device model, and only then to a
//! plain surface message. Every step writes a trail line.
//!
//! All thresholds are named settings in pa-config
//! (`router_*`), never literals here.

mod candidate;
pub mod chain;
mod config;
mod decision;
mod outcome;
mod session;

pub use candidate::Candidate;
pub use chain::{apply_chain_json, chain_from_settings, chain_json, FallbackChain};
pub use config::config_json;
pub use session::{BackoffMap, RouterSession};

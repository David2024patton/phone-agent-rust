//! Module 18-provider-router: David's router. Hands a conversation
//! to the next model when a free model hits its limit or fails,
//! seamlessly, under the guardrails in PLAN.md section 10.
//!
//! Phase 0 scaffold. This crate is an empty shell that names the
//! module, its job, and its place in the flow. Behavior lands one
//! module at a time, each behind its switch in 01-config, each with
//! diagnostics, lint gates, and telemetry from birth.

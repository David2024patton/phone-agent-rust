//! The `walker_diff` primitive (TODO T-I.17): dual-viewport
//! divergence on money routes. The host's fetch-layer walker
//! fetches checkout, billing, login, and payment-signalling
//! routes twice, once under a desktop presentation and once
//! under a mobile one, and records the script surface items
//! the mobile response carried that the desktop response did
//! not (the snapshot http block's walker_diffs). This
//! primitive promotes each such item to a finding: a script
//! or injected node served only to mobile visitors of a money
//! route is the mobile-cloaked skimmer pattern (the November
//! 2026 Magecart WebRTC skimmer activated only on mobile at
//! checkout).
//!
//! The primitive judges the recorded diff only. It cannot
//! see cloaking keyed on real touch events or rendered
//! viewport state, because the fetch layer that produced the
//! diff cannot send or observe those; that limit belongs to
//! the capture, and the seed rule's message does not claim
//! past it.

use serde::Deserialize;

use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, finding};

#[derive(Debug, Deserialize)]
struct WalkerDiffSpec {
    /// Item kinds in scope (script_src, script_inline,
    /// iframe_src). Empty means every kind.
    #[serde(default)]
    kinds: Vec<String>,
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
    let spec: WalkerDiffSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid walker_diff spec: {e}"),
            });
            return;
        }
    };
    let http = match &snap.http {
        Some(h) => h,
        None => return,
    };
    let (per_diff_cap, total_cap) = caps(rule, cfg);
    let mut total = 0usize;
    for diff in &http.walker_diffs {
        if total >= total_cap {
            break;
        }
        let mut in_diff = 0usize;
        for item in &diff.mobile_only {
            if in_diff >= per_diff_cap || total >= total_cap {
                break;
            }
            if !spec.kinds.is_empty() && !spec.kinds.iter().any(|k| k == &item.kind) {
                continue;
            }
            let quote: String = if item.quote.trim().is_empty() {
                item.key.clone()
            } else {
                item.quote.clone()
            };
            findings.push(finding(rule, &diff.url, 0, quote, &spec.message));
            in_diff += 1;
            total += 1;
        }
    }
}

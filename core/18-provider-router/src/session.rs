//! One turn of routing: the session the shell drives with
//! `begin` and `report` calls.
//!
//! The shell tries the candidate the router names, reports
//! the outcome, and follows the next decision, until the
//! router says done, fail, or surface. Every step writes a
//! trail line: the switch is silent in the chat, never in
//! the log. All limits come from `pa_config::Settings`;
//! nothing here carries a literal threshold.

use std::collections::HashMap;

use pa_config::Settings;

use crate::candidate::{parse_candidates, Candidate};
use crate::chain::{apply_chain, chain_from_settings, FallbackChain};
use crate::decision::{Action, Decision};
use crate::outcome::{kind_of, parse_outcome, Outcome, OutcomeKind};

/// provider_id -> skip-until epoch milliseconds. A provider
/// whose until is still in the future at `begin` is resting
/// and its candidates are skipped for that turn.
pub type BackoffMap = HashMap<String, u64>;

/// The message shown when every door is dry and there is
/// no on-device model to fall back to.
const DRY_MESSAGE: &str = "The free shelf is dry: every free door is at its limit or failing right now, and no on-device model is downloaded to fall back to. Try again later, or pick a model in the model chooser and download it, so there is always a fallback.";

/// The dry message on the chain road (KG11): every door
/// in the user's own configured chain is dry and there is
/// no on-device model to fall back to.
const CHAIN_DRY_MESSAGE: &str = "Your fallback chain is dry: every door in your configured chain is at its limit or failing right now, and no on-device model is downloaded to fall back to. Try again later, or review your fallback chain on the Fallbacks screen.";

/// Which rung the session is standing on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rung {
    /// Trying cloud candidates.
    Cloud,
    /// The local rung decision is out; the next report is
    /// the on-device model's outcome.
    Local,
    /// The turn is decided; further reports change nothing.
    Finished,
}

/// The router's state for one turn. Opaque on purpose: the
/// shell holds it between calls and reads only decisions
/// and the backoff snapshot.
pub struct RouterSession {
    settings: Settings,
    queue: Vec<Candidate>,
    current: Option<Candidate>,
    retries_used: u32,
    switches: u32,
    backoff: BackoffMap,
    estimate_tokens: u64,
    local_window_tokens: u64,
    rung: Rung,
    trail: Vec<String>,
    pulses: Vec<String>,
    /// The user's configured fallback chain (KG11) when
    /// its switch is on and the chain is valid and names
    /// at least one target. `None` is the default road:
    /// the free-shelf walk, unchanged.
    chain: Option<FallbackChain>,
}

impl RouterSession {
    /// Start a turn: filter the candidate shelf (window
    /// fit, resting providers), put the warm provider
    /// first, and return the session plus the first
    /// decision JSON.
    pub fn begin(
        candidates_json: &str,
        estimate_tokens: u64,
        local_window_tokens: u64,
        warm_provider_id: &str,
        backoff: BackoffMap,
        now_ms: u64,
        settings: &Settings,
    ) -> (RouterSession, String) {
        let mut session = RouterSession {
            settings: settings.clone(),
            queue: Vec::new(),
            current: None,
            retries_used: 0,
            switches: 0,
            backoff,
            estimate_tokens,
            local_window_tokens,
            rung: Rung::Cloud,
            trail: Vec::new(),
            pulses: Vec::new(),
            chain: None,
        };
        let parsed = match parse_candidates(candidates_json) {
            Some(list) => list,
            None => {
                session.log("the candidate list could not be read (bad JSON); starting this turn with an empty shelf");
                Vec::new()
            }
        };
        let mut survivors: Vec<Candidate> = Vec::new();
        for c in parsed {
            if c.window_tokens > 0 && c.window_tokens < estimate_tokens {
                session.log(&format!(
                    "skipped {} on {}: its window of {} tokens cannot hold this conversation of about {} tokens",
                    c.model_id, c.provider_name, c.window_tokens, estimate_tokens
                ));
                continue;
            }
            if let Some(&until) = session.backoff.get(&c.provider_id) {
                if until > now_ms {
                    session.log(&format!(
                        "skipped {} on {}: {} is resting until {} after an earlier slow or failed turn",
                        c.model_id, c.provider_name, c.provider_name, until
                    ));
                    continue;
                }
            }
            survivors.push(c);
        }
        // KG11: the user's own fallback chain, when its
        // switch is on. A valid, non-empty chain replaces
        // the shelf walk: only its targets, in its order.
        // An invalid or empty chain changes nothing and
        // says so in the trail; the default road below is
        // untouched either way.
        match chain_from_settings(settings) {
            Some(Ok(chain)) if !chain.targets.is_empty() => {
                let (ordered, lines) = apply_chain(&chain, survivors);
                for line in lines {
                    session.log(&line);
                }
                let walk: Vec<String> = ordered
                    .iter()
                    .map(|c| format!("{} on {}", c.model_id, c.provider_name))
                    .collect();
                session.log(&format!(
                    "walking your configured fallback chain in your order: {}",
                    if walk.is_empty() {
                        "no chain door is available this turn".to_owned()
                    } else {
                        walk.join(", then ")
                    }
                ));
                session.pulse("router_chain_walk");
                survivors = ordered;
                session.chain = Some(chain);
            }
            Some(Ok(_)) => {
                session.log("your fallback chain is on but names no targets; staying on the free shelf road");
            }
            Some(Err(reason)) => {
                session.log(&format!(
                    "your fallback chain is on but it is not valid ({reason}); staying on the free shelf road"
                ));
                session.pulse("router_chain_invalid");
            }
            None => {}
        }
        if session.chain.is_some() {
            // The user's order wins: the warm provider
            // never reorders a configured chain.
            session.log("the warm provider does not reorder your configured fallback chain");
        } else if !warm_provider_id.is_empty() {
            // Stable sort: shelf order is preserved among
            // equals, the warm provider's candidates simply
            // move to the front as a block.
            survivors.sort_by_key(|c| c.provider_id != warm_provider_id);
            if let Some(first) = survivors.first() {
                if first.provider_id == warm_provider_id {
                    session.log(&format!(
                        "{} goes first this turn: it served the last turn, so its prompt cache is warm",
                        first.provider_name
                    ));
                }
            }
        }
        let decision = match survivors.split_first() {
            Some((first, rest)) => {
                let first = first.clone();
                session.queue = rest.to_vec();
                session.log(&format!(
                    "trying {} on {}",
                    first.model_id, first.provider_name
                ));
                let d = session
                    .decision(Action::Attempt)
                    .at(&first.provider_id, &first.model_id);
                session.current = Some(first);
                d
            }
            None => session.local_rung(),
        };
        (session, decision.to_json())
    }

    /// Report the outcome of the current attempt and get
    /// the next decision JSON.
    pub fn report(&mut self, outcome_json: &str, now_ms: u64) -> String {
        let outcome = match parse_outcome(outcome_json) {
            Some(o) => o,
            None => {
                self.log("the outcome report could not be read (bad JSON); treating it as a failure of the current attempt");
                Outcome {
                    ok: false,
                    code: String::new(),
                    message: String::new(),
                    got_first_token: false,
                    first_token_ms: 0,
                }
            }
        };
        let decision = match self.rung {
            Rung::Local => self.report_local(&outcome),
            Rung::Finished => {
                self.log("a report arrived after this turn was already decided; ignoring it");
                let mut d = self.decision(Action::Fail);
                d.message = "This turn is already finished.".to_owned();
                d
            }
            Rung::Cloud => self.report_cloud(&outcome, now_ms),
        };
        decision.to_json()
    }

    /// The session's backoff map, including marks made this
    /// turn. The shell persists it and hands it back to the
    /// next turn's `begin`.
    pub fn backoff_snapshot(&self) -> BackoffMap {
        self.backoff.clone()
    }

    fn report_cloud(&mut self, outcome: &Outcome, now_ms: u64) -> Decision {
        let Some(current) = self.current.clone() else {
            self.log("a report arrived with no attempt in flight; falling to the local rung");
            return self.local_rung();
        };
        match kind_of(outcome) {
            OutcomeKind::Served => {
                self.log(&format!(
                    "served by {} on {}",
                    current.model_id, current.provider_name
                ));
                self.rung = Rung::Finished;
                self.decision(Action::Done)
                    .at(&current.provider_id, &current.model_id)
            }
            OutcomeKind::MidStream => {
                self.log(&format!(
                    "{} on {} stopped after the reply had started; a partial reply is never resent, so this turn ends here",
                    current.model_id, current.provider_name
                ));
                self.mark_backoff(&current, now_ms);
                self.pulse("router_midstream_stop");
                self.rung = Rung::Finished;
                let mut d = self
                    .decision(Action::Fail)
                    .at(&current.provider_id, &current.model_id);
                d.message = if outcome.message.is_empty() {
                    format!(
                        "The reply from {} on {} stopped partway through and the door gave no reason for stopping.",
                        current.model_id, current.provider_name
                    )
                } else {
                    outcome.message.clone()
                };
                d
            }
            // Kept for shells that still report this code.
            // The Android shell no longer does: its first
            // token clock is a notice only and never
            // cancels an attempt (David's ruling,
            // 2026-12-22), so this arm is not reached from
            // the shipped shell.
            OutcomeKind::FirstTokenTimeout => {
                self.log(&format!(
                    "{} on {} produced no first token inside {} ms; treating the door as slow",
                    current.model_id,
                    current.provider_name,
                    self.settings.router_first_token_notice_ms
                ));
                self.mark_backoff(&current, now_ms);
                self.pulse("router_switch_timeout");
                self.advance()
            }
            OutcomeKind::Quota => {
                self.log(&format!(
                    "{} reports its free quota is used up ({}); the whole provider is out for this session, no retry",
                    current.provider_name,
                    if outcome.message.is_empty() {
                        "quota"
                    } else {
                        &outcome.message
                    }
                ));
                let provider_id = current.provider_id.clone();
                if self.chain.is_some() {
                    // KG11: on the chain road each target
                    // is the user's own explicit pick, so a
                    // quota on one target never removes a
                    // later target the user named, even on
                    // the same provider (the original's
                    // FallbackProvider advances target by
                    // target the same way).
                    self.log(&format!(
                        "moving to the next target in your configured fallback chain; later chain targets on {} stay in the walk because you named them yourself",
                        current.provider_name
                    ));
                } else {
                    let removed = self
                        .queue
                        .iter()
                        .filter(|c| c.provider_id == provider_id)
                        .count();
                    self.queue.retain(|c| c.provider_id != provider_id);
                    if removed > 0 {
                        self.log(&format!(
                            "removed {} more candidate(s) from {} for this session",
                            removed, current.provider_name
                        ));
                    }
                }
                self.pulse("router_switch_quota");
                self.advance()
            }
            OutcomeKind::RateLimited => {
                // KG11: on the chain road the same-door
                // retry bound is the chain's own retry
                // count (the original's FallbackPolicy
                // retries); on the default road it is the
                // router's rate-limit retry setting.
                let max = match &self.chain {
                    Some(chain) => chain.retries,
                    None => self.settings.router_rate_limit_retries,
                };
                if self.retries_used < max {
                    self.retries_used += 1;
                    let delay = self.settings.router_rate_limit_retry_delay_ms;
                    self.log(&format!(
                        "{} on {} is rate limited; retry {} of {} in {} ms",
                        current.model_id, current.provider_name, self.retries_used, max, delay
                    ));
                    self.pulse("router_retry_rate_limit");
                    let mut d = self
                        .decision(Action::Retry)
                        .at(&current.provider_id, &current.model_id);
                    d.delay_ms = delay;
                    d
                } else {
                    self.log(&format!(
                        "{} on {} is still rate limited after {} retries; switching",
                        current.model_id, current.provider_name, max
                    ));
                    self.pulse("router_switch_rate_limit");
                    self.advance()
                }
            }
            OutcomeKind::Refused => {
                self.log(&format!(
                    "{} on {} refused the content itself, not the door; no switch, no backoff",
                    current.model_id, current.provider_name
                ));
                self.rung = Rung::Finished;
                let mut d = self
                    .decision(Action::Fail)
                    .at(&current.provider_id, &current.model_id);
                d.message = if outcome.message.is_empty() {
                    "The door refused this message.".to_owned()
                } else {
                    outcome.message.clone()
                };
                d
            }
            OutcomeKind::Failure => {
                self.log(&format!(
                    "{} on {} failed before replying ({}); switching",
                    current.model_id,
                    current.provider_name,
                    if outcome.code.is_empty() {
                        "no code reported"
                    } else {
                        &outcome.code
                    }
                ));
                self.pulse("router_switch_failure");
                self.advance()
            }
        }
    }

    fn report_local(&mut self, outcome: &Outcome) -> Decision {
        self.rung = Rung::Finished;
        if outcome.ok {
            self.log("served by the on-device model");
            return self.decision(Action::Done);
        }
        self.log(&format!(
            "the on-device model failed too ({}); surfacing",
            if outcome.message.is_empty() {
                "no reason given"
            } else {
                &outcome.message
            }
        ));
        self.pulse("router_dry");
        let mut d = self.decision(Action::Surface);
        d.message = if outcome.message.is_empty() {
            format!(
                "{} Try again later.",
                self.dry_prefix("and the on-device model could not answer either")
            )
        } else {
            format!(
                "{} It reported: {}",
                self.dry_prefix("and the on-device model could not answer either"),
                outcome.message
            )
        };
        d
    }

    /// The dry-shelf wording for the road this turn walked:
    /// the free shelf on the default road, the user's own
    /// chain on the chain road (KG11). `tail` completes the
    /// sentence after the colon.
    fn dry_prefix(&self, tail: &str) -> String {
        if self.chain.is_some() {
            format!(
                "Your fallback chain is dry: every door in your configured chain hit a limit or failed, {tail}"
            )
        } else {
            format!("The free shelf is dry: every free door hit a limit or failed, {tail}")
        }
    }

    /// Move past the current candidate: count the switch,
    /// then attempt the next survivor, or fall to the local
    /// rung when the switch cap is hit or the shelf is empty.
    fn advance(&mut self) -> Decision {
        self.current = None;
        self.retries_used = 0;
        self.switches += 1;
        let max = self.settings.router_max_switches_per_turn;
        if self.switches > max {
            self.log(&format!(
                "switch limit for one turn ({}) is reached; falling to the local rung",
                max
            ));
            return self.local_rung();
        }
        if self.queue.is_empty() {
            self.log("no candidates left on the shelf; falling to the local rung");
            return self.local_rung();
        }
        let next = self.queue.remove(0);
        self.log(&format!(
            "switching to {} on {}",
            next.model_id, next.provider_name
        ));
        if self.chain.is_some() {
            self.log(&format!(
                "chain hop {}: {} on {} is next in your configured fallback chain",
                self.switches, next.model_id, next.provider_name
            ));
            self.pulse("router_chain_hop");
        }
        let d = self
            .decision(Action::Attempt)
            .at(&next.provider_id, &next.model_id);
        self.current = Some(next);
        d
    }

    /// The local rung: hand the turn to the on-device
    /// model when one is downloaded, else surface the dry
    /// message.
    fn local_rung(&mut self) -> Decision {
        if self.local_window_tokens > 0 {
            let oversize = self.estimate_tokens > self.local_window_tokens;
            if oversize {
                self.log(&format!(
                    "falling back to the on-device model, but this conversation of about {} tokens is bigger than its window of {} tokens",
                    self.estimate_tokens, self.local_window_tokens
                ));
            } else {
                self.log(&format!(
                    "falling back to the on-device model (window {} tokens)",
                    self.local_window_tokens
                ));
            }
            self.pulse("router_fallback_local");
            self.rung = Rung::Local;
            let mut d = self.decision(Action::Local);
            d.oversize = oversize;
            d
        } else {
            self.log("no cloud door can serve this turn and no on-device model is downloaded; surfacing the dry message");
            self.pulse("router_dry");
            self.rung = Rung::Finished;
            let mut d = self.decision(Action::Surface);
            d.message = if self.chain.is_some() {
                CHAIN_DRY_MESSAGE.to_owned()
            } else {
                DRY_MESSAGE.to_owned()
            };
            d
        }
    }

    /// Rest a provider until now plus the named slow
    /// backoff, so the next turn starts elsewhere.
    fn mark_backoff(&mut self, candidate: &Candidate, now_ms: u64) {
        let until = now_ms + self.settings.router_slow_backoff_ms;
        self.backoff.insert(candidate.provider_id.clone(), until);
        self.log(&format!(
            "{} is resting until {} (backoff {} ms) so the next turn starts elsewhere",
            candidate.provider_name, until, self.settings.router_slow_backoff_ms
        ));
    }

    fn log(&mut self, line: &str) {
        self.trail.push(format!("router: {line}"));
    }

    fn pulse(&mut self, name: &str) {
        self.pulses.push(name.to_owned());
    }

    fn decision(&mut self, action: Action) -> Decision {
        Decision::new(
            action,
            std::mem::take(&mut self.trail),
            std::mem::take(&mut self.pulses),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn cand(key: &str, provider: &str, name: &str, model: &str, window: u64) -> serde_json::Value {
        serde_json::json!({
            "key": key,
            "providerId": provider,
            "presetId": "",
            "providerName": name,
            "modelId": model,
            "windowTokens": window,
        })
    }

    fn shelf() -> String {
        serde_json::json!([
            cand("k1", "p-harness", "Harness", "kilo-auto/free", 256_000),
            cand("k2", "p-poll", "Pollinations (free)", "openai-fast", 0),
            cand("k3", "p-server", "AlphaFlux server door", "alphasi", 0),
        ])
        .to_string()
    }

    fn outcome(ok: bool, code: &str, message: &str, got_first_token: bool) -> String {
        serde_json::json!({
            "ok": ok,
            "code": code,
            "message": message,
            "gotFirstToken": got_first_token,
            "firstTokenMs": 0,
        })
        .to_string()
    }

    fn begin(
        candidates: &str,
        estimate: u64,
        local_window: u64,
    ) -> (RouterSession, serde_json::Value) {
        let (s, json) = RouterSession::begin(
            candidates,
            estimate,
            local_window,
            "",
            BackoffMap::new(),
            NOW,
            &Settings::default(),
        );
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        (s, v)
    }

    fn report(s: &mut RouterSession, json: &str) -> serde_json::Value {
        let out = s.report(json, NOW);
        serde_json::from_str(&out).unwrap()
    }

    fn trail_text(v: &serde_json::Value) -> String {
        v["trail"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn served_outcome_is_done_and_names_the_door() {
        let (mut s, d) = begin(&shelf(), 1000, 4096);
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["modelId"], "kilo-auto/free");
        let d = report(&mut s, &outcome(true, "", "", true));
        assert_eq!(d["action"], "done");
        assert!(trail_text(&d).contains("served by kilo-auto/free on Harness"));
    }

    #[test]
    fn quota_switches_immediately_and_excludes_the_whole_provider() {
        // Two Harness candidates: quota on the first must take
        // the second out too, landing on Pollinations.
        let candidates = serde_json::json!([
            cand("k1", "p-harness", "Harness", "kilo-auto/free", 256_000),
            cand("k2", "p-harness", "Harness", "kilo-other", 256_000),
            cand("k3", "p-poll", "Pollinations (free)", "openai-fast", 0),
        ])
        .to_string();
        let (mut s, d) = begin(&candidates, 1000, 4096);
        assert_eq!(d["modelId"], "kilo-auto/free");
        let d = report(&mut s, &outcome(false, "quota", "free plan used up", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
        assert_eq!(d["modelId"], "openai-fast");
        assert_eq!(d["pulses"], serde_json::json!(["router_switch_quota"]));
        assert!(trail_text(&d).contains("whole provider is out"));
    }

    #[test]
    fn rate_limit_with_quota_in_its_words_is_quota() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        let d = report(
            &mut s,
            &outcome(false, "rate_limited", "Quota for this IP is gone", false),
        );
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
        assert_eq!(d["pulses"], serde_json::json!(["router_switch_quota"]));
    }

    #[test]
    fn ordinary_rate_limit_retries_the_bound_then_switches() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        for _ in 0..2 {
            let d = report(&mut s, &outcome(false, "rate_limited", "slow down", false));
            assert_eq!(d["action"], "retry");
            assert_eq!(d["providerId"], "p-harness");
            assert_eq!(d["delayMs"], 3000);
            assert_eq!(d["pulses"], serde_json::json!(["router_retry_rate_limit"]));
        }
        let d = report(&mut s, &outcome(false, "rate_limited", "slow down", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
        assert_eq!(d["pulses"], serde_json::json!(["router_switch_rate_limit"]));
    }

    #[test]
    fn server_error_and_unreachable_switch_before_first_token() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        let d = report(&mut s, &outcome(false, "server_error", "boom", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
        assert_eq!(d["pulses"], serde_json::json!(["router_switch_failure"]));
        let d = report(&mut s, &outcome(false, "unreachable", "", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-server");
        assert_eq!(d["pulses"], serde_json::json!(["router_switch_failure"]));
    }

    #[test]
    fn first_token_timeout_switches_and_marks_backoff() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        let d = report(&mut s, &outcome(false, "first_token_timeout", "", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
        assert_eq!(d["pulses"], serde_json::json!(["router_switch_timeout"]));
        assert_eq!(s.backoff_snapshot().get("p-harness"), Some(&(NOW + 30_000)));
    }

    #[test]
    fn midstream_failure_never_switches_and_marks_backoff() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        let d = report(&mut s, &outcome(false, "server_error", "stream died", true));
        assert_eq!(d["action"], "fail");
        assert_eq!(d["message"], "stream died");
        assert_eq!(d["pulses"], serde_json::json!(["router_midstream_stop"]));
        assert_eq!(s.backoff_snapshot().get("p-harness"), Some(&(NOW + 30_000)));
    }

    #[test]
    fn midstream_failure_without_a_reason_names_the_door() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        let d = report(&mut s, &outcome(false, "server_error", "", true));
        assert_eq!(d["action"], "fail");
        let message = d["message"].as_str().unwrap();
        assert!(message.contains("stopped partway"), "{message}");
        assert!(message.contains("gave no reason"), "{message}");
        assert!(message.contains("kilo-auto/free"), "{message}");
    }

    #[test]
    fn refusal_never_switches_and_never_backs_off() {
        let (mut s, _) = begin(&shelf(), 1000, 4096);
        let d = report(
            &mut s,
            &outcome(false, "refused", "cannot help with that", false),
        );
        assert_eq!(d["action"], "fail");
        assert_eq!(d["message"], "cannot help with that");
        assert_eq!(d["pulses"], serde_json::json!([]));
        assert!(s.backoff_snapshot().is_empty());
    }

    #[test]
    fn window_too_small_is_skipped_and_unknown_window_is_not() {
        let (_s, d) = begin(&shelf(), 300_000, 4096);
        // kilo-auto/free holds 256K, under the 300K estimate;
        // Pollinations has no published window (0) and stays.
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
        assert!(trail_text(&d).contains("cannot hold this conversation"));
    }

    #[test]
    fn warm_provider_goes_first() {
        let candidates = serde_json::json!([
            cand("k2", "p-poll", "Pollinations (free)", "openai-fast", 0),
            cand("k1", "p-harness", "Harness", "kilo-auto/free", 256_000),
            cand("k3", "p-server", "AlphaFlux server door", "alphasi", 0),
        ])
        .to_string();
        let (_s, json) = RouterSession::begin(
            &candidates,
            1000,
            4096,
            "p-harness",
            BackoffMap::new(),
            NOW,
            &Settings::default(),
        );
        let d: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-harness");
        assert!(trail_text(&d).contains("prompt cache is warm"));
    }

    #[test]
    fn shelf_order_is_preserved_among_equals() {
        let (mut s, d) = begin(&shelf(), 1000, 4096);
        assert_eq!(d["modelId"], "kilo-auto/free");
        let d = report(&mut s, &outcome(false, "bad_key", "", false));
        assert_eq!(d["modelId"], "openai-fast");
        let d = report(&mut s, &outcome(false, "http_error", "", false));
        assert_eq!(d["modelId"], "alphasi");
    }

    #[test]
    fn backoff_candidate_is_skipped_then_admitted_after_expiry() {
        let mut backoff = BackoffMap::new();
        backoff.insert("p-harness".to_owned(), NOW + 5000);
        let (_s, json) = RouterSession::begin(
            &shelf(),
            1000,
            4096,
            "",
            backoff.clone(),
            NOW,
            &Settings::default(),
        );
        let d: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(d["providerId"], "p-poll");
        assert!(trail_text(&d).contains("is resting until"));

        let (_s, json) = RouterSession::begin(
            &shelf(),
            1000,
            4096,
            "",
            backoff,
            NOW + 5001,
            &Settings::default(),
        );
        let d: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(d["providerId"], "p-harness");
    }

    #[test]
    fn max_switches_lands_on_the_local_rung() {
        let settings = Settings {
            router_max_switches_per_turn: 2,
            ..Default::default()
        };
        let candidates = serde_json::json!([
            cand("k1", "p-a", "A", "m-a", 0),
            cand("k2", "p-b", "B", "m-b", 0),
            cand("k3", "p-c", "C", "m-c", 0),
            cand("k4", "p-d", "D", "m-d", 0),
        ])
        .to_string();
        let (mut s, json) = RouterSession::begin(
            &candidates,
            1000,
            4096,
            "",
            BackoffMap::new(),
            NOW,
            &settings,
        );
        let d: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(d["modelId"], "m-a");
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["modelId"], "m-b");
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["modelId"], "m-c");
        // The third switch would exceed the cap of 2, even
        // though m-d is still on the shelf.
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["action"], "local");
        assert_eq!(
            d["pulses"],
            serde_json::json!(["router_switch_failure", "router_fallback_local"])
        );
        assert!(trail_text(&d).contains("switch limit for one turn (2)"));
    }

    #[test]
    fn oversize_estimate_sets_oversize_on_the_local_decision() {
        let (_s, d) = begin("[]", 100_000, 4096);
        assert_eq!(d["action"], "local");
        assert_eq!(d["oversize"], true);
        let (_s, d) = begin("[]", 1000, 4096);
        assert_eq!(d["action"], "local");
        assert_eq!(d["oversize"], false);
    }

    #[test]
    fn no_local_model_surfaces_the_dry_message() {
        let (_s, d) = begin("[]", 1000, 0);
        assert_eq!(d["action"], "surface");
        assert_eq!(d["pulses"], serde_json::json!(["router_dry"]));
        let message = d["message"].as_str().unwrap();
        assert!(message.contains("free shelf is dry"), "{message}");
        assert!(message.contains("no on-device model"), "{message}");
        assert!(message.contains("Try again later"), "{message}");
    }

    #[test]
    fn bad_candidate_json_goes_straight_to_the_local_rung() {
        let (_s, d) = begin("this is not json", 1000, 4096);
        assert_eq!(d["action"], "local");
        assert!(trail_text(&d).contains("could not be read (bad JSON)"));
    }

    #[test]
    fn local_success_is_done_and_local_failure_surfaces_both_facts() {
        let (mut s, d) = begin("[]", 1000, 4096);
        assert_eq!(d["action"], "local");
        let d = report(&mut s, &outcome(true, "", "", true));
        assert_eq!(d["action"], "done");

        let (mut s, d) = begin("[]", 1000, 4096);
        assert_eq!(d["action"], "local");
        let d = report(
            &mut s,
            &outcome(false, "load_failed", "model file is missing", false),
        );
        assert_eq!(d["action"], "surface");
        let message = d["message"].as_str().unwrap();
        assert!(message.contains("free shelf is dry"), "{message}");
        assert!(message.contains("model file is missing"), "{message}");
    }

    fn chain_settings(targets: Vec<(&str, &str)>) -> Settings {
        Settings {
            router_fallback_chain_enabled: true,
            router_fallback_chain_targets: targets
                .into_iter()
                .map(|(p, m)| (p.to_owned(), m.to_owned()))
                .collect(),
            ..Default::default()
        }
    }

    fn begin_with(candidates: &str, settings: &Settings) -> (RouterSession, serde_json::Value) {
        let (s, json) =
            RouterSession::begin(candidates, 1000, 4096, "", BackoffMap::new(), NOW, settings);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        (s, v)
    }

    #[test]
    fn chain_off_keeps_the_free_shelf_walk_unchanged() {
        // Default settings: chain off. The shelf walks in
        // shelf order exactly as before KG11.
        let (mut s, d) = begin(&shelf(), 1000, 4096);
        assert_eq!(d["modelId"], "kilo-auto/free");
        assert!(!trail_text(&d).contains("fallback chain"));
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["modelId"], "openai-fast");
    }

    #[test]
    fn chain_on_walks_the_users_order_and_only_the_chain() {
        // Shelf order is harness, pollinations, server; the
        // chain names server first, then harness. The walk
        // follows the user, and pollinations (not in the
        // chain) is never attempted.
        let settings = chain_settings(vec![
            ("p-server", "alphasi"),
            ("p-harness", "kilo-auto/free"),
        ]);
        let (mut s, d) = begin_with(&shelf(), &settings);
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["modelId"], "alphasi");
        assert_eq!(d["pulses"], serde_json::json!(["router_chain_walk"]));
        let text = trail_text(&d);
        assert!(text.contains("walking your configured fallback chain in your order"));
        assert!(text.contains("not in your configured fallback chain"));
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["modelId"], "kilo-auto/free");
        assert!(trail_text(&d).contains("chain hop 1"));
        assert_eq!(
            d["pulses"],
            serde_json::json!(["router_switch_failure", "router_chain_hop"])
        );
        // The chain is exhausted: the next failure lands on
        // the local rung, never on pollinations.
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["action"], "local");
    }

    #[test]
    fn chain_quota_keeps_later_same_provider_targets() {
        let candidates = serde_json::json!([
            cand("k1", "p-paid", "Paid door", "m-one", 0),
            cand("k2", "p-paid", "Paid door", "m-two", 0),
        ])
        .to_string();
        let settings = chain_settings(vec![("p-paid", "m-one"), ("p-paid", "m-two")]);
        let (mut s, d) = begin_with(&candidates, &settings);
        assert_eq!(d["modelId"], "m-one");
        let d = report(&mut s, &outcome(false, "quota", "plan used up", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["modelId"], "m-two");
        assert!(trail_text(&d).contains("stay in the walk because you named them yourself"));
    }

    #[test]
    fn chain_rate_limit_uses_the_chain_retry_count() {
        let mut settings = chain_settings(vec![
            ("p-harness", "kilo-auto/free"),
            ("p-poll", "openai-fast"),
        ]);
        settings.router_fallback_chain_retries = 1;
        let (mut s, _) = begin_with(&shelf(), &settings);
        let d = report(&mut s, &outcome(false, "rate_limited", "slow down", false));
        assert_eq!(d["action"], "retry");
        let d = report(&mut s, &outcome(false, "rate_limited", "slow down", false));
        assert_eq!(d["action"], "attempt");
        assert_eq!(d["providerId"], "p-poll");
    }

    #[test]
    fn invalid_chain_stays_on_the_default_road_and_says_so() {
        let mut settings = chain_settings(vec![("p-poll", "openai-fast")]);
        settings.router_fallback_chain_targets = vec![
            ("p-a".to_owned(), "m-a".to_owned()),
            ("p-a".to_owned(), "m-a".to_owned()),
        ];
        let (mut s, d) = begin_with(&shelf(), &settings);
        assert_eq!(d["modelId"], "kilo-auto/free");
        assert_eq!(d["pulses"], serde_json::json!(["router_chain_invalid"]));
        assert!(trail_text(&d).contains("staying on the free shelf road"));
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["modelId"], "openai-fast");
    }

    #[test]
    fn empty_chain_stays_on_the_default_road() {
        let settings = chain_settings(vec![]);
        let (_s, d) = begin_with(&shelf(), &settings);
        assert_eq!(d["modelId"], "kilo-auto/free");
        assert!(trail_text(&d).contains("names no targets"));
    }

    #[test]
    fn chain_dry_message_names_the_chain() {
        let settings = chain_settings(vec![("p-harness", "kilo-auto/free")]);
        let (mut s, json) =
            RouterSession::begin(&shelf(), 1000, 0, "", BackoffMap::new(), NOW, &settings);
        let d: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(d["modelId"], "kilo-auto/free");
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["action"], "surface");
        let message = d["message"].as_str().unwrap();
        assert!(message.contains("Your fallback chain is dry"), "{message}");
    }

    #[test]
    fn chain_served_decision_names_the_serving_door() {
        // The served stamp law: the done decision carries
        // the provider and model that actually answered,
        // which is what the shell stamps the reply with.
        let settings = chain_settings(vec![
            ("p-server", "alphasi"),
            ("p-harness", "kilo-auto/free"),
        ]);
        let (mut s, _) = begin_with(&shelf(), &settings);
        let d = report(&mut s, &outcome(false, "server_error", "", false));
        assert_eq!(d["modelId"], "kilo-auto/free");
        let d = report(&mut s, &outcome(true, "", "", true));
        assert_eq!(d["action"], "done");
        assert_eq!(d["providerId"], "p-harness");
        assert_eq!(d["modelId"], "kilo-auto/free");
    }

    #[test]
    fn empty_shelf_with_local_model_goes_straight_to_local() {
        let (_s, d) = begin("[]", 1000, 8192);
        assert_eq!(d["action"], "local");
        assert_eq!(d["pulses"], serde_json::json!(["router_fallback_local"]));
    }
}

//! The user's own fallback chain (KG11): validation and
//! shelf shaping for the configurable chain the original
//! carries as FallbackPolicy, ported one for one in shape.
//!
//! The chain lives in the named settings
//! (`router_fallback_chain_*` in pa-config). It is OFF by
//! default; while it is off, empty, or invalid, this module
//! changes nothing and the session walks the free shelf
//! exactly as before. While it is on and valid, the
//! session may attempt only the doors the user named, in
//! the order the user named them: that is the whole
//! honesty rule. No silent switch to a paid or signup
//! shelf can happen, because such a door is reachable
//! only when the user put it in their own chain.
//!
//! Every bound comes from the named settings, never a
//! literal here. Validation mirrors the original's
//! `FallbackPolicy.valid()`: the retry count inside its
//! range, at most the target cap, targets unique, and
//! every provider id and model id non-blank and inside
//! the character cap.

use pa_config::Settings;
use serde::{Deserialize, Serialize};

use crate::candidate::Candidate;

/// One door in the user's chain: a provider record id and
/// the model to ask that door for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainTarget {
    /// Provider record id, as the shell names the record.
    pub provider_id: String,
    /// Model to ask that provider for.
    pub model_id: String,
}

/// The chain as the settings carry it, after validation.
/// An empty target list is a valid shape that simply
/// never engages (the original's empty policy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackChain {
    /// The validated targets, in the user's order.
    pub targets: Vec<ChainTarget>,
    /// Same-door retries on an ordinary rate limit before
    /// the walk moves on (the original's policy retries).
    pub retries: u32,
    /// Only doors on the first target's provider may be
    /// walked (the original's sameProviderOnly).
    pub same_provider_only: bool,
}

/// Read the chain out of the settings.
///
/// Returns `None` when the chain switch is off: the
/// caller then runs the default road untouched. Returns
/// `Some(Err(reason))` when the switch is on but the
/// chain is not valid, so the caller can say exactly why
/// in the trail and stay on the default road instead of
/// guessing. Returns `Some(Ok(chain))` for a valid chain
/// (whose target list may be empty).
pub fn chain_from_settings(settings: &Settings) -> Option<Result<FallbackChain, String>> {
    if !settings.router_fallback_chain_enabled {
        return None;
    }
    Some(validate_chain(settings))
}

/// Validate the configured chain against the named
/// bounds. The reason strings are plain words for the
/// trail; they name the rule, never a target's contents
/// beyond its position.
pub fn validate_chain(settings: &Settings) -> Result<FallbackChain, String> {
    let max_targets = settings.router_fallback_chain_max_targets as usize;
    let max_chars = settings.router_fallback_chain_target_max_chars as usize;
    if settings.router_fallback_chain_retries > settings.router_fallback_chain_max_retries {
        return Err(format!(
            "the chain retry count {} is outside the allowed range of 0 to {}",
            settings.router_fallback_chain_retries, settings.router_fallback_chain_max_retries
        ));
    }
    let raw = &settings.router_fallback_chain_targets;
    if raw.len() > max_targets {
        return Err(format!(
            "the chain names {} targets, more than the cap of {}",
            raw.len(),
            max_targets
        ));
    }
    let mut targets: Vec<ChainTarget> = Vec::new();
    for (idx, (provider_id, model_id)) in raw.iter().enumerate() {
        let pos = idx + 1;
        if provider_id.trim().is_empty() || model_id.trim().is_empty() {
            return Err(format!(
                "chain target {pos} names a blank provider or model"
            ));
        }
        if provider_id.chars().count() > max_chars || model_id.chars().count() > max_chars {
            return Err(format!(
                "chain target {pos} names a provider or model longer than {max_chars} characters"
            ));
        }
        let target = ChainTarget {
            provider_id: provider_id.clone(),
            model_id: model_id.clone(),
        };
        if targets.contains(&target) {
            return Err(format!(
                "chain target {pos} repeats an earlier target; chain targets must be unique"
            ));
        }
        targets.push(target);
    }
    Ok(FallbackChain {
        targets,
        retries: settings.router_fallback_chain_retries,
        same_provider_only: settings.router_fallback_chain_same_provider_only,
    })
}

/// Shape a filtered candidate shelf into the chain's
/// walk: only candidates the chain names, in the chain's
/// order. Returns the ordered survivors plus one trail
/// line per candidate the chain excluded, so the log
/// always says why a door was not tried. A candidate the
/// chain names more than once (the shelf can carry one
/// record under several models) is placed at its chain
/// position. When `same_provider_only` is set, targets
/// past the first whose provider differs from the first
/// target's provider are excluded with their own line.
pub fn apply_chain(
    chain: &FallbackChain,
    survivors: Vec<Candidate>,
) -> (Vec<Candidate>, Vec<String>) {
    let mut lines: Vec<String> = Vec::new();
    let mut ordered: Vec<Candidate> = Vec::new();
    let first_provider = chain.targets.first().map(|t| t.provider_id.as_str());
    for (idx, target) in chain.targets.iter().enumerate() {
        let found = survivors
            .iter()
            .find(|c| c.provider_id == target.provider_id && c.model_id == target.model_id);
        if found.is_none() {
            lines.push(format!(
                "chain target {} ({} on provider {}) is not an available door this turn; skipped",
                idx + 1,
                target.model_id,
                target.provider_id
            ));
            continue;
        }
        if chain.same_provider_only && Some(target.provider_id.as_str()) != first_provider {
            lines.push(format!(
                "chain target {} ({} on provider {}) is outside the chain's same-provider rule; skipped",
                idx + 1,
                target.model_id,
                target.provider_id
            ));
            continue;
        }
        let c = found.expect("checked above");
        if !ordered.contains(c) {
            ordered.push(c.clone());
        }
    }
    for c in &survivors {
        if !ordered.contains(c) {
            lines.push(format!(
                "skipped {} on {}: it is not in your configured fallback chain, and the router never switches to a door outside your chain",
                c.model_id, c.provider_name
            ));
        }
    }
    (ordered, lines)
}

/// The chain slice of [`Settings`] as wire JSON for the
/// shell: the switch, the targets in order, the retry
/// count, the same-provider flag, the bounds the editor
/// must honor, and the card labels. The shell reads the
/// chain from here and writes it back through the setter
/// seam; it never invents its own copy of the values.
pub fn chain_json(settings: &Settings) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct TargetWire<'a> {
        provider_id: &'a str,
        model_id: &'a str,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Wire<'a> {
        enabled: bool,
        targets: Vec<TargetWire<'a>>,
        same_provider_only: bool,
        retries: u32,
        max_retries: u32,
        max_targets: u32,
        target_max_chars: u32,
        title: &'a str,
        explanation: &'a str,
    }
    let wire = Wire {
        enabled: settings.router_fallback_chain_enabled,
        targets: settings
            .router_fallback_chain_targets
            .iter()
            .map(|(p, m)| TargetWire {
                provider_id: p,
                model_id: m,
            })
            .collect(),
        same_provider_only: settings.router_fallback_chain_same_provider_only,
        retries: settings.router_fallback_chain_retries,
        max_retries: settings.router_fallback_chain_max_retries,
        max_targets: settings.router_fallback_chain_max_targets,
        target_max_chars: settings.router_fallback_chain_target_max_chars,
        title: &settings.router_fallback_chain_title,
        explanation: &settings.router_fallback_chain_explanation,
    };
    serde_json::to_string(&wire).unwrap_or_else(|_| "{}".to_owned())
}

/// Parse a chain write from the shell (the editor's save)
/// into settings fields. The write shape is the same JSON
/// [`chain_json`] emits. Returns the plain-words reason
/// when the write cannot be read or the chain it carries
/// is invalid, so the caller can refuse the save and say
/// why; on success the settings carry the new chain.
pub fn apply_chain_json(settings: &mut Settings, json: &str) -> Result<(), String> {
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct TargetWire {
        provider_id: String,
        model_id: String,
    }
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct Wire {
        enabled: bool,
        targets: Vec<TargetWire>,
        same_provider_only: bool,
        retries: Option<u32>,
    }
    let wire: Wire = serde_json::from_str(json)
        .map_err(|_| "the fallback chain could not be read (bad JSON)".to_owned())?;
    let mut probe = settings.clone();
    probe.router_fallback_chain_enabled = true;
    probe.router_fallback_chain_targets = wire
        .targets
        .iter()
        .map(|t| (t.provider_id.clone(), t.model_id.clone()))
        .collect();
    probe.router_fallback_chain_same_provider_only = wire.same_provider_only;
    if let Some(retries) = wire.retries {
        probe.router_fallback_chain_retries = retries;
    }
    validate_chain(&probe)?;
    settings.router_fallback_chain_enabled = wire.enabled;
    settings.router_fallback_chain_targets = probe.router_fallback_chain_targets;
    settings.router_fallback_chain_same_provider_only = wire.same_provider_only;
    if let Some(retries) = wire.retries {
        settings.router_fallback_chain_retries = retries;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_with(targets: Vec<(&str, &str)>) -> Settings {
        Settings {
            router_fallback_chain_enabled: true,
            router_fallback_chain_targets: targets
                .into_iter()
                .map(|(p, m)| (p.to_owned(), m.to_owned()))
                .collect(),
            ..Default::default()
        }
    }

    fn cand(provider: &str, name: &str, model: &str) -> Candidate {
        Candidate {
            key: format!("{provider}|{model}"),
            provider_id: provider.to_owned(),
            preset_id: String::new(),
            provider_name: name.to_owned(),
            model_id: model.to_owned(),
            window_tokens: 0,
        }
    }

    #[test]
    fn switch_off_means_no_chain() {
        assert!(chain_from_settings(&Settings::default()).is_none());
    }

    #[test]
    fn valid_chain_reads_in_user_order() {
        let s = settings_with(vec![("p-b", "m-b"), ("p-a", "m-a")]);
        let chain = chain_from_settings(&s).unwrap().unwrap();
        assert_eq!(chain.targets[0].provider_id, "p-b");
        assert_eq!(chain.targets[1].model_id, "m-a");
        assert_eq!(chain.retries, 3);
        assert!(!chain.same_provider_only);
    }

    #[test]
    fn invalid_chains_name_the_rule_they_break() {
        // Too many targets.
        let s = settings_with(vec![
            ("p1", "m1"),
            ("p2", "m2"),
            ("p3", "m3"),
            ("p4", "m4"),
            ("p5", "m5"),
        ]);
        assert!(validate_chain(&s)
            .unwrap_err()
            .contains("more than the cap of 4"));
        // Duplicate target.
        let s = settings_with(vec![("p1", "m1"), ("p1", "m1")]);
        assert!(validate_chain(&s).unwrap_err().contains("must be unique"));
        // Blank model.
        let s = settings_with(vec![("p1", "  ")]);
        assert!(validate_chain(&s).unwrap_err().contains("blank"));
        // Retry count outside the range.
        let mut s = settings_with(vec![("p1", "m1")]);
        s.router_fallback_chain_retries = 6;
        assert!(validate_chain(&s)
            .unwrap_err()
            .contains("outside the allowed range"));
        // Overlong id.
        let long = "x".repeat(501);
        let s = settings_with(vec![(&long, "m1")]);
        assert!(validate_chain(&s).unwrap_err().contains("500 characters"));
    }

    #[test]
    fn apply_chain_orders_by_the_user_and_excludes_the_rest() {
        let s = settings_with(vec![("p-c", "m-c"), ("p-a", "m-a")]);
        let chain = validate_chain(&s).unwrap();
        let shelf = vec![
            cand("p-a", "A", "m-a"),
            cand("p-b", "B", "m-b"),
            cand("p-c", "C", "m-c"),
        ];
        let (ordered, lines) = apply_chain(&chain, shelf);
        let models: Vec<&str> = ordered.iter().map(|c| c.model_id.as_str()).collect();
        assert_eq!(models, vec!["m-c", "m-a"]);
        assert!(lines
            .iter()
            .any(|l| l.contains("m-b") && l.contains("not in your configured fallback chain")));
    }

    #[test]
    fn apply_chain_reports_missing_targets_and_same_provider_skips() {
        let mut s = settings_with(vec![("p-a", "m-a"), ("p-z", "m-z"), ("p-b", "m-b")]);
        s.router_fallback_chain_same_provider_only = true;
        let chain = validate_chain(&s).unwrap();
        let shelf = vec![cand("p-a", "A", "m-a"), cand("p-b", "B", "m-b")];
        let (ordered, lines) = apply_chain(&chain, shelf);
        assert_eq!(ordered.len(), 1);
        assert!(lines.iter().any(|l| l.contains("not an available door")));
        assert!(lines.iter().any(|l| l.contains("same-provider rule")));
    }

    #[test]
    fn chain_json_round_trips_through_the_write_shape() {
        let s = settings_with(vec![("p-a", "m-a")]);
        let v: serde_json::Value = serde_json::from_str(&chain_json(&s)).unwrap();
        assert_eq!(v["enabled"], true);
        assert_eq!(v["targets"][0]["providerId"], "p-a");
        assert_eq!(v["targets"][0]["modelId"], "m-a");
        assert_eq!(v["maxTargets"], 4);
        assert_eq!(v["title"], "Your fallback chain");

        let mut next = Settings::default();
        let write = r#"{"enabled":true,"targets":[{"providerId":"p-x","modelId":"m-x"},{"providerId":"p-y","modelId":"m-y"}],"sameProviderOnly":true,"retries":2}"#;
        apply_chain_json(&mut next, write).unwrap();
        assert!(next.router_fallback_chain_enabled);
        assert_eq!(next.router_fallback_chain_targets.len(), 2);
        assert!(next.router_fallback_chain_same_provider_only);
        assert_eq!(next.router_fallback_chain_retries, 2);

        let mut untouched = Settings::default();
        let bad = r#"{"enabled":true,"targets":[{"providerId":"p-x","modelId":"m-x"},{"providerId":"p-x","modelId":"m-x"}]}"#;
        assert!(apply_chain_json(&mut untouched, bad).is_err());
        assert!(untouched.router_fallback_chain_targets.is_empty());
        assert!(apply_chain_json(&mut untouched, "not json").is_err());
    }
}

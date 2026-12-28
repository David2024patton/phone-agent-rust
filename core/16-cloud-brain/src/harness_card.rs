//! The built-in provider card decision (U7): what the
//! Providers screen card for the pooled free provider may
//! honestly say, computed from the real serving pool.
//!
//! Before this module the card carried its own display
//! constants (15 of 15 models, always Active) that no
//! serving path read. The card is now a view over the
//! serving provider itself: the total is the size of the
//! pool that [`crate::harness_pool`] would serve from, the
//! enabled count is that same size only while both the
//! `harness_enabled` config switch and the card's own
//! toggle are on, and the card counts as serving (and so
//! may say Active, when it is also the active selection)
//! only while it is enabled and the pool is non-empty.
//! An empty pool is never dressed up as a working provider.
//!
//! Debugging and telemetry from birth: the JNI seam logs a
//! diag line whenever this decision reports not serving
//! for an empty pool, and the shell emits the
//! `harness_card_selected` pulse when a tap selects the
//! serving record (Beacon, https://pulse.itak.live/pulse;
//! event names and counts only, never content). This
//! module itself holds no socket and no store; it only
//! decides.

use crate::harness_pool::{HarnessConfig, PoolEntry, HARNESS_PRESET_ID};
use crate::presets;

/// The card facts for the built-in provider, in the shape
/// the shell renders and the JNI seam serializes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardStatus {
    /// Display name of the built-in provider, from the
    /// shipped preset catalog (Alpha83 since 0.36.58).
    pub name: String,
    /// Preset id of the serving provider behind the card.
    pub preset_id: String,
    /// Always true: this card is the built-in provider.
    pub built_in: bool,
    /// Models the serving pool actually carries right now.
    pub total_models: usize,
    /// Of those, how many are enabled: the whole pool while
    /// the provider is switched on, none while it is off.
    pub enabled_models: usize,
    /// True when a turn sent to this provider would really
    /// be served: config switch on, card toggle on, and a
    /// non-empty pool.
    pub serving: bool,
    /// True when the card may carry the Active word: it is
    /// serving and it is the current active selection.
    pub active: bool,
    /// The exact status line under the card name.
    pub status_line: String,
}

/// Decide the card from the config, the real pool, the
/// card toggle, and whether the serving record is the
/// active selection.
pub fn card_status(
    cfg: &HarnessConfig,
    pool: &[PoolEntry],
    card_enabled: bool,
    is_active: bool,
) -> CardStatus {
    let total_models = pool.len();
    let switched_on = cfg.enabled && card_enabled;
    let enabled_models = if switched_on { total_models } else { 0 };
    let serving = switched_on && total_models > 0;
    let active = serving && is_active;
    let name = presets::by_id(HARNESS_PRESET_ID)
        .map(|p| p.name.to_owned())
        .unwrap_or_default();
    let status_line = status_line(enabled_models, total_models, active);
    CardStatus {
        name,
        preset_id: HARNESS_PRESET_ID.to_owned(),
        built_in: true,
        total_models,
        enabled_models,
        serving,
        active,
        status_line,
    }
}

/// The status line, in the wording the card has always
/// used, now fed by live counts: the Built-in prefix, the
/// enabled over total model count, and the Active word
/// only when the card is really the active serving
/// provider.
fn status_line(enabled_models: usize, total_models: usize, active: bool) -> String {
    let noun = if total_models == 1 { "model" } else { "models" };
    let mut line = format!("Built-in \u{b7} {enabled_models}/{total_models} {noun}");
    if active {
        line.push_str(" \u{b7} Active");
    }
    line
}

impl CardStatus {
    /// This status as the JSON object the JNI seam hands
    /// the shell.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "name": self.name,
            "presetId": self.preset_id,
            "builtIn": self.built_in,
            "totalModels": self.total_models,
            "enabledModels": self.enabled_models,
            "serving": self.serving,
            "active": self.active,
            "statusLine": self.status_line,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness_pool::fallback_pool;

    fn cfg() -> HarnessConfig {
        HarnessConfig::from_settings(&pa_config::Settings::default())
    }

    #[test]
    fn fallback_pool_card_counts_two_not_fifteen() {
        let pool = fallback_pool(&cfg());
        let card = card_status(&cfg(), &pool, true, true);
        assert_eq!(card.name, "Alpha83");
        assert_eq!(card.preset_id, "harness");
        assert!(card.built_in);
        assert_eq!(card.total_models, 2);
        assert_eq!(card.enabled_models, 2);
        assert!(card.serving);
        assert!(card.active);
        assert_eq!(card.status_line, "Built-in \u{b7} 2/2 models \u{b7} Active");
    }

    #[test]
    fn refreshed_pool_counts_its_real_size() {
        let pool = crate::harness_pool::effective_pool(
            &cfg(),
            "kilo-free-v1",
            &[
                "a/free".to_owned(),
                "b/free".to_owned(),
                "c/free".to_owned(),
            ],
        );
        let card = card_status(&cfg(), &pool, true, false);
        // Three Kilo ids plus the Pollinations entry the
        // pool always carries last.
        assert_eq!(card.total_models, 4);
        assert_eq!(card.enabled_models, 4);
        assert!(card.serving);
        assert!(!card.active);
        assert_eq!(card.status_line, "Built-in \u{b7} 4/4 models");
    }

    #[test]
    fn card_toggle_off_enables_nothing_and_never_serves() {
        let pool = fallback_pool(&cfg());
        let card = card_status(&cfg(), &pool, false, true);
        assert_eq!(card.enabled_models, 0);
        assert_eq!(card.total_models, 2);
        assert!(!card.serving);
        assert!(!card.active);
        assert_eq!(card.status_line, "Built-in \u{b7} 0/2 models");
    }

    #[test]
    fn config_switch_off_enables_nothing() {
        let mut off = cfg();
        off.enabled = false;
        let pool = fallback_pool(&off);
        let card = card_status(&off, &pool, true, true);
        assert_eq!(card.enabled_models, 0);
        assert!(!card.serving);
        assert!(!card.active);
    }

    #[test]
    fn empty_pool_never_serves_and_never_says_active() {
        let card = card_status(&cfg(), &[], true, true);
        assert_eq!(card.total_models, 0);
        assert!(!card.serving);
        assert!(!card.active);
        assert_eq!(card.status_line, "Built-in \u{b7} 0/0 models");
    }

    #[test]
    fn card_json_carries_every_field() {
        let pool = fallback_pool(&cfg());
        let card = card_status(&cfg(), &pool, true, true);
        let json = card.to_json();
        assert_eq!(json["name"], "Alpha83");
        assert_eq!(json["presetId"], "harness");
        assert_eq!(json["builtIn"], true);
        assert_eq!(json["totalModels"], 2);
        assert_eq!(json["enabledModels"], 2);
        assert_eq!(json["serving"], true);
        assert_eq!(json["active"], true);
        assert_eq!(
            json["statusLine"],
            "Built-in \u{b7} 2/2 models \u{b7} Active"
        );
    }
}

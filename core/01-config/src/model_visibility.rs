//! Model visibility (KG10): which models appear in the
//! model picker, per provider.
//!
//! Port of the original's `data/ModelVisibility.kt`
//! (ModelVisibilityState). The stored value is an allowlist:
//! a map from provider id to the set of model ids the user
//! chose to show. A provider with no entry is uncustomized
//! and shows its whole catalog; an entry holding an empty
//! set deliberately hides every model for that provider.
//! Once a provider is customized, a newly discovered model
//! stays hidden until the user shows it, and a model that is
//! temporarily missing from a catalog fetch is not forgotten.
//!
//! This is a presentation preference only. It never changes
//! a chat's saved selection, the global active selection, a
//! per chat override, a Pal pick, or a planning pick: hiding
//! the model a selection names leaves the selection exactly
//! as stored, and the model keeps working. The picker law
//! that follows from it lives in the shell: hidden models
//! get no row in any picker list, and the current model's
//! card still resolves when its model is hidden.
//!
//! The state lives in the settings file as
//! `model_visibility_selected`, beside the other named
//! settings, so a dashboard can read it. The original keeps
//! it in a device local preferences file; the difference is
//! storage only and is recorded in DRIFT-0.36.71.
//!
//! Debugging: a stored state that does not parse decodes to
//! the empty (uncustomized) state and the JNI layer writes
//! the refusal to the diag log, so a corrupt value can never
//! hide models by accident. Telemetry: event names only,
//! never a provider id or a model id, in [`EVENT_SAVED`]
//! and [`EVENT_REMOVED`]; the JNI layer carries them on the
//! same diag channel that feeds the Beacon collector
//! (pulse.itak.live/pulse).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

/// Telemetry event: a provider's visible set was saved.
pub const EVENT_SAVED: &str = "model_visibility_saved";
/// Telemetry event: a provider's customization was removed.
pub const EVENT_REMOVED: &str = "model_visibility_removed";
/// The provider id the picker uses for on-device models:
/// the same word ModelScope uses for a local pick.
pub const LOCAL_PROVIDER_ID: &str = "local";

/// The per provider visible sets, the original's
/// ModelVisibilityState shape.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelVisibilityState {
    /// Provider id to the model ids shown for it. Missing
    /// provider means uncustomized (show everything).
    #[serde(default)]
    pub selected: BTreeMap<String, BTreeSet<String>>,
}

impl ModelVisibilityState {
    /// True when `model_id` shows for `provider_id`: always
    /// true for an uncustomized provider, otherwise only
    /// when the saved set holds the id.
    pub fn includes(&self, provider_id: &str, model_id: &str) -> bool {
        self.selected
            .get(provider_id)
            .map(|set| set.contains(model_id))
            .unwrap_or(true)
    }

    /// True when the provider carries a saved set at all.
    pub fn is_customized(&self, provider_id: &str) -> bool {
        self.selected.contains_key(provider_id)
    }

    /// The effective visible set for a provider against the
    /// models currently available: the saved set when
    /// customized, otherwise every available id.
    pub fn selection<'a>(
        &self,
        provider_id: &str,
        available: impl IntoIterator<Item = &'a str>,
    ) -> BTreeSet<String> {
        if let Some(set) = self.selected.get(provider_id) {
            return set.clone();
        }
        available.into_iter().map(str::to_owned).collect()
    }

    /// Save one provider's visible set, replacing any
    /// earlier set for that provider and no other.
    pub fn save(&mut self, provider_id: &str, models: BTreeSet<String>) {
        self.selected.insert(provider_id.to_owned(), models);
    }

    /// Drop one provider's customization, back to showing
    /// its whole catalog.
    pub fn without(&mut self, provider_id: &str) {
        self.selected.remove(provider_id);
    }

    /// How many of `available` show for the provider.
    pub fn visible_count<'a>(
        &self,
        provider_id: &str,
        available: impl IntoIterator<Item = &'a str>,
    ) -> usize {
        available
            .into_iter()
            .filter(|id| self.includes(provider_id, id))
            .count()
    }

    /// The subset of `ids` that shows for the provider, in
    /// the caller's order: the one filter every picker list
    /// applies.
    pub fn visible_only(&self, provider_id: &str, ids: &[String]) -> Vec<String> {
        ids.iter()
            .filter(|id| self.includes(provider_id, id))
            .cloned()
            .collect()
    }

    /// Serialize for the settings file and the JNI wire.
    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{\"selected\":{}}".to_owned())
    }

    /// Parse a stored state. A missing or unreadable value
    /// decodes to the empty state, matching the original's
    /// decode, which falls back to ModelVisibilityState()
    /// on any failure.
    pub fn decode(raw: Option<&str>) -> ModelVisibilityState {
        raw.and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default()
    }
}

impl Settings {
    /// The visibility state read from the settings fields.
    pub fn model_visibility_state(&self) -> ModelVisibilityState {
        ModelVisibilityState {
            selected: self
                .model_visibility_selected
                .iter()
                .map(|(k, v)| (k.clone(), v.iter().cloned().collect()))
                .collect(),
        }
    }

    fn write_visibility_state(&mut self, state: &ModelVisibilityState) {
        self.model_visibility_selected = state
            .selected
            .iter()
            .map(|(k, v)| (k.clone(), v.iter().cloned().collect()))
            .collect();
    }

    /// True when the model shows in the picker. The master
    /// switch off means nothing is hidden.
    pub fn model_visible(&self, provider_id: &str, model_id: &str) -> bool {
        if !self.model_visibility_enabled {
            return true;
        }
        self.model_visibility_state()
            .includes(provider_id, model_id)
    }

    /// Save one provider's visible set into the settings.
    pub fn save_model_visibility(
        &mut self,
        provider_id: &str,
        models: BTreeSet<String>,
    ) -> Result<(), String> {
        if provider_id.trim().is_empty() {
            return Err("provider id is blank".to_owned());
        }
        let mut state = self.model_visibility_state();
        state.save(provider_id, models);
        self.write_visibility_state(&state);
        Ok(())
    }

    /// Remove one provider's customization.
    pub fn remove_model_visibility(&mut self, provider_id: &str) -> Result<(), String> {
        if !self.model_visibility_state().is_customized(provider_id) {
            return Err(format!("provider {provider_id} is not customized"));
        }
        let mut state = self.model_visibility_state();
        state.without(provider_id);
        self.write_visibility_state(&state);
        Ok(())
    }

    /// Add one model to a customized provider's visible set
    /// (the custom model add path). An uncustomized provider
    /// already shows everything, so nothing is written.
    pub fn ensure_model_visible(&mut self, provider_id: &str, model_id: &str) {
        let mut state = self.model_visibility_state();
        if let Some(set) = state.selected.get_mut(provider_id) {
            set.insert(model_id.to_owned());
            self.write_visibility_state(&state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn existing_users_keep_the_whole_catalog_until_they_customize_it() {
        let state = ModelVisibilityState::decode(None);
        assert!(state.includes("provider", "existing"));
        assert!(state.includes("provider", "newly-discovered"));
        assert_eq!(
            state.selection("provider", ["existing", "newly-discovered"]),
            set(&["existing", "newly-discovered"])
        );
    }

    #[test]
    fn customized_refresh_never_enables_new_or_forgets_missing() {
        let mut state = ModelVisibilityState::default();
        state.save("provider", set(&["chosen", "temporarily-missing"]));
        let reloaded = ModelVisibilityState::decode(Some(&state.encode()));
        assert!(reloaded.includes("provider", "chosen"));
        assert!(!reloaded.includes("provider", "newly-discovered"));
        assert!(reloaded.includes("provider", "temporarily-missing"));
        assert_eq!(state, reloaded);
    }

    #[test]
    fn ids_are_scoped_per_provider_and_empty_set_stays_empty() {
        let mut state = ModelVisibilityState::default();
        state.save("one", BTreeSet::new());
        state.save("two", set(&["shared"]));
        let reloaded = ModelVisibilityState::decode(Some(&state.encode()));
        assert!(!reloaded.includes("one", "shared"));
        assert!(reloaded.includes("two", "shared"));
        assert!(reloaded.includes("uncustomized", "shared"));
        assert!(reloaded.selection("one", ["shared"]).is_empty());
        let mut dropped = reloaded.clone();
        dropped.without("one");
        assert_eq!(dropped.selected.len(), 1);
        assert!(dropped.selected.contains_key("two"));
    }

    #[test]
    fn bad_stored_text_decodes_to_uncustomized() {
        let state = ModelVisibilityState::decode(Some("not json"));
        assert!(state.includes("any", "model"));
        assert!(state.selected.is_empty());
    }

    #[test]
    fn visible_only_and_count_follow_the_saved_set() {
        let mut state = ModelVisibilityState::default();
        state.save("p", set(&["b"]));
        let ids = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(state.visible_only("p", &ids), vec!["b".to_string()]);
        assert_eq!(state.visible_count("p", ["a", "b", "c"]), 1);
        assert_eq!(state.visible_count("q", ["a", "b", "c"]), 3);
    }

    #[test]
    fn settings_round_trip_and_switch() {
        let mut s = Settings::default();
        assert!(s.model_visible("p", "m"));
        s.save_model_visibility("p", set(&["m"])).unwrap();
        assert!(s.model_visible("p", "m"));
        assert!(!s.model_visible("p", "other"));
        s.ensure_model_visible("p", "added");
        assert!(s.model_visible("p", "added"));
        s.ensure_model_visible("q", "x");
        assert!(s.model_visible("q", "anything"));
        s.model_visibility_enabled = false;
        assert!(s.model_visible("p", "other"));
        s.model_visibility_enabled = true;
        s.remove_model_visibility("p").unwrap();
        assert!(s.model_visible("p", "other"));
        assert!(s.remove_model_visibility("p").is_err());
        assert!(s.save_model_visibility(" ", set(&[])).is_err());
    }
}

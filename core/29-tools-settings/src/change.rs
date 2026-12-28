//! app_settings_change: set keyed settings by key, with
//! type checking and the original's refusal strings.
//!
//! Planning follows the original's plan step: unknown keys,
//! missing values, user only rows, and values that fail
//! the row's type check each land as a plain error line and
//! are not applied; a repeated key keeps the last value; a
//! change to the value a setting already holds is a no-op
//! and drops out. Applying writes the registry rows in one
//! save of the full settings set, then the registered rows
//! through the store's registered path, and every applied
//! change reports its before and after values, which is
//! the entry the run record keeps.

use serde_json::Value;

use crate::catalog::Catalog;
use crate::config::SettingsToolsConfig;
use crate::entry::{display_value, normalize};
use crate::store::SettingsStore;

/// One requested change, as the model sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRequest {
    /// The setting key, from app_settings_find.
    pub key: String,
    /// The new value as text, or None when the call
    /// carried no value for this key.
    pub value: Option<String>,
}

/// One applied change, with both values in display form.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Change {
    /// The setting key.
    pub key: String,
    /// The value before the change.
    pub before: String,
    /// The value after the change.
    pub after: String,
}

/// The result of one change call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeSet {
    /// Changes that were applied, in request order.
    pub applied: Vec<Change>,
    /// Plain refusal or failure lines for the rest.
    pub errors: Vec<String>,
    /// How many requests named the value already in place.
    pub noop_count: usize,
}

struct Planned {
    key: String,
    registered: bool,
    before: Value,
    after: Value,
}

/// Plan and apply one call's changes against the store.
/// The catalog must have been built from the store's
/// current settings, so the before values are the values
/// in effect when the call runs.
pub fn apply_changes(
    store: &mut dyn SettingsStore,
    catalog: &Catalog,
    config: &SettingsToolsConfig,
    requests: &[ChangeRequest],
) -> ChangeSet {
    let mut out = ChangeSet::default();
    if requests.len() > config.change_max_changes.max(1) as usize {
        out.errors.push(format!(
            "Too many changes in one call: the limit is {}. Nothing was changed.",
            config.change_max_changes.max(1)
        ));
        return out;
    }
    let mut planned: Vec<Planned> = Vec::new();
    for request in requests {
        let key = request.key.trim();
        let Some(entry) = catalog.get(key) else {
            out.errors
                .push(format!("Unknown setting \"{key}\". Use app_settings_find."));
            continue;
        };
        let Some(raw) = request.value.as_deref() else {
            out.errors.push(format!("{key} needs a value."));
            continue;
        };
        if entry.user_only {
            out.errors.push(format!(
                "{key} can only be set to {raw} by the user, never by the agent, so it was not changed."
            ));
            continue;
        }
        match normalize(key, &entry.kind, raw) {
            Ok(after) => {
                if after == entry.value {
                    out.noop_count += 1;
                    continue;
                }
                planned.retain(|row| row.key != key);
                planned.push(Planned {
                    key: key.to_string(),
                    registered: entry.section.is_some(),
                    before: entry.value.clone(),
                    after,
                });
            }
            Err(message) => out.errors.push(message),
        }
    }
    if planned.is_empty() {
        return out;
    }
    // Registry rows: set every planned key on one clone of
    // the current settings and save once, so a failed save
    // changes nothing.
    let registry: Vec<&Planned> = planned.iter().filter(|row| !row.registered).collect();
    if !registry.is_empty() {
        let current = store.current();
        let serialized = serde_json::to_value(&current).unwrap_or(Value::Null);
        let Some(mut object) = serialized.as_object().cloned() else {
            out.errors
                .push("The settings could not be read, so nothing was changed.".to_string());
            return out;
        };
        for row in &registry {
            object.insert(row.key.clone(), row.after.clone());
        }
        let merged: Result<pa_config::Settings, _> = serde_json::from_value(Value::Object(object));
        match merged {
            Ok(settings) => {
                if store.save(&settings).is_err() {
                    out.errors.push(
                        "The settings could not be saved, so nothing was changed.".to_string(),
                    );
                    return out;
                }
            }
            Err(_) => {
                out.errors
                    .push("A value did not fit its setting, so nothing was changed.".to_string());
                return out;
            }
        }
    }
    for row in planned {
        if row.registered {
            match store.set_registered(&row.key, &row.after) {
                Ok(before) => out.applied.push(Change {
                    key: row.key,
                    before: display_value(&before, 0),
                    after: display_value(&row.after, 0),
                }),
                Err(message) => out.errors.push(message),
            }
        } else {
            out.applied.push(Change {
                key: row.key,
                before: display_value(&row.before, 0),
                after: display_value(&row.after, 0),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{build_catalog, CatalogBuilder};
    use crate::entry::SettingKind;
    use crate::store::test_support::MemoryStore;

    fn run(store: &mut MemoryStore, requests: &[ChangeRequest]) -> ChangeSet {
        let catalog = build_catalog(&store.current(), 2000, "SETTINGS");
        apply_changes(store, &catalog, &SettingsToolsConfig::default(), requests)
    }

    fn req(key: &str, value: &str) -> ChangeRequest {
        ChangeRequest {
            key: key.to_string(),
            value: Some(value.to_string()),
        }
    }

    #[test]
    fn a_toggle_change_applies_with_before_and_after() {
        let mut store = MemoryStore::new();
        let before = store.current().tools_chat_enabled;
        let out = run(&mut store, &[req("tools_chat_enabled", "false")]);
        assert_eq!(out.applied.len(), 1);
        assert_eq!(out.applied[0].key, "tools_chat_enabled");
        assert_eq!(out.applied[0].before, before.to_string());
        assert_eq!(out.applied[0].after, "false");
        assert!(!store.current().tools_chat_enabled);
        assert_eq!(store.saves, 1);
    }

    #[test]
    fn unknown_key_refuses_with_the_original_wording() {
        let mut store = MemoryStore::new();
        let out = run(&mut store, &[req("no_such_key", "1")]);
        assert!(out.applied.is_empty());
        assert_eq!(
            out.errors,
            vec!["Unknown setting \"no_such_key\". Use app_settings_find.".to_string()]
        );
        assert_eq!(store.saves, 0);
    }

    #[test]
    fn bad_values_refuse_with_the_original_wordings() {
        let mut store = MemoryStore::new();
        let out = run(&mut store, &[req("tools_chat_enabled", "maybe")]);
        assert_eq!(
            out.errors,
            vec!["tools_chat_enabled is on/off: use true or false.".to_string()]
        );
        let out = run(&mut store, &[req("max_tokens", "4.5")]);
        assert_eq!(
            out.errors,
            vec!["max_tokens must be a whole number.".to_string()]
        );
        let out = run(&mut store, &[req("agent_settings_access", "LATER")]);
        assert_eq!(
            out.errors,
            vec!["agent_settings_access must be one of: OFF, ASK, ALLOWED.".to_string()]
        );
        assert_eq!(store.saves, 0);
    }

    #[test]
    fn missing_value_and_user_only_rows_refuse() {
        let mut store = MemoryStore::new();
        let missing = ChangeRequest {
            key: "max_tokens".to_string(),
            value: None,
        };
        let out = run(&mut store, &[missing]);
        assert_eq!(out.errors, vec!["max_tokens needs a value.".to_string()]);
        let out = run(&mut store, &[req("pulse_key", "new-knock")]);
        assert_eq!(out.errors.len(), 1);
        assert!(
            out.errors[0].starts_with("pulse_key can only be set to new-knock by the user"),
            "{}",
            out.errors[0]
        );
    }

    #[test]
    fn a_noop_change_applies_nothing() {
        let mut store = MemoryStore::new();
        let current = store.current().max_tokens;
        let out = run(&mut store, &[req("max_tokens", &current.to_string())]);
        assert!(out.applied.is_empty());
        assert!(out.errors.is_empty());
        assert_eq!(out.noop_count, 1);
        assert_eq!(store.saves, 0);
    }

    #[test]
    fn the_last_value_wins_for_a_repeated_key() {
        let mut store = MemoryStore::new();
        let out = run(
            &mut store,
            &[req("max_tokens", "111"), req("max_tokens", "222")],
        );
        assert_eq!(out.applied.len(), 1);
        assert_eq!(out.applied[0].after, "222");
        assert_eq!(store.current().max_tokens, 222);
    }

    #[test]
    fn past_the_cap_the_call_is_refused_whole() {
        let mut store = MemoryStore::new();
        let requests: Vec<ChangeRequest> = (0..17)
            .map(|i| req("max_tokens", &(100 + i).to_string()))
            .collect();
        let out = run(&mut store, &requests);
        assert!(out.applied.is_empty());
        assert_eq!(out.errors.len(), 1);
        assert!(out.errors[0].contains("Nothing was changed."));
        assert_eq!(store.saves, 0);
    }

    #[test]
    fn registered_rows_change_through_the_store() {
        let mut store = MemoryStore::new();
        store
            .registered
            .insert("my_section_level".to_string(), Value::from(3));
        let catalog = CatalogBuilder::from_settings(&store.current(), 2000, "SETTINGS")
            .register(
                "my_section_level",
                SettingKind::Integer { signed: false },
                "A level in a user made section.",
                "level custom",
                "My section",
                Value::from(3),
            )
            .build();
        let out = apply_changes(
            &mut store,
            &catalog,
            &SettingsToolsConfig::default(),
            &[req("my_section_level", "5")],
        );
        assert_eq!(out.applied.len(), 1);
        assert_eq!(out.applied[0].before, "3");
        assert_eq!(out.applied[0].after, "5");
        assert_eq!(store.registered["my_section_level"], Value::from(5));
    }
}

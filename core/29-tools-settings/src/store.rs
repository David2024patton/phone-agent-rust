//! The store seam: where the current settings live and
//! where a changed set is saved.
//!
//! This crate does no file work itself. The shell owns the
//! real settings (app-core's state and the settings.json
//! write) and implements this trait; tests implement it in
//! memory. Registered rows (custom sections, NG31) ride
//! the two registered methods: the section store reports a
//! row's current value and takes a checked write, and the
//! default implementations say there are no registered
//! rows, so a store with no sections behaves exactly like
//! the plain registry store.

use pa_config::Settings;
use serde_json::Value;

/// Where the tools read and write settings.
pub trait SettingsStore {
    /// The settings in effect right now.
    fn current(&self) -> Settings;

    /// Persist a full changed settings set. Err carries a
    /// plain words reason with no values in it.
    fn save(&mut self, settings: &Settings) -> Result<(), String>;

    /// The current value of one registered row, or None
    /// when this store has no such row.
    fn registered_value(&self, _key: &str) -> Option<Value> {
        None
    }

    /// Write one registered row with a checked value,
    /// returning the value it held before. The default
    /// refuses in plain words: no registered rows here.
    fn set_registered(&mut self, key: &str, _value: &Value) -> Result<Value, String> {
        Err(format!(
            "{key} belongs to a section that is not available here, so it was not changed."
        ))
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// An in memory store for this crate's tests.
    pub struct MemoryStore {
        /// The settings it holds.
        pub settings: Settings,
        /// Registered rows by key.
        pub registered: std::collections::HashMap<String, Value>,
        /// How many saves ran.
        pub saves: usize,
    }

    impl MemoryStore {
        /// A store holding the default settings.
        pub fn new() -> Self {
            Self {
                settings: Settings::default(),
                registered: std::collections::HashMap::new(),
                saves: 0,
            }
        }
    }

    impl SettingsStore for MemoryStore {
        fn current(&self) -> Settings {
            self.settings.clone()
        }

        fn save(&mut self, settings: &Settings) -> Result<(), String> {
            self.settings = settings.clone();
            self.saves += 1;
            Ok(())
        }

        fn registered_value(&self, key: &str) -> Option<Value> {
            self.registered.get(key).cloned()
        }

        fn set_registered(&mut self, key: &str, value: &Value) -> Result<Value, String> {
            match self.registered.insert(key.to_string(), value.clone()) {
                Some(before) => Ok(before),
                None => Err(format!("{key} is not a registered setting.")),
            }
        }
    }
}

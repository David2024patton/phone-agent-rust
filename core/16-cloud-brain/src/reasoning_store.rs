//! The global custom reasoning config store (NG10 R5):
//! every saved `CustomReasoningConfig`, keyed by the
//! routed-identity hash from `custom_reasoning`, in one
//! JSON file beside the app's settings.
//!
//! The shape is the plan's: get, put, and delete by key,
//! and nothing else. Configs live ONLY here (the
//! original keeps them only in its global settings); a
//! chat's selection carries just the chosen level name
//! per key. The file is small (one entry per model the
//! user has customized), so each operation loads,
//! mutates, and saves the whole map; a missing or
//! unreadable file reads as an empty store, and a failed
//! save reports false rather than pretending.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::custom_reasoning::CustomReasoningConfig;

/// The store over one JSON file.
pub struct ReasoningConfigStore {
    path: PathBuf,
}

impl ReasoningConfigStore {
    /// A store over the file at `path` (the app core
    /// roots it at `files_dir/reasoning_configs.json`).
    pub fn new(path: PathBuf) -> ReasoningConfigStore {
        ReasoningConfigStore { path }
    }

    /// The config stored under `key`, or `None`.
    pub fn get(&self, key: &str) -> Option<CustomReasoningConfig> {
        self.load().get(key).cloned()
    }

    /// Store `config` under `key`, replacing any config
    /// already there. False when the save failed.
    pub fn put(&self, key: &str, config: &CustomReasoningConfig) -> bool {
        let mut map = self.load();
        map.insert(key.to_owned(), config.clone());
        self.save(&map)
    }

    /// Delete the config under `key`. False when the key
    /// was absent or the save failed.
    pub fn delete(&self, key: &str) -> bool {
        let mut map = self.load();
        if map.remove(key).is_none() {
            return false;
        }
        self.save(&map)
    }

    /// Every key currently stored, sorted (the map's own
    /// order): the dashboard surface for what is
    /// customized, without reading configs out.
    pub fn keys(&self) -> Vec<String> {
        self.load().keys().cloned().collect()
    }

    fn load(&self) -> BTreeMap<String, CustomReasoningConfig> {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return BTreeMap::new();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn save(&self, map: &BTreeMap<String, CustomReasoningConfig>) -> bool {
        let Ok(text) = serde_json::to_string_pretty(map) else {
            return false;
        };
        std::fs::write(&self.path, text).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "pa-reasoning-store-test-{}-{}.json",
            std::process::id(),
            tag
        ))
    }

    fn config(levels: &[&str]) -> CustomReasoningConfig {
        CustomReasoningConfig {
            levels: levels.iter().map(|s| s.to_string()).collect(),
            mapping: String::new(),
        }
    }

    #[test]
    fn get_put_delete_round_trip() {
        let path = temp_path("round-trip");
        let _ = std::fs::remove_file(&path);
        let store = ReasoningConfigStore::new(path.clone());
        assert!(store.get("k1").is_none());
        assert!(store.put("k1", &config(&["Low", "High"])));
        assert_eq!(store.get("k1"), Some(config(&["Low", "High"])));
        assert!(store.put("k1", &config(&["On"])));
        assert_eq!(store.get("k1"), Some(config(&["On"])));
        assert_eq!(store.keys(), vec!["k1".to_owned()]);
        assert!(store.delete("k1"));
        assert!(store.get("k1").is_none());
        assert!(!store.delete("k1"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_bad_file_reads_as_an_empty_store() {
        let path = temp_path("bad");
        std::fs::write(&path, "{not json").unwrap();
        let store = ReasoningConfigStore::new(path.clone());
        assert!(store.get("k1").is_none());
        assert!(store.keys().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn two_keys_hold_independent_configs() {
        let path = temp_path("two-keys");
        let _ = std::fs::remove_file(&path);
        let store = ReasoningConfigStore::new(path.clone());
        assert!(store.put("aaa", &config(&["Low"])));
        assert!(store.put("bbb", &config(&["High"])));
        assert_eq!(store.get("aaa"), Some(config(&["Low"])));
        assert_eq!(store.get("bbb"), Some(config(&["High"])));
        assert!(store.delete("aaa"));
        assert_eq!(store.get("bbb"), Some(config(&["High"])));
        let _ = std::fs::remove_file(&path);
    }
}

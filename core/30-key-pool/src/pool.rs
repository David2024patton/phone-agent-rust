//! One provider's pool of API keys: the types and the
//! validation rules, mirroring the original's
//! `ProviderKeyPool` in `llm/ProviderControls.kt`.
//!
//! A key value is a secret. Nothing in this module formats a
//! value into a string: the pool's summary names the key count
//! and the rotate switch only, and validation errors name the
//! broken rule, never the value that broke it.

use pa_config::Settings;
use serde::{Deserialize, Serialize};

/// One named API key in a pool. The id is stable across edits
/// so the shell can keep the value in the KeyVault under
/// `<recordId>#<keyId>` while the label and the enabled switch
/// live in the pool metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolKey {
    /// Stable unique id for this key inside its pool.
    pub id: String,
    /// The person's name for this key; may be empty.
    #[serde(default)]
    pub label: String,
    /// The key value itself. Never logged, never formatted.
    pub value: String,
    /// Whether rotation may use this key.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

/// One provider's key pool: the keys in saved order and the
/// rotate switch. An empty pool means the provider still rides
/// its legacy single key, exactly as the original's empty pool
/// falls back to the record's own key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyPool {
    /// The keys, in the order the person saved them.
    #[serde(default)]
    pub keys: Vec<PoolKey>,
    /// Whether the start key advances per request.
    #[serde(default = "default_enabled")]
    pub rotate: bool,
}

impl Default for KeyPool {
    fn default() -> Self {
        KeyPool {
            keys: Vec::new(),
            rotate: true,
        }
    }
}

impl KeyPool {
    /// The validation error for this pool, in the original's
    /// plain words, or `None` when the pool is well formed.
    /// Every limit comes from the named `provider_key_pool_*`
    /// settings, never a literal here.
    pub fn error(&self, s: &Settings) -> Option<String> {
        if self.keys.len() > s.provider_key_pool_max_keys as usize {
            return Some(format!(
                "Use at most {} API keys.",
                s.provider_key_pool_max_keys
            ));
        }
        if self.keys.iter().any(|k| {
            k.id.is_empty()
                || k.id.chars().count() > s.provider_key_pool_max_id_chars as usize
                || k.label.chars().count() > s.provider_key_pool_max_label_chars as usize
        }) {
            return Some("Use a short name for each key.".to_owned());
        }
        let mut ids: Vec<&str> = self.keys.iter().map(|k| k.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != self.keys.len() {
            return Some("Each key must have a unique ID.".to_owned());
        }
        if self.keys.iter().any(|k| {
            k.value.is_empty()
                || k.value.chars().count() > s.provider_key_pool_max_value_chars as usize
                || !k.value.bytes().all(|b| (0x21..=0x7e).contains(&b))
        }) {
            return Some("Enter a valid API key without spaces or line breaks.".to_owned());
        }
        let mut values: Vec<&str> = self.keys.iter().map(|k| k.value.as_str()).collect();
        values.sort_unstable();
        values.dedup();
        if values.len() != self.keys.len() {
            return Some("Each API key must be different.".to_owned());
        }
        None
    }

    /// The enabled keys, in saved order: the only keys a
    /// request may ride.
    pub fn enabled(&self) -> Vec<&PoolKey> {
        self.keys.iter().filter(|k| k.enabled).collect()
    }

    /// The counts-only summary safe for diagnostics and
    /// telemetry: total keys, enabled keys, the rotate switch.
    /// Never carries a value, a label, or an id.
    pub fn summary(&self) -> String {
        format!(
            "key pool: {} keys, {} enabled, rotate {}",
            self.keys.len(),
            self.enabled().len(),
            if self.rotate { "on" } else { "off" }
        )
    }

    /// The older single-key editor's write, in the original's
    /// `replaceDefault` shape: change the first enabled key's
    /// value without deleting the rest of the pool. A blank
    /// value removes the first enabled key. A value already in
    /// the pool enables that key and removes the old default.
    pub fn replace_default(&self, value: &str) -> KeyPool {
        let mut keys = self.keys.clone();
        let index = keys.iter().position(|k| k.enabled);
        if value.is_empty() {
            if let Some(i) = index {
                keys.remove(i);
            }
        } else if let Some(same) = keys.iter().position(|k| k.value == value) {
            keys[same].enabled = true;
            if let Some(i) = index {
                if i != same {
                    keys.remove(i);
                }
            }
        } else if let Some(i) = index {
            keys[i].value = value.to_owned();
        } else {
            keys.push(PoolKey {
                id: String::new(),
                label: String::new(),
                value: value.to_owned(),
                enabled: true,
            });
        }
        KeyPool {
            keys,
            rotate: self.rotate,
        }
    }
}

//! Custom settings sections (NG31): user created sections
//! holding keyed values, beside the built in sections.
//!
//! Port shape from the original's CustomSettingsSections:
//! caps 24 sections, 40 char names, 60 items per section,
//! and the same icon vocabulary. Ours stores keyed string
//! values instead of links to built in controls, because
//! the task for NG31 is storage and surface: the sections
//! live in the settings store, render in Settings beside
//! the built ins, and are read and written through the
//! same keyed access (section id plus key) that NG32's
//! agent settings tools will call. Built in sections are
//! untouched by this module.
//!
//! Debugging: every refused edit returns a plain reason
//! string; the JNI layer writes that reason to the diag
//! log. Telemetry: event names only, never values, in
//! [`EVENT_CREATED`], [`EVENT_UPDATED`], [`EVENT_DELETED`],
//! [`EVENT_VALUE_SET`]; the JNI layer sends them through
//! the Beacon collector (pulse.itak.live/pulse).

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

/// Telemetry event: a custom section was created.
pub const EVENT_CREATED: &str = "custom_section_created";
/// Telemetry event: a custom section was renamed or moved.
pub const EVENT_UPDATED: &str = "custom_section_updated";
/// Telemetry event: a custom section was deleted.
pub const EVENT_DELETED: &str = "custom_section_deleted";
/// Telemetry event: a keyed value was set or removed.
pub const EVENT_VALUE_SET: &str = "custom_section_value_set";

/// Icon names a section can use, the original's list.
pub const ICONS: &[&str] = &[
    "TUNE", "STAR", "FAVORITE", "BOLT", "ROCKET", "CODE", "CHAT", "PALETTE", "MIC", "SHIELD",
    "BUILD", "FOLDER",
];

/// One keyed value inside a custom section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomEntry {
    /// The key, unique inside its section.
    pub key: String,
    /// The value, plain text.
    pub value: String,
}

/// One user created settings section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomSection {
    /// Stable id, unique across all custom sections.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Icon name from [`ICONS`]; unknown names fall back to TUNE at render.
    #[serde(default = "default_icon")]
    pub icon: String,
    /// Keyed values, in the order the user added them.
    #[serde(default)]
    pub entries: Vec<CustomEntry>,
}

fn default_icon() -> String {
    "TUNE".to_owned()
}

impl CustomSection {
    /// The value for `key`, if present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.value.as_str())
    }
}

impl Settings {
    fn check_name(&self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("section name is blank".to_owned());
        }
        if name.chars().count() as u32 > self.custom_sections_max_name_chars {
            return Err(format!(
                "section name is longer than {} characters",
                self.custom_sections_max_name_chars
            ));
        }
        Ok(name.to_owned())
    }

    fn check_key_value(&self, key: &str, value: &str) -> Result<(String, String), String> {
        let key = key.trim();
        if key.is_empty() {
            return Err("key is blank".to_owned());
        }
        if key.chars().count() as u32 > self.custom_sections_max_key_chars {
            return Err(format!(
                "key is longer than {} characters",
                self.custom_sections_max_key_chars
            ));
        }
        if value.chars().count() as u32 > self.custom_sections_max_value_chars {
            return Err(format!(
                "value is longer than {} characters",
                self.custom_sections_max_value_chars
            ));
        }
        Ok((key.to_owned(), value.to_owned()))
    }

    /// Validate a whole candidate list against the caps.
    /// Used by the bulk apply wire so a bad list changes nothing.
    pub fn validate_custom_sections(&self, sections: &[CustomSection]) -> Result<(), String> {
        if sections.len() as u32 > self.custom_sections_max_sections {
            return Err(format!(
                "more than {} custom sections",
                self.custom_sections_max_sections
            ));
        }
        let mut ids = std::collections::BTreeSet::new();
        for s in sections {
            if s.id.is_empty() || s.id.chars().count() > 100 || !ids.insert(s.id.clone()) {
                return Err("section id is blank, too long, or duplicated".to_owned());
            }
            self.check_name(&s.name)?;
            if s.icon.chars().count() > 40 {
                return Err("icon name is too long".to_owned());
            }
            if s.entries.len() as u32 > self.custom_sections_max_keys_per_section {
                return Err(format!(
                    "section {} has more than {} keys",
                    s.name, self.custom_sections_max_keys_per_section
                ));
            }
            let mut keys = std::collections::BTreeSet::new();
            for e in &s.entries {
                self.check_key_value(&e.key, &e.value)?;
                if !keys.insert(e.key.clone()) {
                    return Err(format!("duplicate key {} in section {}", e.key, s.name));
                }
            }
        }
        Ok(())
    }

    /// Replace the whole list after validation.
    pub fn set_custom_sections(&mut self, sections: Vec<CustomSection>) -> Result<(), String> {
        self.validate_custom_sections(&sections)?;
        self.custom_sections = sections;
        Ok(())
    }

    /// Create a section and return its id. The id is derived
    /// from the name plus a counter that keeps it unique, so
    /// no random source is needed and tests stay stable.
    pub fn create_custom_section(&mut self, name: &str, icon: &str) -> Result<String, String> {
        let name = self.check_name(name)?;
        if self.custom_sections.len() as u32 >= self.custom_sections_max_sections {
            return Err(format!(
                "already at the cap of {} custom sections",
                self.custom_sections_max_sections
            ));
        }
        let icon = if ICONS.contains(&icon) {
            icon.to_owned()
        } else {
            "TUNE".to_owned()
        };
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_owned();
        let base = if slug.is_empty() {
            "section".to_owned()
        } else {
            slug
        };
        let mut n = 1u32;
        let id = loop {
            let cand = if n == 1 {
                format!("custom-{base}")
            } else {
                format!("custom-{base}-{n}")
            };
            if self.custom_sections.iter().all(|s| s.id != cand) {
                break cand;
            }
            n += 1;
        };
        self.custom_sections.push(CustomSection {
            id: id.clone(),
            name,
            icon,
            entries: Vec::new(),
        });
        Ok(id)
    }

    /// Rename and reicon one section by id.
    pub fn update_custom_section(
        &mut self,
        id: &str,
        name: &str,
        icon: &str,
    ) -> Result<(), String> {
        let name = self.check_name(name)?;
        let s = self
            .custom_sections
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("no custom section with id {id}"))?;
        s.name = name;
        if ICONS.contains(&icon) {
            s.icon = icon.to_owned();
        }
        Ok(())
    }

    /// Delete one section by id.
    pub fn delete_custom_section(&mut self, id: &str) -> Result<(), String> {
        let before = self.custom_sections.len();
        self.custom_sections.retain(|s| s.id != id);
        if self.custom_sections.len() == before {
            return Err(format!("no custom section with id {id}"));
        }
        Ok(())
    }

    /// Move one top level section by delta (-1 or +1).
    pub fn move_custom_section(&mut self, id: &str, delta: i32) -> Result<(), String> {
        let from = self
            .custom_sections
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| format!("no custom section with id {id}"))?;
        let to = from as i32 + delta;
        if to < 0 || to as usize >= self.custom_sections.len() {
            return Ok(());
        }
        self.custom_sections.swap(from, to as usize);
        Ok(())
    }

    /// Keyed read: the same access shape NG32 tools use.
    pub fn custom_setting_get(&self, section_id: &str, key: &str) -> Option<&str> {
        self.custom_sections
            .iter()
            .find(|s| s.id == section_id)
            .and_then(|s| s.get(key))
    }

    /// Keyed write: set or replace one value. A new key is
    /// refused past the per section cap.
    pub fn custom_setting_set(
        &mut self,
        section_id: &str,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        let (key, value) = self.check_key_value(key, value)?;
        let max = self.custom_sections_max_keys_per_section;
        let s = self
            .custom_sections
            .iter_mut()
            .find(|s| s.id == section_id)
            .ok_or_else(|| format!("no custom section with id {section_id}"))?;
        if let Some(e) = s.entries.iter_mut().find(|e| e.key == key) {
            e.value = value;
            return Ok(());
        }
        if s.entries.len() as u32 >= max {
            return Err(format!("section already holds {max} keys"));
        }
        s.entries.push(CustomEntry { key, value });
        Ok(())
    }

    /// Keyed delete.
    pub fn custom_setting_remove(&mut self, section_id: &str, key: &str) -> Result<(), String> {
        let s = self
            .custom_sections
            .iter_mut()
            .find(|s| s.id == section_id)
            .ok_or_else(|| format!("no custom section with id {section_id}"))?;
        let before = s.entries.len();
        s.entries.retain(|e| e.key != key);
        if s.entries.len() == before {
            return Err(format!("no key {key} in section {section_id}"));
        }
        Ok(())
    }

    /// Find a section by id.
    pub fn custom_section(&self, id: &str) -> Option<&CustomSection> {
        self.custom_sections.iter().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn create_get_set_remove_round_trip() {
        let mut s = settings();
        let id = s.create_custom_section("Field notes", "STAR").unwrap();
        assert_eq!(s.custom_sections.len(), 1);
        s.custom_setting_set(&id, "gate_code", "1234").unwrap();
        s.custom_setting_set(&id, "gate_code", "5678").unwrap();
        assert_eq!(s.custom_setting_get(&id, "gate_code"), Some("5678"));
        assert_eq!(s.custom_sections[0].entries.len(), 1);
        s.custom_setting_remove(&id, "gate_code").unwrap();
        assert_eq!(s.custom_setting_get(&id, "gate_code"), None);
        s.delete_custom_section(&id).unwrap();
        assert!(s.custom_sections.is_empty());
    }

    #[test]
    fn caps_are_refused() {
        let mut s = settings();
        s.custom_sections_max_sections = 1;
        s.custom_sections_max_keys_per_section = 1;
        let id = s.create_custom_section("One", "TUNE").unwrap();
        assert!(s.create_custom_section("Two", "TUNE").is_err());
        s.custom_setting_set(&id, "a", "1").unwrap();
        assert!(s.custom_setting_set(&id, "b", "2").is_err());
        assert!(s.create_custom_section(&"x".repeat(41), "TUNE").is_err());
    }

    #[test]
    fn unknown_icon_falls_back_and_ids_stay_unique() {
        let mut s = settings();
        let a = s.create_custom_section("Dup", "NOPE").unwrap();
        let b = s.create_custom_section("Dup", "BOLT").unwrap();
        assert_ne!(a, b);
        assert_eq!(s.custom_section(&a).unwrap().icon, "TUNE");
        assert_eq!(s.custom_section(&b).unwrap().icon, "BOLT");
    }

    #[test]
    fn bulk_validate_rejects_duplicates() {
        let s = settings();
        let bad = vec![CustomSection {
            id: "x".into(),
            name: "X".into(),
            icon: "TUNE".into(),
            entries: vec![
                CustomEntry {
                    key: "k".into(),
                    value: "1".into(),
                },
                CustomEntry {
                    key: "k".into(),
                    value: "2".into(),
                },
            ],
        }];
        assert!(s.validate_custom_sections(&bad).is_err());
    }

    #[test]
    fn move_swaps_order() {
        let mut s = settings();
        let a = s.create_custom_section("A", "TUNE").unwrap();
        let _b = s.create_custom_section("B", "TUNE").unwrap();
        s.move_custom_section(&a, 1).unwrap();
        assert_eq!(s.custom_sections[0].name, "B");
    }
}

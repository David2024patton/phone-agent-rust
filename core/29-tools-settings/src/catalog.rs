//! The agent settings catalog: generated from the real
//! settings registry.
//!
//! build_catalog serializes the 01-config Settings (the
//! registry every module reads) and turns every named
//! top level field into one catalog row with its key, its
//! type, and its current value. Because the rows come from
//! the registry itself, a setting added to 01-config joins
//! the catalog the next time it is built, with no edit
//! here.
//!
//! Two overlays ride on top of the generated rows:
//! - curated words for a handful of rows the model looks
//!   up most (plain about text, search keywords, and the
//!   one choice list the registry stores as free text,
//!   agent_settings_access);
//! - safety marks: a key whose name marks it as a
//!   credential (ending in _key, or carrying secret or
//!   password) is user only and its value is never printed.
//!
//! Custom sections (NG31) join through CatalogBuilder:
//! a section registers its rows with register, and the
//! built catalog searches and describes them beside the
//! registry rows. Registered rows carry their current
//! value with them and are changed through the store's
//! registered write path (see store.rs), never through
//! the Settings fields.

use pa_config::Settings;
use serde_json::Value;

use crate::entry::{display_value, SettingKind};

/// One row of the catalog: a keyed setting the agent can
/// find, read, and (unless user only) change.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CatalogEntry {
    /// The stable key the model uses.
    pub key: String,
    /// How the value is shaped.
    pub kind: SettingKind,
    /// Plain words about the setting, for the model.
    pub about: String,
    /// Extra search words that are not in the key.
    pub keywords: String,
    /// True when only the user may set this row: the
    /// agent can read it but a change is refused and the
    /// user is pointed at the Settings page instead.
    pub user_only: bool,
    /// True when the current value is never printed, for
    /// credential shaped keys.
    pub value_hidden: bool,
    /// The custom section this row was registered under,
    /// or None for a registry row.
    pub section: Option<String>,
    /// The current value, read when the catalog was built.
    pub value: Value,
}

/// The built catalog: rows in key order, plus the page
/// label every row lives under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Catalog {
    /// Every row, registry rows and registered rows.
    pub entries: Vec<CatalogEntry>,
    /// The page label find lines print.
    pub page_label: String,
}

impl Catalog {
    /// The row for `key`, or None when the catalog has no
    /// such key.
    pub fn get(&self, key: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    /// One line for the model, in the original's shape:
    /// key, current value, allowed values, page, about.
    pub fn describe(&self, entry: &CatalogEntry, value_max_chars: u32) -> String {
        let current = if entry.value_hidden {
            "(hidden)".to_string()
        } else if matches!(entry.kind, SettingKind::Text { .. }) {
            let shown = display_value(&entry.value, value_max_chars);
            format!("\"{shown}\"")
        } else {
            display_value(&entry.value, value_max_chars)
        };
        let limit = if entry.user_only {
            " · only the user can set it"
        } else {
            ""
        };
        let section = entry
            .section
            .as_ref()
            .map(|name| format!(" · section {name}"))
            .unwrap_or_default();
        format!(
            "{} = {} ({}) · {}{}{} · {}",
            entry.key,
            current,
            entry.kind.allowed_words(),
            self.page_label,
            section,
            limit,
            entry.about
        )
    }
}

/// Curated words for one generated row.
struct Overlay {
    key: &'static str,
    about: &'static str,
    keywords: &'static str,
    choice: Option<&'static [&'static str]>,
}

const OVERLAYS: &[Overlay] = &[
    Overlay {
        key: "agent_settings_access",
        about: "Whether the agent may change app settings when asked in a conversation: OFF refuses every change, ASK makes every change wait for the user's approval in the chat, ALLOWED lets ordinary changes apply at once.",
        keywords: "agent permissions settings changes approval access",
        choice: Some(&["OFF", "ASK", "ALLOWED"]),
    },
    Overlay {
        key: "tools_settings_enabled",
        about: "The master switch for the agent settings tools (find and change).",
        keywords: "settings tools master switch",
        choice: None,
    },
    Overlay {
        key: "max_tokens",
        about: "Cap on tokens generated per reply.",
        keywords: "reply length generation cap tokens",
        choice: None,
    },
    Overlay {
        key: "n_ctx",
        about: "Inference context size, in tokens.",
        keywords: "context window size tokens",
        choice: None,
    },
    Overlay {
        key: "sampler_temp",
        about: "Sampling temperature for the local brain: higher is more random.",
        keywords: "temperature randomness creativity sampling",
        choice: None,
    },
    Overlay {
        key: "system_prompt",
        about: "The system prompt the local brain starts from.",
        keywords: "system prompt instructions",
        choice: None,
    },
];

fn overlay_for(key: &str) -> Option<&'static Overlay> {
    OVERLAYS.iter().find(|overlay| overlay.key == key)
}

/// True when a key's name marks it as a credential the
/// agent must never read out or set.
fn credential_shaped(key: &str) -> bool {
    key.ends_with("_key") || key.contains("secret") || key.contains("password")
}

fn kind_for(value: &Value, text_max_chars: u32) -> SettingKind {
    match value {
        Value::Bool(_) => SettingKind::Toggle,
        Value::Number(number) => {
            if number.is_f64() {
                SettingKind::Number
            } else {
                // Every integer field in the registry is
                // unsigned today (u32, u64, usize), so an
                // integer row is unsigned. A future signed
                // field registers its own row shape through
                // the builder instead of relying on this
                // inference.
                SettingKind::Integer { signed: false }
            }
        }
        Value::String(_) => SettingKind::Text {
            max_chars: text_max_chars,
        },
        _ => SettingKind::Structured,
    }
}

/// Builds catalogs: start from the registry rows for one
/// Settings value, then register extra rows (custom
/// sections, NG31) before building.
pub struct CatalogBuilder {
    entries: Vec<CatalogEntry>,
    page_label: String,
    text_max_chars: u32,
}

impl CatalogBuilder {
    /// Start a catalog from the current settings: one
    /// generated row per named registry field.
    pub fn from_settings(settings: &Settings, text_max_chars: u32, page_label: &str) -> Self {
        let mut entries = Vec::new();
        if let Value::Object(map) =
            serde_json::to_value(settings).unwrap_or(Value::Object(serde_json::Map::new()))
        {
            for (key, value) in map {
                let overlay = overlay_for(&key);
                let kind = match overlay.and_then(|row| row.choice) {
                    Some(options) => SettingKind::Choice {
                        options: options.iter().map(|word| word.to_string()).collect(),
                    },
                    None => kind_for(&value, text_max_chars),
                };
                let hidden = credential_shaped(&key);
                entries.push(CatalogEntry {
                    about: overlay
                        .map(|row| row.about.to_string())
                        .unwrap_or_else(|| format!("The {} setting.", key.replace('_', " "))),
                    keywords: overlay
                        .map(|row| row.keywords.to_string())
                        .unwrap_or_default(),
                    user_only: hidden || matches!(kind, SettingKind::Structured),
                    value_hidden: hidden,
                    key,
                    kind,
                    section: None,
                    value,
                });
            }
        }
        entries.sort_by(|a, b| a.key.cmp(&b.key));
        Self {
            entries,
            page_label: page_label.to_string(),
            text_max_chars,
        }
    }

    /// Register one extra row, the custom sections path:
    /// the row joins the catalog under its section name
    /// with the current value the section reports. A key
    /// that is already in the catalog keeps the first row.
    pub fn register(
        mut self,
        key: &str,
        kind: SettingKind,
        about: &str,
        keywords: &str,
        section: &str,
        value: Value,
    ) -> Self {
        if self.entries.iter().any(|entry| entry.key == key) {
            return self;
        }
        self.entries.push(CatalogEntry {
            key: key.to_string(),
            kind,
            about: about.to_string(),
            keywords: keywords.to_string(),
            user_only: false,
            value_hidden: false,
            section: Some(section.to_string()),
            value,
        });
        self.entries.sort_by(|a, b| a.key.cmp(&b.key));
        self
    }

    /// The text cap this builder was started with, for
    /// callers registering text rows of their own.
    pub fn text_max_chars(&self) -> u32 {
        self.text_max_chars
    }

    /// Finish the catalog.
    pub fn build(self) -> Catalog {
        Catalog {
            entries: self.entries,
            page_label: self.page_label,
        }
    }
}

/// Build the catalog for the current settings with no
/// registered rows.
pub fn build_catalog(settings: &Settings, text_max_chars: u32, page_label: &str) -> Catalog {
    CatalogBuilder::from_settings(settings, text_max_chars, page_label).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        build_catalog(&Settings::default(), 2000, "SETTINGS")
    }

    #[test]
    fn catalog_covers_every_registry_field() {
        let settings = Settings::default();
        let map = serde_json::to_value(&settings).unwrap();
        let fields = map.as_object().unwrap().len();
        let catalog = catalog();
        assert_eq!(catalog.entries.len(), fields);
        assert!(catalog.get("max_tokens").is_some());
        assert!(catalog.get("tools_settings_enabled").is_some());
        assert!(catalog.get("no_such_setting").is_none());
    }

    #[test]
    fn kinds_come_from_the_registry_values() {
        let catalog = catalog();
        assert_eq!(
            catalog.get("tools_settings_enabled").unwrap().kind,
            SettingKind::Toggle
        );
        assert_eq!(
            catalog.get("max_tokens").unwrap().kind,
            SettingKind::Integer { signed: false }
        );
        assert_eq!(
            catalog.get("sampler_temp").unwrap().kind,
            SettingKind::Number
        );
        assert!(matches!(
            catalog.get("system_prompt").unwrap().kind,
            SettingKind::Text { .. }
        ));
    }

    #[test]
    fn access_row_is_a_choice_with_the_original_words() {
        let catalog = catalog();
        let row = catalog.get("agent_settings_access").unwrap();
        assert_eq!(
            row.kind,
            SettingKind::Choice {
                options: vec!["OFF".into(), "ASK".into(), "ALLOWED".into()]
            }
        );
        assert_eq!(row.value, Value::String("ALLOWED".into()));
    }

    #[test]
    fn credential_rows_are_hidden_and_user_only() {
        let catalog = catalog();
        let row = catalog.get("pulse_key").unwrap();
        assert!(row.value_hidden);
        assert!(row.user_only);
        let line = catalog.describe(row, 80);
        assert!(line.contains("(hidden)"), "{line}");
        assert!(!line.contains(&Settings::default().pulse_key), "{line}");
    }

    #[test]
    fn registered_rows_join_by_registration() {
        let catalog = CatalogBuilder::from_settings(&Settings::default(), 2000, "SETTINGS")
            .register(
                "my_section_level",
                SettingKind::Integer { signed: false },
                "A level in a user made section.",
                "level custom",
                "My section",
                Value::from(3),
            )
            .build();
        let row = catalog.get("my_section_level").unwrap();
        assert_eq!(row.section.as_deref(), Some("My section"));
        let line = catalog.describe(row, 80);
        assert!(line.contains("section My section"), "{line}");
        assert!(line.contains("= 3"), "{line}");
    }

    #[test]
    fn describe_line_carries_key_value_allowed_and_about() {
        let catalog = catalog();
        let row = catalog.get("max_tokens").unwrap();
        let line = catalog.describe(row, 80);
        assert!(line.starts_with("max_tokens = "), "{line}");
        assert!(line.contains("a whole number"), "{line}");
        assert!(line.contains("SETTINGS"), "{line}");
    }
}

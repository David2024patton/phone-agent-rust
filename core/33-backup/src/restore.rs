//! Restore: preview, then apply, with an honest report.
//!
//! The store is a trait so the merge rules are testable
//! without a phone: app-core implements it over the live
//! settings and the thread store; tests implement it in
//! memory.
//!
//! Merge rules, ported from the original's chat backup:
//! a chat whose id is already on the phone is skipped,
//! never overwritten and never duplicated, and the skip
//! is counted and reported. Settings replace the portable
//! document, after the credential strip: fields a package
//! carries that are credential-shaped are dropped and
//! counted, never planted. Validation of the whole
//! package happens in `decode_package` before any write,
//! so a refused package applies nothing at all.

use serde_json::Value;

use crate::config::BackupConfig;
use crate::package::{decode_package, PackageError};
use crate::sanitize::strip_credentials;

/// The data a restore reads from and writes to.
pub trait BackupStore {
    /// The current settings document.
    fn settings(&self) -> Value;
    /// Ids of chats already on the phone.
    fn chat_ids(&self) -> Vec<String>;
    /// One chat record by id, when present.
    fn load_chat(&self, id: &str) -> Option<Value>;
    /// Save one chat record (a new id; existing ids are
    /// never handed here by the merge).
    fn save_chat(&mut self, chat: &Value);
    /// Replace the settings document.
    fn replace_settings(&mut self, settings: &Value);
}

/// An in-memory store, for tests and previews.
#[derive(Debug, Default)]
pub struct MemoryStore {
    /// The settings document.
    pub settings: Value,
    /// Chat records by id, in save order.
    pub chats: Vec<Value>,
}

impl BackupStore for MemoryStore {
    fn settings(&self) -> Value {
        self.settings.clone()
    }

    fn chat_ids(&self) -> Vec<String> {
        self.chats
            .iter()
            .filter_map(|chat| chat.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect()
    }

    fn load_chat(&self, id: &str) -> Option<Value> {
        self.chats
            .iter()
            .find(|chat| chat.get("id").and_then(Value::as_str) == Some(id))
            .cloned()
    }

    fn save_chat(&mut self, chat: &Value) {
        self.chats.push(chat.clone());
    }

    fn replace_settings(&mut self, settings: &Value) {
        self.settings = settings.clone();
    }
}

/// What a restore did, or would do, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RestoreReport {
    /// Chats brought in.
    pub restored_chats: usize,
    /// Messages across the brought-in chats.
    pub restored_messages: usize,
    /// Chats skipped because the id is already on the
    /// phone.
    pub skipped_existing_chats: usize,
    /// Credential fields dropped from the incoming
    /// package instead of planted.
    pub skipped_credential_fields: usize,
    /// Whether the settings document was (or would be)
    /// replaced.
    pub settings_restored: bool,
    /// Plain report lines for the surface, in order.
    pub lines: Vec<String>,
}

impl RestoreReport {
    /// The report as one plain text block, lines joined.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
}

fn plan_lines(
    restored: usize,
    messages: usize,
    skipped: usize,
    stripped: usize,
    applied: bool,
) -> Vec<String> {
    let verb = if applied { "Restored" } else { "Would restore" };
    let mut lines = vec![
        format!("{verb} {restored} chats with {messages} messages."),
        "Settings were replaced with the backup settings.".to_owned(),
    ];
    if skipped > 0 {
        lines.push(format!(
            "Skipped {skipped} chats that are already on this phone. Existing chats are never overwritten."
        ));
    }
    if stripped > 0 {
        lines.push(format!(
            "Left out {stripped} credential fields from the backup. Sign in again where the app asks."
        ));
    }
    lines
}

/// Preview a restore against the store: validates the
/// whole package and reports what an apply would do,
/// writing nothing.
pub fn preview_restore(
    text: &str,
    store: &dyn BackupStore,
    config: &BackupConfig,
) -> Result<RestoreReport, PackageError> {
    let package = decode_package(text, config)?;
    let existing: Vec<String> = store.chat_ids();
    let mut restored = 0usize;
    let mut messages = 0usize;
    let mut skipped = 0usize;
    for chat in &package.chats {
        let id = chat.get("id").and_then(Value::as_str).unwrap_or("");
        if existing.iter().any(|have| have == id) {
            skipped += 1;
        } else {
            restored += 1;
            messages += chat
                .get("messages")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
        }
    }
    let mut settings = package.settings.clone();
    let stripped = strip_credentials(&mut settings);
    Ok(RestoreReport {
        restored_chats: restored,
        restored_messages: messages,
        skipped_existing_chats: skipped,
        skipped_credential_fields: stripped,
        settings_restored: true,
        lines: plan_lines(restored, messages, skipped, stripped, false),
    })
}

/// Apply a restore: the package is validated whole
/// first, so a refusal applies nothing. Chats merge
/// (existing ids skipped), settings replace after the
/// credential strip.
pub fn apply_restore(
    text: &str,
    store: &mut dyn BackupStore,
    config: &BackupConfig,
) -> Result<RestoreReport, PackageError> {
    let package = decode_package(text, config)?;
    let existing: Vec<String> = store.chat_ids();
    let mut settings = package.settings.clone();
    let stripped = strip_credentials(&mut settings);
    let mut restored = 0usize;
    let mut messages = 0usize;
    let mut skipped = 0usize;
    for chat in &package.chats {
        let id = chat.get("id").and_then(Value::as_str).unwrap_or("");
        if existing.iter().any(|have| have == id) {
            skipped += 1;
            continue;
        }
        let mut clean = chat.clone();
        strip_credentials(&mut clean);
        messages += clean
            .get("messages")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        store.save_chat(&clean);
        restored += 1;
    }
    store.replace_settings(&settings);
    Ok(RestoreReport {
        restored_chats: restored,
        restored_messages: messages,
        skipped_existing_chats: skipped,
        skipped_credential_fields: stripped,
        settings_restored: true,
        lines: plan_lines(restored, messages, skipped, stripped, true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::build_package;
    use serde_json::json;

    fn config() -> BackupConfig {
        BackupConfig::default()
    }

    fn chat(id: &str, text: &str) -> Value {
        json!({
            "id": id,
            "title": "Chat",
            "createdMs": 1,
            "updatedMs": 2,
            "messages": [{"role": "user", "text": text, "tsMs": 1}]
        })
    }

    #[test]
    fn round_trip_restores_settings_and_chats() {
        let settings = json!({"theme": "dark", "max_tokens": 512});
        let text = build_package(
            &settings,
            &[chat("c1", "hello"), chat("c2", "world")],
            &config(),
            7,
            "0.36.97",
        )
        .unwrap();
        let mut store = MemoryStore {
            settings: json!({"theme": "light"}),
            chats: vec![],
        };
        let report = apply_restore(&text, &mut store, &config()).unwrap();
        assert_eq!(report.restored_chats, 2);
        assert_eq!(report.restored_messages, 2);
        assert_eq!(report.skipped_existing_chats, 0);
        assert!(report.settings_restored);
        assert_eq!(store.settings["theme"], "dark");
        assert_eq!(
            store.load_chat("c1").unwrap()["messages"][0]["text"],
            "hello"
        );
        assert_eq!(
            store.load_chat("c2").unwrap()["messages"][0]["text"],
            "world"
        );

        // A second restore of the same package is a
        // no-op for chats: both ids already exist.
        let again = apply_restore(&text, &mut store, &config()).unwrap();
        assert_eq!(again.restored_chats, 0);
        assert_eq!(again.skipped_existing_chats, 2);
        assert_eq!(store.chats.len(), 2);
    }

    #[test]
    fn preview_writes_nothing() {
        let text = build_package(&json!({"a": 1}), &[chat("c1", "hi")], &config(), 1, "x").unwrap();
        let store = MemoryStore {
            settings: json!({"a": 0}),
            chats: vec![chat("c1", "old")],
        };
        let preview = preview_restore(&text, &store, &config()).unwrap();
        assert_eq!(preview.restored_chats, 0);
        assert_eq!(preview.skipped_existing_chats, 1);
        assert_eq!(store.settings["a"], 0);
        assert_eq!(store.chats.len(), 1);
    }

    #[test]
    fn tampered_package_applies_nothing() {
        let text = build_package(
            &json!({"theme": "dark"}),
            &[chat("c1", "hi")],
            &config(),
            1,
            "x",
        )
        .unwrap();
        let tampered = text.replace("dark", "evil");
        let mut store = MemoryStore {
            settings: json!({"theme": "light"}),
            chats: vec![],
        };
        let refused = apply_restore(&tampered, &mut store, &config());
        assert!(refused.is_err());
        assert_eq!(store.settings["theme"], "light");
        assert!(store.chats.is_empty());
    }

    #[test]
    fn export_carries_no_credential_fields() {
        let settings = json!({
            "theme": "dark",
            "api_key": "sk-live",
            "providers": [{"id": "p", "bot_token": "123:abc"}],
            "pulse_key": "knock"
        });
        let mut leaky_chat = chat("c1", "hi");
        leaky_chat["api_key"] = json!("sk-chat");
        let text = build_package(&settings, &[leaky_chat], &config(), 1, "x").unwrap();
        assert!(!text.contains("sk-live"));
        assert!(!text.contains("123:abc"));
        assert!(!text.contains("sk-chat"));
        let package = crate::package::decode_package(&text, &config()).unwrap();
        assert_eq!(package.manifest.stripped_fields, 4);
        assert_eq!(
            crate::sanitize::count_credential_fields(&serde_json::to_value(&package).unwrap()),
            0
        );
    }

    #[test]
    fn restore_never_plants_credentials_from_a_foreign_package() {
        // A package built elsewhere, with a valid checksum
        // over credential fields, still loses them at the
        // restore door.
        let settings = json!({"theme": "dark"});
        let text = build_package(&settings, &[], &config(), 1, "x").unwrap();
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["settings"]["api_key"] = json!("sk-planted");
        // Re-sign the tampered payload the way a foreign
        // writer would, so only the strip can save us.
        let manifest = crate::package::Manifest {
            chats: 0,
            messages: 0,
            settings_present: true,
            stripped_fields: 0,
            app_version: "x".to_owned(),
        };
        let payload = json!({
            "format": value["format"],
            "version": value["version"],
            "exported_at_ms": value["exported_at_ms"],
            "manifest": manifest,
            "settings": value["settings"],
            "chats": value["chats"],
        });
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(payload.to_string().as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        value["checksum"] = json!(hex);
        let mut store = MemoryStore::default();
        let report = apply_restore(&value.to_string(), &mut store, &config()).unwrap();
        assert_eq!(report.skipped_credential_fields, 1);
        assert!(store.settings.get("api_key").is_none());
        assert_eq!(store.settings["theme"], "dark");
    }
}

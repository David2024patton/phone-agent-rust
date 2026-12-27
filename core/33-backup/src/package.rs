//! The one package shape: build it, and read it back
//! with whole-package validation.
//!
//! A package is one JSON document:
//!
//! ```json
//! {"format": "...", "version": 1, "exported_at_ms": 0,
//!  "manifest": {"chats": 0, "messages": 0,
//!    "settings_present": true, "stripped_fields": 0,
//!    "app_version": "..."},
//!  "settings": {...}, "chats": [{...thread...}],
//!  "checksum": "<sha256 hex over the payload above>"}
//! ```
//!
//! Reading validates everything before anything is
//! applied: size, JSON shape, the format word, the
//! version, the caps, every chat's shape, the manifest
//! counts, and the checksum. Any failure is a refusal of
//! the whole package with a plain reason, so a restore is
//! never half-applied from a damaged or foreign file.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::config::BackupConfig;
use crate::sanitize::{count_credential_fields, strip_credentials};

/// A refusal with a plain, user-facing reason. Reasons
/// never carry values from the package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageError(pub String);

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PackageError {}

fn err(message: &str) -> PackageError {
    PackageError(message.to_owned())
}

/// The package manifest: counts a restore preview can
/// show before reading any chat body in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    /// How many chats the package carries.
    pub chats: usize,
    /// How many messages across those chats.
    pub messages: usize,
    /// Whether a settings document rides along.
    pub settings_present: bool,
    /// Credential fields left out at export time.
    pub stripped_fields: usize,
    /// The app version that wrote the package.
    pub app_version: String,
}

impl Default for Manifest {
    fn default() -> Self {
        Manifest {
            chats: 0,
            messages: 0,
            settings_present: false,
            stripped_fields: 0,
            app_version: String::new(),
        }
    }
}

/// One validated backup package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupPackage {
    /// The format word (`backup_package_format`).
    pub format: String,
    /// The package shape version.
    pub version: u32,
    /// When the package was written, in epoch millis.
    pub exported_at_ms: i64,
    /// Counts and provenance.
    pub manifest: Manifest,
    /// The portable settings document, credentials
    /// already stripped.
    pub settings: Value,
    /// Thread records, exactly as the thread store keeps
    /// them, credentials already stripped.
    pub chats: Vec<Value>,
    /// SHA-256 hex over the canonical payload (every
    /// field above, in this struct's field order).
    pub checksum: String,
}

/// Whether a chat id is safe as a thread file name:
/// non-empty, at most 64 chars, only `[A-Za-z0-9_-]`.
/// Mirrors the thread store's own rule, so a package can
/// never name a path outside the threads folder.
fn valid_chat_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The message count of one chat record, or a refusal
/// when the record is not a chat shape this app keeps.
fn chat_messages(chat: &Value, config: &BackupConfig) -> Result<usize, PackageError> {
    let obj = chat
        .as_object()
        .ok_or_else(|| err("a chat in this backup is damaged"))?;
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| err("a chat in this backup is damaged"))?;
    if !valid_chat_id(id) {
        return Err(err("a chat in this backup is damaged"));
    }
    let messages = obj
        .get("messages")
        .and_then(Value::as_array)
        .ok_or_else(|| err("a chat in this backup is damaged"))?;
    if messages.len() > config.max_messages_per_chat as usize {
        return Err(err("a chat in this backup has too many messages"));
    }
    Ok(messages.len())
}

/// The canonical payload text the checksum covers.
fn payload_text(
    format: &str,
    version: u32,
    exported_at_ms: i64,
    manifest: &Manifest,
    settings: &Value,
    chats: &[Value],
) -> String {
    json!({
        "format": format,
        "version": version,
        "exported_at_ms": exported_at_ms,
        "manifest": manifest,
        "settings": settings,
        "chats": chats,
    })
    .to_string()
}

fn checksum_of(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Build a package from the live settings document and
/// chat records. Credential fields are stripped and
/// counted; if any credential-shaped field survives the
/// strip, the export is refused whole and nothing is
/// written. Returns the package text.
pub fn build_package(
    settings: &Value,
    chats: &[Value],
    config: &BackupConfig,
    exported_at_ms: i64,
    app_version: &str,
) -> Result<String, PackageError> {
    if !config.enabled {
        return Err(err("backups are turned off in settings"));
    }
    if chats.len() > config.max_chats as usize {
        return Err(err("there are too many chats to back up"));
    }
    let mut clean_settings = settings.clone();
    let mut stripped = strip_credentials(&mut clean_settings);
    if !clean_settings.is_object() {
        return Err(err("the settings could not be read for a backup"));
    }
    let mut clean_chats: Vec<Value> = Vec::with_capacity(chats.len());
    let mut messages = 0usize;
    for chat in chats {
        let mut clean = chat.clone();
        stripped += strip_credentials(&mut clean);
        messages += chat_messages(&clean, config)?;
        clean_chats.push(clean);
    }
    let manifest = Manifest {
        chats: clean_chats.len(),
        messages,
        settings_present: true,
        stripped_fields: stripped,
        app_version: app_version.to_owned(),
    };
    let checksum = checksum_of(&payload_text(
        &config.format,
        config.version,
        exported_at_ms,
        &manifest,
        &clean_settings,
        &clean_chats,
    ));
    let package = BackupPackage {
        format: config.format.clone(),
        version: config.version,
        exported_at_ms,
        manifest,
        settings: clean_settings,
        chats: clean_chats,
        checksum,
    };
    let value =
        serde_json::to_value(&package).map_err(|_| err("the backup could not be written"))?;
    if count_credential_fields(&value) > 0 {
        return Err(err(
            "the backup would carry a credential field, so nothing was written",
        ));
    }
    let text =
        serde_json::to_string(&package).map_err(|_| err("the backup could not be written"))?;
    if text.len() as u64 > config.max_package_bytes {
        return Err(err("the backup is too large to write"));
    }
    Ok(text)
}

/// Read and validate a whole package. Any problem refuses
/// the whole package; nothing is applied from a package
/// this function rejects.
pub fn decode_package(text: &str, config: &BackupConfig) -> Result<BackupPackage, PackageError> {
    if !config.enabled {
        return Err(err("backups are turned off in settings"));
    }
    if text.len() as u64 > config.max_package_bytes {
        return Err(err("this backup is too large for this phone"));
    }
    let package: BackupPackage = match serde_json::from_str(text) {
        Ok(package) => package,
        Err(_) => return Err(err("not a backup file")),
    };
    if package.format != config.format {
        return Err(err("not a backup file"));
    }
    if package.version == 0 {
        return Err(err("not a backup file"));
    }
    if package.version > config.version {
        return Err(err("this backup was written by a newer version of the app"));
    }
    if package.chats.len() > config.max_chats as usize {
        return Err(err("this backup has too many chats"));
    }
    if !package.settings.is_object() {
        return Err(err("the settings in this backup are damaged"));
    }
    let mut messages = 0usize;
    let mut seen: Vec<&str> = Vec::new();
    for chat in &package.chats {
        messages += chat_messages(chat, config)?;
        let id = chat
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| err("a chat in this backup is damaged"))?;
        if seen.contains(&id) {
            return Err(err("this backup lists the same chat twice"));
        }
        seen.push(id);
    }
    if package.manifest.chats != package.chats.len() || package.manifest.messages != messages {
        return Err(err(
            "this backup file is damaged or was changed after it was written",
        ));
    }
    let expect = checksum_of(&payload_text(
        &package.format,
        package.version,
        package.exported_at_ms,
        &package.manifest,
        &package.settings,
        &package.chats,
    ));
    if expect != package.checksum {
        return Err(err(
            "this backup file is damaged or was changed after it was written",
        ));
    }
    Ok(package)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config() -> BackupConfig {
        BackupConfig::default()
    }

    fn settings() -> Value {
        json!({"theme": "dark", "max_tokens": 512})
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
    fn build_and_decode_round_trip() {
        let text = build_package(
            &settings(),
            &[chat("c1", "hello")],
            &config(),
            42,
            "0.36.97",
        )
        .unwrap();
        let package = decode_package(&text, &config()).unwrap();
        assert_eq!(package.manifest.chats, 1);
        assert_eq!(package.manifest.messages, 1);
        assert_eq!(package.chats[0]["messages"][0]["text"], "hello");
        assert_eq!(package.settings["theme"], "dark");
    }

    #[test]
    fn foreign_package_is_refused() {
        let bad = decode_package("{\"hello\": true}", &config());
        assert_eq!(bad.unwrap_err().0, "not a backup file");
        let bad = decode_package("not json at all", &config());
        assert_eq!(bad.unwrap_err().0, "not a backup file");
    }

    #[test]
    fn newer_version_is_refused() {
        let text = build_package(&settings(), &[], &config(), 1, "x").unwrap();
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["version"] = json!(99);
        let bad = decode_package(&value.to_string(), &config());
        assert_eq!(
            bad.unwrap_err().0,
            "this backup was written by a newer version of the app"
        );
    }

    #[test]
    fn tampered_package_is_refused() {
        let text = build_package(&settings(), &[chat("c1", "hello")], &config(), 1, "x").unwrap();
        let tampered = text.replace("hello", "forged");
        let bad = decode_package(&tampered, &config());
        assert_eq!(
            bad.unwrap_err().0,
            "this backup file is damaged or was changed after it was written"
        );
    }
}

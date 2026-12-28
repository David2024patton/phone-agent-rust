//! The backup and restore `Core` JNI exports (KG41):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for the
//! Backups screen.
//!
//! Every export is a thin wire like the ones in
//! `crate::brief_jni`: gather the live facts, call
//! pa-backup (module 33-backup, which owns the behavior),
//! and hand the result back as JSON. The store the crate
//! works over lives here because this layer knows the
//! files dir: settings come from the global state, chats
//! from the thread store under `files_dir/threads`.
//!
//! Settings restore merges, never invents: the incoming
//! document's top-level fields land over the phone's own
//! current settings document, so a field the backup does
//! not carry (every credential field, by the module's
//! rule) keeps the value this phone already has. The
//! merged document is then read back through pa-config,
//! saved into state, and written to
//! `files_dir/settings.json` like every other settings
//! save in this crate.
//!
//! Secret handling, stated once for the whole file: no
//! setting value, chat title, or message text ever
//! reaches a diagnostic line or a pulse. Diagnostics here
//! carry only the module's count-only lines.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::JNIEnv;
use pa_backup::{BackupConfig, BackupStore};
use pa_config::Settings;
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;
use crate::threads;

/// The backup slice of the live settings.
fn backup_config(settings: &Settings) -> BackupConfig {
    BackupConfig {
        enabled: settings.backup_enabled,
        format: settings.backup_package_format.clone(),
        version: settings.backup_package_version,
        max_package_bytes: settings.backup_max_package_bytes,
        max_chats: settings.backup_max_chats,
        max_messages_per_chat: settings.backup_max_messages_per_chat,
    }
}

/// The pa-backup store over the live files: settings from
/// state, chats from the thread store.
struct LiveBackupStore {
    files_dir: PathBuf,
    settings: Value,
    restored_settings: Option<Value>,
}

impl LiveBackupStore {
    fn threads_root(&self) -> PathBuf {
        self.files_dir.join("threads")
    }
}

impl BackupStore for LiveBackupStore {
    fn settings(&self) -> Value {
        self.settings.clone()
    }

    fn chat_ids(&self) -> Vec<String> {
        let summaries = threads::list(&self.threads_root());
        let parsed: Value = serde_json::from_str(&summaries).unwrap_or(Value::Null);
        parsed
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn load_chat(&self, id: &str) -> Option<Value> {
        let text = threads::load(&self.threads_root(), id);
        if text.is_empty() {
            None
        } else {
            serde_json::from_str(&text).ok()
        }
    }

    fn save_chat(&mut self, chat: &Value) {
        threads::save(&self.threads_root(), &chat.to_string());
    }

    fn replace_settings(&mut self, settings: &Value) {
        // Merge over the phone's own document: fields the
        // backup does not carry keep this phone's values.
        let mut merged = self.settings.clone();
        if let (Some(base), Some(incoming)) = (merged.as_object_mut(), settings.as_object()) {
            for (key, value) in incoming {
                base.insert(key.clone(), value.clone());
            }
        }
        self.restored_settings = Some(merged);
    }
}

/// Build a store rooted at the live state, when setup
/// has run.
fn live_store() -> Option<LiveBackupStore> {
    state::with_state(|s| LiveBackupStore {
        files_dir: s.files_dir.clone(),
        settings: serde_json::to_value(&s.settings).unwrap_or_else(|_| json!({})),
        restored_settings: None,
    })
}

/// `Core.nativeBackupConfigJson`: the screen's named
/// settings (switch, file naming, and the two surface
/// wordings), as one JSON document.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBackupConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let doc = json!({
        "enabled": settings.backup_enabled,
        "extension": settings.backup_file_extension,
        "prefix": settings.backup_file_name_prefix,
        "includedNote": settings.backup_included_note,
        "exclusionNote": settings.backup_exclusion_note,
    });
    string_to_jstring(&mut env, &doc.to_string())
}

/// `Core.nativeBackupExport`: build the package from the
/// live settings and every chat. Answers
/// `{ok, text, chats, messages, stripped}` or
/// `{ok:false, error}` with the plain refusal.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBackupExport<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    now_ms: jlong,
) -> JString<'local> {
    let out = match live_store() {
        Some(store) => {
            let settings = state::settings_or_default();
            let config = backup_config(&settings);
            let mut chats: Vec<Value> = Vec::new();
            for id in store.chat_ids() {
                if let Some(chat) = store.load_chat(&id) {
                    chats.push(chat);
                }
            }
            match pa_backup::build_package(
                &store.settings(),
                &chats,
                &config,
                now_ms as i64,
                &settings_app_version(),
            ) {
                Ok(text) => {
                    let package = pa_backup::decode_package(&text, &config);
                    let (chats_n, messages, stripped) = match &package {
                        Ok(p) => (
                            p.manifest.chats,
                            p.manifest.messages,
                            p.manifest.stripped_fields,
                        ),
                        Err(_) => (0, 0, 0),
                    };
                    state::diag_log(&pa_backup::diag::export_note(chats_n, messages, stripped));
                    json!({
                        "ok": true,
                        "text": text,
                        "chats": chats_n,
                        "messages": messages,
                        "stripped": stripped,
                    })
                }
                Err(e) => {
                    state::diag_log(&pa_backup::diag::refused_note(&e.0));
                    json!({"ok": false, "error": e.0})
                }
            }
        }
        None => json!({"ok": false, "error": "the app is still starting"}),
    };
    string_to_jstring(&mut env, &out.to_string())
}

/// The app version from state, or empty before setup.
fn settings_app_version() -> String {
    state::with_state(|s| s.app_version.clone()).unwrap_or_default()
}

/// One report document for the preview and restore
/// answers.
fn report_doc(report: &pa_backup::RestoreReport) -> Value {
    json!({
        "ok": true,
        "restoredChats": report.restored_chats,
        "restoredMessages": report.restored_messages,
        "skippedChats": report.skipped_existing_chats,
        "skippedCredentialFields": report.skipped_credential_fields,
        "settingsRestored": report.settings_restored,
        "report": report.text(),
    })
}

/// `Core.nativeBackupPreview`: validate a package text
/// and report what a restore would do, writing nothing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBackupPreview<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let out = match live_store() {
        Some(store) => {
            let config = backup_config(&state::settings_or_default());
            match pa_backup::preview_restore(&text, &store, &config) {
                Ok(report) => report_doc(&report),
                Err(e) => {
                    state::diag_log(&pa_backup::diag::refused_note(&e.0));
                    json!({"ok": false, "error": e.0})
                }
            }
        }
        None => json!({"ok": false, "error": "the app is still starting"}),
    };
    string_to_jstring(&mut env, &out.to_string())
}

/// `Core.nativeBackupRestore`: validate a package text
/// whole, then apply it. On success the restored settings
/// are saved into state and to the settings file.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBackupRestore<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &text);
    let out = match live_store() {
        Some(mut store) => {
            let config = backup_config(&state::settings_or_default());
            match pa_backup::apply_restore(&text, &mut store, &config) {
                Ok(report) => {
                    state::diag_log(&pa_backup::diag::restore_note(
                        report.restored_chats,
                        report.skipped_existing_chats,
                        report.skipped_credential_fields,
                    ));
                    if let Some(merged) = store.restored_settings.take() {
                        save_restored_settings(&merged);
                    }
                    report_doc(&report)
                }
                Err(e) => {
                    state::diag_log(&pa_backup::diag::refused_note(&e.0));
                    json!({"ok": false, "error": e.0})
                }
            }
        }
        None => json!({"ok": false, "error": "the app is still starting"}),
    };
    string_to_jstring(&mut env, &out.to_string())
}

/// Save a restored settings document into state and to
/// `files_dir/settings.json`, the save every other
/// settings write in this crate makes. A document that
/// does not read back through pa-config keeps the live
/// settings instead, and the refusal is logged in plain
/// words with no values.
fn save_restored_settings(merged: &Value) {
    let parsed: Result<Settings, _> = serde_json::from_value(merged.clone());
    match parsed {
        Ok(settings) => {
            state::with_state(|s| {
                let path = s.files_dir.join("settings.json");
                if settings.save(&path).is_ok() {
                    s.settings = settings.clone();
                    s.telemetry = pa_telemetry::Telemetry::new(s.files_dir.clone(), settings);
                } else {
                    state::diag_log("backup: restored settings could not be written");
                }
            });
        }
        Err(_) => {
            state::diag_log(
                "backup: restored settings could not be read, keeping the current settings",
            );
        }
    }
}

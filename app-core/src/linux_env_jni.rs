//! The Linux environment `Core` JNI exports
//! (0.36.140, environment series part A): the native
//! methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`
//! that drive core/38-linux-env, the Termux userspace
//! the app provisions for itself.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_provision_jni`: map the 01-config
//! settings into the crate's `LinuxEnvConfig`, call
//! the one shared manager, and hand the result back
//! as JSON. The manager is process-wide so its index
//! cache lives across calls, the original's shape.
//!
//! This file also owns the pending environment
//! request: the in-run door. When a package tool's
//! outcome is the environment-not-ready sentence
//! while the environment is enabled and not ready,
//! the shell registry's lookup raises the request
//! here, and the conversation screen polls for it and
//! shows its install card. The approval ask class
//! that will guard installs is part C of the series;
//! the execution road that runs commands inside the
//! environment is part B.
//!
//! Diagnostics carry event names, counts, and plain
//! sentences only: no repository URL, file name, or
//! package content ever rides one.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_config::Settings;
use pa_linux_env::{InstallStatus, LinuxEnvConfig, LinuxEnvManager};
use serde_json::json;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Map the current settings into the environment
/// crate's own config shape. The crate never reads
/// 01-config itself; this is the one place the two
/// meet.
pub(crate) fn linux_env_config(settings: &Settings) -> LinuxEnvConfig {
    let files_dir = state::with_state(|state| state.files_dir.clone())
        .unwrap_or_else(|| PathBuf::from("files"));
    let package_name = files_dir
        .parent()
        .and_then(|parent| parent.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "net.itak.phoneagent".to_owned());
    let defaults = LinuxEnvConfig::default();
    LinuxEnvConfig {
        enabled: settings.linux_env_enabled,
        files_root: files_dir.clone(),
        temp_root: files_dir.join("env-tmp"),
        package_name,
        abi: LinuxEnvConfig::current_abi(),
        official_hosts: pa_linux_env::config::split_list(&settings.linux_env_official_hosts),
        mirror_hosts: pa_linux_env::config::split_list(&settings.linux_env_mirror_hosts),
        core_packages: pa_linux_env::config::split_list(&settings.linux_env_core_packages),
        full_extra_packages: pa_linux_env::config::split_list(&settings.linux_env_full_packages),
        tmp_root: settings.linux_env_tmp_root.clone(),
        git_user_name: settings.github_provision_git_user_name.clone(),
        git_user_email: settings.github_provision_git_user_email.clone(),
        ..defaults
    }
}

/// The shared manager cell: the mapped config it was
/// built from, and the manager itself.
type ManagerCell = Mutex<Option<(LinuxEnvConfig, Arc<LinuxEnvManager>)>>;

/// The process-wide manager, rebuilt when the mapped
/// config changes (a settings edit, a fresh setup).
fn shared_manager(settings: &Settings) -> Arc<LinuxEnvManager> {
    static MANAGER: OnceLock<ManagerCell> = OnceLock::new();
    let config = linux_env_config(settings);
    let cell = MANAGER.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((held, manager)) = &*guard {
        if *held == config {
            return manager.clone();
        }
    }
    let fetcher = Arc::new(pa_linux_env::UreqFetcher::new(
        config.connect_timeout_ms,
        config.read_timeout_ms,
    ));
    let manager = Arc::new(LinuxEnvManager::new(config.clone(), fetcher));
    *guard = Some((config, manager.clone()));
    manager
}

/// The latest install progress snapshot, written by
/// the install export's progress callback and read
/// by the progress export the doors poll.
fn progress_cell() -> &'static Mutex<Option<InstallStatus>> {
    static PROGRESS: OnceLock<Mutex<Option<InstallStatus>>> = OnceLock::new();
    PROGRESS.get_or_init(|| Mutex::new(None))
}

/// The pending environment request flag: a run found
/// the environment missing and the conversation
/// screen owes the user an install card.
fn request_cell() -> &'static Mutex<bool> {
    static REQUEST: OnceLock<Mutex<bool>> = OnceLock::new();
    REQUEST.get_or_init(|| Mutex::new(false))
}

/// Raise the pending environment request when a
/// package tool answered not-ready. Called by the
/// shell registry's lookup; a no-op when the
/// environment is disabled or already ready, and
/// quiet when the request is already standing.
pub(crate) fn note_env_not_ready() {
    let settings = state::settings_or_default();
    if !settings.linux_env_enabled {
        return;
    }
    let manager = shared_manager(&settings);
    if manager.status().state == pa_linux_env::EnvState::Ready {
        return;
    }
    let cell = request_cell();
    let mut pending = cell.lock().unwrap_or_else(|e| e.into_inner());
    if !*pending {
        *pending = true;
        state::diag_log(&format!(
            "telemetry event: {}",
            pa_linux_env::diag::PULSE_REQUEST_RAISED
        ));
        state::diag_log("linux_env: environment request raised by a package tool");
    }
}

/// Whether an environment request is standing.
pub(crate) fn request_pending() -> bool {
    *request_cell().lock().unwrap_or_else(|e| e.into_inner())
}

/// Clear the standing environment request.
pub(crate) fn clear_request() {
    *request_cell().lock().unwrap_or_else(|e| e.into_inner()) = false;
}

/// The status JSON every door reads: the state word,
/// the installed and broken package names, the
/// prefix's true size on disk, and the set readiness
/// flags.
fn status_json(settings: &Settings) -> String {
    let manager = shared_manager(settings);
    let status = manager.status();
    if !status.broken.is_empty() {
        state::diag_log(&pa_linux_env::diag::broken_line(status.broken.len()));
    }
    json!({
        "enabled": settings.linux_env_enabled,
        "state": status.state.as_str(),
        "installed": status.installed,
        "broken": status.broken,
        "package_count": status.installed.len(),
        "prefix_bytes": status.prefix_bytes,
        "prefix_files": status.prefix_files,
        "missing_core": status.missing_core,
        "missing_full": status.missing_full,
        "core_ready": status.missing_core.is_empty(),
        "full_ready": status.missing_full.is_empty(),
    })
    .to_string()
}

/// `nativeLinuxEnvStatusJson()`: the environment's
/// live status, read from the marker, the file
/// records, and the tree.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvStatusJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    string_to_jstring(&mut env, &status_json(&settings))
}

/// `nativeLinuxEnvSearchJson(String query)`: search
/// the repository index, the original's ranking,
/// capped at 25, as a JSON array of package objects
/// with an installed flag from the marker.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvSearchJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    query: JString<'local>,
) -> JString<'local> {
    let query = jstring_to_string(&mut env, &query);
    let settings = state::settings_or_default();
    let manager = shared_manager(&settings);
    let installed = pa_linux_env::store::read_marker(&manager.prefix());
    let hits: Vec<serde_json::Value> = manager
        .search(&query)
        .into_iter()
        .take(25)
        .map(|meta| {
            json!({
                "name": meta.name,
                "version": meta.version,
                "description": meta.description,
                "size": meta.size,
                "installed": installed.contains(&meta.name),
            })
        })
        .collect();
    string_to_jstring(&mut env, &serde_json::Value::Array(hits).to_string())
}

/// `nativeLinuxEnvInstallJson(String set)`: install
/// one set through the one install routine. The set
/// word is "core", "full", or a comma separated list
/// of package names. Blocking: the doors call it off
/// the UI thread and poll the progress export while
/// it runs. Returns `{"ok":bool,"detail":..,"event":..}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvInstallJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    set: JString<'local>,
) -> JString<'local> {
    let set = jstring_to_string(&mut env, &set);
    let settings = state::settings_or_default();
    if !settings.linux_env_enabled {
        return string_to_jstring(
            &mut env,
            &json!({
                "ok": false,
                "detail": "The Linux environment is turned off in settings.",
                "event": pa_linux_env::diag::PULSE_INSTALL_FAILED,
            })
            .to_string(),
        );
    }
    let manager = shared_manager(&settings);
    let config = manager.config().clone();
    let wanted: Vec<String> = match set.trim() {
        "core" => config.core_packages.clone(),
        "full" => config.full_packages(),
        other => pa_linux_env::config::split_list(other),
    };
    if wanted.is_empty() {
        return string_to_jstring(
            &mut env,
            &json!({
                "ok": false,
                "detail": "No packages were named for the install.",
                "event": pa_linux_env::diag::PULSE_INSTALL_FAILED,
            })
            .to_string(),
        );
    }
    *progress_cell().lock().unwrap_or_else(|e| e.into_inner()) =
        Some(InstallStatus::new(wanted.clone()));
    let progress = |status: &InstallStatus| {
        *progress_cell().lock().unwrap_or_else(|e| e.into_inner()) = Some(status.clone());
    };
    let json = match manager.install(&wanted, &progress) {
        Ok(()) => {
            clear_request();
            let snapshot = progress_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let installed_now = snapshot.map(|s| s.completed.len()).unwrap_or(0);
            let total = manager.status().installed.len();
            state::diag_log(&pa_linux_env::diag::install_finished_line(
                installed_now,
                total.saturating_sub(installed_now),
            ));
            json!({
                "ok": true,
                "detail": "The Linux environment is installed.",
                "event": pa_linux_env::diag::PULSE_INSTALL_FINISHED,
            })
            .to_string()
        }
        Err(detail) => {
            state::diag_log(&pa_linux_env::diag::install_failed_line(&detail));
            json!({
                "ok": false,
                "detail": detail,
                "event": pa_linux_env::diag::PULSE_INSTALL_FAILED,
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeLinuxEnvUpdateJson()`: the update road:
/// un-mark the broken packages and install the full
/// set plus them, the original's updateEnvironment.
/// Blocking, with the same progress snapshot and the
/// same answer shape as the install export.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvUpdateJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.linux_env_enabled {
        return string_to_jstring(
            &mut env,
            &json!({
                "ok": false,
                "detail": "The Linux environment is turned off in settings.",
                "event": pa_linux_env::diag::PULSE_INSTALL_FAILED,
            })
            .to_string(),
        );
    }
    let manager = shared_manager(&settings);
    let wanted = manager.config().full_packages();
    *progress_cell().lock().unwrap_or_else(|e| e.into_inner()) = Some(InstallStatus::new(wanted));
    let progress = |status: &InstallStatus| {
        *progress_cell().lock().unwrap_or_else(|e| e.into_inner()) = Some(status.clone());
    };
    let json = match manager.update(&progress) {
        Ok(()) => {
            clear_request();
            state::diag_log("linux_env: update finished");
            json!({
                "ok": true,
                "detail": "The Linux environment is up to date.",
                "event": pa_linux_env::diag::PULSE_INSTALL_FINISHED,
            })
            .to_string()
        }
        Err(detail) => {
            state::diag_log(&pa_linux_env::diag::install_failed_line(&detail));
            json!({
                "ok": false,
                "detail": detail,
                "event": pa_linux_env::diag::PULSE_INSTALL_FAILED,
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeLinuxEnvProgressJson()`: the latest install
/// progress snapshot, or an idle answer when no
/// install has run in this process.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvProgressJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let snapshot = progress_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let json = match snapshot {
        Some(status) => json!({
            "phase": status.phase.as_str(),
            "requested": status.requested,
            "packages": status.packages,
            "completed": status.completed,
            "current_package": status.current_package,
            "downloaded_bytes": status.downloaded_bytes,
            "total_bytes": status.total_bytes,
        })
        .to_string(),
        None => json!({"phase": "IDLE"}).to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeLinuxEnvRepair()`: run the start-of-app
/// repair pass now (relinks, re-patches, reinstalls
/// the broken) and return its summary sentence, or
/// the empty string when nothing changed.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvRepair<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let summary = if settings.linux_env_enabled {
        shared_manager(&settings).repair()
    } else {
        None
    };
    let text = match &summary {
        Some(summary) => {
            state::diag_log(&pa_linux_env::diag::repair_line(summary));
            state::diag_log(&format!(
                "telemetry event: {}",
                pa_linux_env::diag::PULSE_REPAIR_FINISHED
            ));
            summary.clone()
        }
        None => String::new(),
    };
    string_to_jstring(&mut env, &text)
}

/// `nativeLinuxEnvUninstallJson()`: remove the whole
/// environment tree. Returns `{"ok":bool,"detail":..}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvUninstallJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let manager = shared_manager(&settings);
    let json = match manager.uninstall() {
        Ok(()) => json!({"ok": true, "detail": "The Linux environment was removed."}).to_string(),
        Err(detail) => json!({"ok": false, "detail": detail}).to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeLinuxEnvRequestJson()`: whether a run has
/// raised an environment request the conversation
/// screen has not answered yet.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvRequestJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    string_to_jstring(&mut env, &json!({"pending": request_pending()}).to_string())
}

/// `nativeLinuxEnvRequestDismiss()`: clear the
/// standing environment request (the user tapped
/// Not now on the card).
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeLinuxEnvRequestDismiss<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
) {
    clear_request();
}

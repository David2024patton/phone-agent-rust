//! Plain values the shell passes in for the shell tools.
//!
//! This crate is transport free and config free: it never
//! reads 01-config itself. The shell reads the named
//! settings there and hands this struct in, so the
//! defaults here mirror the 01-config defaults for the
//! same values.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::contract::{class_default_on, spec_for};

/// The settings the shell tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ShellToolsConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// Per tool toggles by tool name. A tool with no entry
    /// falls back to its class default.
    pub enabled: HashMap<String, bool>,
    /// The workspace folder. Commands run with this as
    /// their working directory and the background store
    /// lives under it.
    pub root: PathBuf,
    /// The shell the runner runs commands through, called
    /// with "-c" and the command. The same road the
    /// workspace family's Bash tool uses.
    pub shell_path: String,
    /// The state folder name inside the workspace root:
    /// the original's `.harness`. The background store
    /// lives at <root>/<state_dir>/bg.
    pub state_dir: String,
    /// Cap on the log tail one bg_list row shows, in
    /// characters: the original's 800.
    pub bg_log_tail_chars: usize,
    /// Cap on the command preview one bg_list row shows,
    /// in characters: the original's 100.
    pub bg_command_preview_chars: usize,
    /// Cap on the command preview shell_background echoes
    /// back, in characters: the original's 80.
    pub bg_start_preview_chars: usize,
    /// How long bg_kill waits for the job's exit record
    /// after sending the kill, in milliseconds.
    pub bg_kill_wait_ms: u64,
    /// The logcat program name or path.
    pub logcat_path: String,
    /// Default line count for read_logcat.
    pub logcat_default_lines: u32,
    /// Largest line count read_logcat accepts.
    pub logcat_max_lines: u32,
    /// How long one read_logcat run may take, in
    /// milliseconds.
    pub logcat_timeout_ms: u64,
    /// How long one environment probe may take, in
    /// milliseconds (env_status and doctor).
    pub probe_timeout_ms: u64,
    /// Cap on the characters one probe returns.
    pub probe_max_output_chars: usize,
    /// The package backend install command template, with
    /// {packages} where the quoted package names go. An
    /// empty template means no package backend is
    /// configured, and the package tools answer with the
    /// environment-not-ready sentence.
    pub pkg_install_command: String,
    /// The package backend search command template, with
    /// {query} where the quoted query goes.
    pub pkg_search_command: String,
    /// The package backend list command (no placeholder).
    pub pkg_list_command: String,
    /// How long one package backend run may take, in
    /// milliseconds: the original's ten minute install
    /// budget.
    pub pkg_timeout_ms: u64,
    /// Cap on the characters one package run returns.
    pub pkg_max_output_chars: usize,
    /// The Android SDK base packages, the original's
    /// AndroidBuildToolsSetup.BASE_PACKAGES.
    pub sdk_base_packages: Vec<String>,
    /// The extra package android_sdk_install adds when
    /// gradle is asked for.
    pub sdk_gradle_package: String,
    /// The lowest supported Android platform for
    /// android_sdk_install.
    pub sdk_api_min: u32,
    /// The highest supported Android platform.
    pub sdk_api_max: u32,
    /// The platform android_sdk_install uses when none is
    /// named.
    pub sdk_api_default: u32,
    /// The device owner route word: "none" (this build
    /// has no device owner enrollment) or "shell" (the
    /// named test route that runs through the runner).
    pub device_owner_route: String,
    /// The current run's session id, stamped as the owner
    /// of background jobs it starts. None means jobs are
    /// owned by no chat (the original's legacy jobs).
    pub current_session: Option<String>,
    /// The Linux environment's config, handed in by the
    /// shell from the linux_env_* settings. When present
    /// and enabled, the package tools answer from the
    /// real environment backend (core/38-linux-env):
    /// search and list since part A, the install
    /// routine itself since part B (0.36.142), and
    /// env_status reports the real prefix state. The
    /// runners also run commands inside this
    /// environment through its linker-shim road. None
    /// keeps the template road alone.
    pub linux_env: Option<pa_linux_env::LinuxEnvConfig>,
    /// The package install progress sink, when the
    /// shell wires one in (part B): the install
    /// routine's status values (phase, current
    /// package, completed list, byte counts) flow to
    /// it as they change, and the shell's run surface
    /// shows them. A behavior, never serialized.
    #[serde(skip)]
    pub pkg_progress: Option<crate::progress::PkgProgressSink>,
}

impl ShellToolsConfig {
    /// Whether one tool may run: its own toggle when it
    /// has one, otherwise its class default.
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(value) = self.enabled.get(name) {
            return *value;
        }
        match spec_for(name) {
            Some(spec) => class_default_on(spec.class),
            None => false,
        }
    }

    /// The background store folder: <root>/<state_dir>/bg.
    pub fn bg_dir(&self) -> PathBuf {
        self.root.join(&self.state_dir).join("bg")
    }
}

impl Default for ShellToolsConfig {
    fn default() -> Self {
        Self {
            master_enabled: true,
            enabled: HashMap::new(),
            root: PathBuf::from("workspace"),
            shell_path: "/bin/sh".to_owned(),
            state_dir: ".harness".to_owned(),
            bg_log_tail_chars: 800,
            bg_command_preview_chars: 100,
            bg_start_preview_chars: 80,
            bg_kill_wait_ms: 500,
            logcat_path: "logcat".to_owned(),
            logcat_default_lines: 200,
            logcat_max_lines: 5_000,
            logcat_timeout_ms: 30_000,
            probe_timeout_ms: 10_000,
            probe_max_output_chars: 2_000,
            pkg_install_command: String::new(),
            pkg_search_command: String::new(),
            pkg_list_command: String::new(),
            pkg_timeout_ms: 600_000,
            pkg_max_output_chars: 24_000,
            sdk_base_packages: ["openjdk-21", "d8", "apksigner", "aapt2"]
                .iter()
                .map(|name| name.to_string())
                .collect(),
            sdk_gradle_package: "gradle".to_owned(),
            sdk_api_min: 26,
            sdk_api_max: 35,
            sdk_api_default: 34,
            device_owner_route: "none".to_owned(),
            current_session: None,
            linux_env: None,
            pkg_progress: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_original() {
        let config = ShellToolsConfig::default();
        assert_eq!(config.bg_log_tail_chars, 800);
        assert_eq!(config.pkg_timeout_ms, 600_000);
        assert_eq!(
            config.sdk_base_packages,
            ["openjdk-21", "d8", "apksigner", "aapt2"]
        );
        assert_eq!(config.sdk_gradle_package, "gradle");
        assert_eq!(config.device_owner_route, "none");
        assert!(config.pkg_install_command.is_empty());
    }

    #[test]
    fn toggles_fall_back_to_class_defaults() {
        let mut config = ShellToolsConfig::default();
        assert!(config.enabled("bg_list"));
        assert!(config.enabled("doctor"));
        assert!(!config.enabled("bg_kill"));
        assert!(!config.enabled("device_owner_shell"));
        assert!(!config.enabled("nope"));
        config.enabled.insert("bg_kill".to_owned(), true);
        assert!(config.enabled("bg_kill"));
    }

    #[test]
    fn bg_dir_rides_the_state_folder() {
        let config = ShellToolsConfig {
            root: PathBuf::from("/w"),
            ..ShellToolsConfig::default()
        };
        assert_eq!(config.bg_dir(), PathBuf::from("/w/.harness/bg"));
    }
}

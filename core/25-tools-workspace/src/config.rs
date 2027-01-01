//! Plain values the shell passes in for the workspace
//! tools.
//!
//! This crate is transport free and config free: it never
//! reads 01-config itself. The shell reads the named
//! settings there and hands this struct in, so the defaults
//! here mirror the 01-config defaults for the same values.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::contract::{class_default_on, TOOL_SPECS};

/// The settings the workspace tools run under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct WorkspaceConfig {
    /// Master switch for the whole family.
    pub master_enabled: bool,
    /// Per tool toggles by tool name. A tool with no entry
    /// falls back to its class default.
    pub enabled: HashMap<String, bool>,
    /// The workspace folder. Every tool path must resolve
    /// inside this folder.
    pub root: PathBuf,
    /// Cap on bytes Read returns from one file.
    pub read_max_bytes: u32,
    /// Cap on bytes Write accepts for one file.
    pub write_max_bytes: u32,
    /// Cap on file paths one Glob call returns.
    pub glob_max_results: u32,
    /// How long one Bash command may run before a
    /// plain notice line says it is still running, in
    /// milliseconds. Notice only: the command runs
    /// until it exits or the run is stopped, never
    /// until a clock kills it.
    pub bash_notice_ms: u64,
    /// How often the Bash poll loop wakes, in
    /// milliseconds: it checks for the command's exit
    /// and for a run stop (KG17) on every wake, so this
    /// is the granularity of a mid command stop. The
    /// shell passes the named 01-config setting
    /// `workspace_bash_poll_ms` in.
    pub bash_poll_ms: u64,
    /// Cap on combined Bash output, in bytes.
    pub bash_max_output_bytes: u32,
    /// The shell Bash runs commands through, called with
    /// "-c" and the command.
    pub shell_path: String,
    /// Entry budget for one snapshot walk: the most
    /// entries, files and folders together, the walk
    /// visits before it stops and marks the snapshot
    /// truncated.
    pub snapshot_max_entries: u32,
    /// Cap on the top-level names one snapshot lists.
    pub snapshot_names_cap: u32,
    /// Page size word the MakePdf tool hands the
    /// documents module (for example "A4"). Mirrors
    /// the 01-config `documents_write_page_size`
    /// default; the shell passes the live value in.
    pub pdf_page_size: String,
    /// Margin, in points, the MakePdf tool hands the
    /// documents module. Mirrors the 01-config
    /// `documents_write_margin_points` default.
    pub pdf_margin_points: f64,
    /// Base font size, in points, the MakePdf tool
    /// hands the documents module. Mirrors the
    /// 01-config `documents_write_base_font_points`
    /// default.
    pub pdf_base_font_points: f64,
    /// The real folders of the winning, enabled, approved
    /// skills (module 13-skills' folders() equivalent),
    /// computed by the shell from the live catalog. Bash
    /// commands may read and run what is inside them
    /// through the reader command set, but never change
    /// them: the scan in bash.rs enforces it. Empty when
    /// no skill qualifies, which is the common case.
    pub skill_folders: Vec<PathBuf>,
    /// The provisioned global gitconfig (NG29): when set,
    /// Bash exports it as GIT_CONFIG_GLOBAL, so git flows
    /// in the workspace pick up the provisioned identity
    /// and the GitHub credential rewrite. Mirrors the
    /// 01-config `github_provision_*` settings; the shell
    /// passes the live path in. None leaves the shell's
    /// own git config resolution untouched.
    pub git_config_global: Option<PathBuf>,
    /// The folder holding the provisioned gh hosts file
    /// (NG29): when set, Bash exports it as GH_CONFIG_DIR,
    /// so the gh CLI in the workspace authenticates with
    /// the signed-in account.
    pub gh_config_dir: Option<PathBuf>,
    /// The Linux environment config, when the shell
    /// wires one in (part B, 0.36.142): when the
    /// environment is provisioned, Bash runs inside it
    /// through the environment core's invocation (the
    /// prefix bash launched through the dynamic linker,
    /// the shim prelude, the fully built environment
    /// map), with the NG29 exports above still applied
    /// on top. The escape scan above still reads the
    /// model's own command text; the prelude is added
    /// below it by the core and never widens what the
    /// scan approved. None, or an unprovisioned
    /// environment, keeps the configured shell road.
    pub linux_env: Option<pa_linux_env::LinuxEnvConfig>,
    /// Workspace notes master switch: when false, the
    /// four note tools refuse and no notes are recalled.
    /// Mirrors the 01-config `workspace_notes_enabled`
    /// default; the shell passes the live value in.
    pub notes_enabled: bool,
    /// The notes folder inside the workspace, relative to
    /// the root. The original's `.harness`.
    pub notes_dir: String,
    /// The core note file name inside the notes folder.
    pub notes_core_file: String,
    /// The topic folder name inside the notes folder.
    pub notes_topics_dir: String,
    /// Cap on the core note file, in chars: the original's
    /// MemoryNotes MAX_CHARS.
    pub notes_core_max_chars: u32,
    /// Cap on one topic file, in chars: the original's
    /// MemoryTopics MAX_TOPIC_CHARS.
    pub notes_topic_max_chars: u32,
    /// Cap on the core note lines kept on write and on
    /// the prompt load: the original's config maxLines.
    pub notes_core_max_lines: u32,
    /// Cap on matches one NoteSearch call returns.
    pub notes_search_max_results: u32,
    /// File history master switch (KG24): when false, no
    /// checkpoint is recorded and the history tools hold
    /// no versions. Mirrors the 01-config
    /// `workspace_history_enabled` default.
    pub history_enabled: bool,
    /// The folder inside the workspace that holds the
    /// history store. Mirrors the notes folder shape.
    pub history_dir: String,
    /// The subfolder inside `history_dir` for versions.
    pub history_subdir: String,
    /// Cap on one checkpointed file, in bytes: the
    /// original's WorkspaceFileHistory MAX_BYTES.
    pub history_max_bytes: u32,
    /// Cap on versions one FileHistory call lists: the
    /// original's list cap.
    pub history_list_max: u32,
    /// Hunk search window for ApplyPatch, in lines: the
    /// original's sliding window around the stated line.
    pub patch_search_window: u32,
}

impl WorkspaceConfig {
    /// Whether one tool may run: its own toggle when it has
    /// one, otherwise its class default.
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(value) = self.enabled.get(name) {
            return *value;
        }
        match crate::contract::spec_for(name) {
            Some(spec) => class_default_on(spec.class),
            None => false,
        }
    }
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        let mut enabled = HashMap::new();
        for spec in TOOL_SPECS {
            enabled.insert(spec.name.to_string(), class_default_on(spec.class));
        }
        Self {
            master_enabled: true,
            enabled,
            root: PathBuf::from("workspace"),
            read_max_bytes: 524_288,
            write_max_bytes: 524_288,
            glob_max_results: 200,
            bash_notice_ms: 30_000,
            bash_poll_ms: 10,
            bash_max_output_bytes: 65_536,
            shell_path: "/bin/sh".to_string(),
            snapshot_max_entries: 5000,
            snapshot_names_cap: 8,
            pdf_page_size: "A4".to_string(),
            pdf_margin_points: 50.0,
            pdf_base_font_points: 11.0,
            skill_folders: Vec::new(),
            git_config_global: None,
            gh_config_dir: None,
            linux_env: None,
            notes_enabled: true,
            notes_dir: ".harness".to_string(),
            notes_core_file: "memory.md".to_string(),
            notes_topics_dir: "memory".to_string(),
            notes_core_max_chars: 8_000,
            notes_topic_max_chars: 40_000,
            notes_core_max_lines: 120,
            notes_search_max_results: 15,
            history_enabled: true,
            history_dir: ".harness".to_string(),
            history_subdir: "file-history".to_string(),
            history_max_bytes: 32 * 1024 * 1024,
            history_list_max: 50,
            patch_search_window: 40,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_class_toggles() {
        let config = WorkspaceConfig::default();
        assert!(config.master_enabled);
        assert!(config.enabled("Glob"));
        assert!(config.enabled("Read"));
        assert_eq!(config.snapshot_max_entries, 5000);
        assert_eq!(config.snapshot_names_cap, 8);
        assert!(!config.enabled("Write"));
        assert!(!config.enabled("Edit"));
        assert!(!config.enabled("Bash"));
        assert!(!config.enabled("MakePdf"));
        assert!(!config.enabled("unknown_tool"));
    }

    #[test]
    fn explicit_toggle_beats_class_default() {
        let mut config = WorkspaceConfig::default();
        config.enabled.insert("Bash".to_string(), true);
        config.enabled.insert("Read".to_string(), false);
        assert!(config.enabled("Bash"));
        assert!(!config.enabled("Read"));
    }

    #[test]
    fn missing_toggle_falls_back_to_class_default() {
        let mut config = WorkspaceConfig::default();
        config.enabled.clear();
        assert!(config.enabled("Glob"));
        assert!(!config.enabled("Write"));
    }
}

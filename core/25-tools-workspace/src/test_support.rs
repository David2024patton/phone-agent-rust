//! Test helpers shared by the in-crate tests: a unique
//! temporary workspace folder per test and a config that
//! points the family at it. Only compiled under cfg(test).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::WorkspaceConfig;
use crate::contract::TOOL_SPECS;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A unique temporary folder that is removed on drop.
pub struct TempWorkspace {
    /// The workspace root for the test.
    pub root: PathBuf,
}

impl TempWorkspace {
    pub fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "pa-tools-workspace-test-{}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create temp workspace");
        // Canonicalize so tests compare on one spelling of
        // the folder: on Android /data/user/0/<pkg>/... and
        // /data/data/<pkg>/... are the same place through a
        // symlink, and resolved paths come back canonical.
        let root = root.canonicalize().expect("canonicalize temp workspace");
        Self { root }
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A config for tests: master on, every tool on, small
/// caps, and the host shell for Bash.
pub fn test_config(root: &std::path::Path) -> WorkspaceConfig {
    let mut enabled = HashMap::new();
    for spec in TOOL_SPECS {
        enabled.insert(spec.name.to_string(), true);
    }
    WorkspaceConfig {
        master_enabled: true,
        enabled,
        root: root.to_path_buf(),
        read_max_bytes: 4_096,
        write_max_bytes: 4_096,
        glob_max_results: 100,
        bash_notice_ms: 200,
        bash_poll_ms: 5,
        bash_max_output_bytes: 8_192,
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
        history_max_bytes: 4_096,
        history_list_max: 50,
        patch_search_window: 40,
    }
}

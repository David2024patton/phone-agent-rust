//! Test support: a scripted fake runner and a temp
//! folder standing in for the workspace. Host tests only.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::config::GitConfig;
use crate::runner::{CommandRunner, RunResult};

/// A runner that answers from a script and records the
/// commands it was asked to run.
pub struct FakeRunner {
    script: Mutex<Vec<RunResult>>,
    calls: Mutex<Vec<String>>,
}

impl FakeRunner {
    /// A fake answering with the scripted results in order;
    /// once the script runs out it answers a plain success
    /// with no output.
    pub fn new(script: Vec<RunResult>) -> Self {
        Self {
            script: Mutex::new(script),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// The commands this fake was asked to run, in order.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl CommandRunner for FakeRunner {
    fn run(&self, command: &str, _cwd: &Path, _timeout_ms: u64, _max_output: usize) -> RunResult {
        self.calls.lock().unwrap().push(command.to_owned());
        let mut script = self.script.lock().unwrap();
        if script.is_empty() {
            RunResult {
                exit_code: 0,
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
            }
        } else {
            script.remove(0)
        }
    }
}

/// A temp folder that deletes itself on drop.
pub struct TempRepo {
    /// The folder path.
    pub root: PathBuf,
}

impl TempRepo {
    /// Create a fresh temp folder.
    pub fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "pa-tools-git-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A config rooted at the given folder, with the lock
/// retry delay at zero so tests stay fast.
pub fn test_config(root: &Path) -> GitConfig {
    GitConfig {
        root: root.to_path_buf(),
        shell_path: "/bin/sh".to_owned(),
        lock_retry_base_ms: 0,
        ..GitConfig::default()
    }
}

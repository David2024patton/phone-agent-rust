//! The background process store: the original's
//! BgProcessStore shape as files. Entries live in
//! <root>/<state_dir>/bg/jobs.json; each job's output
//! goes to its own log file and its exit code to its own
//! exit file, both beside the index. A job is alive when
//! its exit file has not appeared and its process still
//! answers; the exit file is the source of truth for how
//! it ended, so a job's state survives the app process
//! that started it being replaced.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::ShellToolsConfig;

/// One tracked background job.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BgEntry {
    /// The job id shell_background returned.
    pub id: u64,
    /// The command the job runs (shown capped in lists).
    pub command: String,
    /// The working directory the job started in.
    pub cwd: String,
    /// The wrapper process id.
    pub pid: u32,
    /// The job's log file path.
    pub log_path: String,
    /// When the job started, unix milliseconds.
    pub started_at_ms: u64,
    /// When the job finished, unix milliseconds, once known.
    pub finished_at_ms: Option<u64>,
    /// The job's exit code, once known.
    pub exit_code: Option<i32>,
    /// How the job ended: exited, killed, or unknown.
    pub termination: Option<String>,
    /// The session (chat) that started the job, when known.
    pub owner_session: Option<String>,
    /// The road the job runs on: "app" in this build.
    pub source: String,
}

/// Now, in unix milliseconds.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn index_path(config: &ShellToolsConfig) -> PathBuf {
    config.bg_dir().join("jobs.json")
}

fn exit_path(config: &ShellToolsConfig, id: u64) -> PathBuf {
    config.bg_dir().join(format!("{id}.exit"))
}

fn log_path(config: &ShellToolsConfig, id: u64) -> PathBuf {
    config.bg_dir().join(format!("{id}.log"))
}

/// Load every entry, refreshing each one's finish state
/// from its exit file first. A missing or unreadable
/// index reads as no jobs.
pub fn list(config: &ShellToolsConfig) -> Vec<BgEntry> {
    let Ok(text) = std::fs::read_to_string(index_path(config)) else {
        return Vec::new();
    };
    let Ok(mut entries) = serde_json::from_str::<Vec<BgEntry>>(&text) else {
        return Vec::new();
    };
    let mut changed = false;
    for entry in &mut entries {
        if entry.finished_at_ms.is_none() {
            if let Some(code) = read_exit_file(config, entry.id) {
                entry.exit_code = Some(code);
                entry.finished_at_ms = Some(now_ms());
                if entry.termination.is_none() {
                    entry.termination = Some("exited".to_owned());
                }
                changed = true;
            } else if !pid_alive(entry.pid) && !exit_path(config, entry.id).exists() {
                // No exit record and no live process: the
                // job ended with the app session that
                // started it, its ending unrecorded. An
                // exit file that exists but does not parse
                // yet is a write still landing; it is not
                // this case, and the next read settles it.
                entry.finished_at_ms = Some(now_ms());
                entry.termination = Some("unknown".to_owned());
                changed = true;
            }
        }
    }
    if changed {
        save(config, &entries);
    }
    entries
}

/// Persist the whole index.
pub fn save(config: &ShellToolsConfig, entries: &[BgEntry]) {
    let dir = config.bg_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(index_path(config), text);
    }
}

fn read_exit_file(config: &ShellToolsConfig, id: u64) -> Option<i32> {
    let text = std::fs::read_to_string(exit_path(config, id)).ok()?;
    text.trim().parse::<i32>().ok()
}

/// True when the process is alive: /proc state when it
/// can be read (a zombie counts as dead), else a kill -0
/// probe through the system kill program.
pub fn pid_alive(pid: u32) -> bool {
    if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        // The state letter follows the parenthesised
        // command name, which may itself hold spaces.
        if let Some(close) = stat.rfind(')') {
            let state = stat[close + 1..].trim_start().chars().next();
            return !matches!(state, Some('Z') | Some('X') | None);
        }
    }
    Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// True when the entry is still running.
pub fn is_alive(config: &ShellToolsConfig, entry: &BgEntry) -> bool {
    entry.finished_at_ms.is_none()
        && read_exit_file(config, entry.id).is_none()
        && pid_alive(entry.pid)
}

/// Start one background job: spawn the configured shell
/// on a wrapper that runs the command with its output
/// in the job's log file and records the exit code in
/// the job's exit file when it ends. Returns the stored
/// entry, or the spawn failure text.
pub fn start(config: &ShellToolsConfig, command: &str) -> Result<BgEntry, String> {
    if !config.root.is_dir() {
        return Err(
            "This workspace has no real filesystem path, so background processes cannot \
             start here. Switch to a device folder or the app workspace."
                .to_owned(),
        );
    }
    std::fs::create_dir_all(config.bg_dir())
        .map_err(|error| format!("Failed to start background process: {error}"))?;
    let mut entries = list(config);
    let id = entries.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
    let log = log_path(config, id);
    let exit = exit_path(config, id);
    let wrapper = format!(
        "{{ {command} ; }} > {} 2>&1; echo $? > {}",
        shell_path_quote(&log),
        shell_path_quote(&exit)
    );
    // The same road as the foreground runner (part
    // B): inside the provisioned environment when it
    // can execute, else the configured shell.
    let mut spawned = match config
        .linux_env
        .as_ref()
        .filter(|env| env.enabled)
        .and_then(|env| pa_linux_env::exec::invocation_for(env, &wrapper))
    {
        Some(invocation) => {
            let mut cmd = Command::new(&invocation.program);
            cmd.args(&invocation.args);
            cmd.envs(invocation.env.iter().cloned());
            cmd
        }
        None => {
            let mut cmd = Command::new(&config.shell_path);
            cmd.arg("-c").arg(&wrapper);
            cmd
        }
    };
    let child = spawned
        .current_dir(&config.root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Failed to start background process: {error}"))?;
    let entry = BgEntry {
        id,
        command: command.to_owned(),
        cwd: config.root.to_string_lossy().into_owned(),
        pid: child.id(),
        log_path: log.to_string_lossy().into_owned(),
        started_at_ms: now_ms(),
        finished_at_ms: None,
        exit_code: None,
        termination: None,
        owner_session: config.current_session.clone(),
        source: "app".to_owned(),
    };
    // The child handle is dropped on purpose: the exit
    // file, not the handle, is how the job's end is read,
    // so the job outlives this call and this run.
    drop(child);
    entries.push(entry.clone());
    save(config, &entries);
    Ok(entry)
}

/// Kill one job by id: send the kill to its process,
/// then wait briefly for the exit record. Returns false
/// when no such job exists.
pub fn kill(config: &ShellToolsConfig, id: u64) -> bool {
    let mut entries = list(config);
    let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) else {
        return false;
    };
    if entry.finished_at_ms.is_some() {
        return true;
    }
    let sent = Command::new("kill")
        .arg(entry.pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !sent {
        return false;
    }
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_millis(config.bg_kill_wait_ms);
    loop {
        if let Some(code) = read_exit_file(config, id) {
            entry.exit_code = Some(code);
            entry.finished_at_ms = Some(now_ms());
            entry.termination = Some("killed".to_owned());
            break;
        }
        if std::time::Instant::now() >= deadline {
            if !pid_alive(entry.pid) {
                entry.finished_at_ms = Some(now_ms());
                entry.termination = Some("killed".to_owned());
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let done = entries.clone();
    save(config, &done);
    true
}

/// The tail of one job's log, capped at the given
/// character count from the end (the original's shape).
pub fn tail(config: &ShellToolsConfig, entry: &BgEntry) -> String {
    let Ok(text) = std::fs::read_to_string(&entry.log_path) else {
        return String::new();
    };
    let cap = config.bg_log_tail_chars;
    let count = text.chars().count();
    if count <= cap {
        return text;
    }
    text.chars().skip(count - cap).collect()
}

fn shell_path_quote(path: &std::path::Path) -> String {
    crate::runner::shell_quote(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempRoot};

    #[test]
    fn start_list_and_kill_round_trip() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let entry = start(&config, "sleep 30").unwrap();
        assert_eq!(entry.id, 1);
        let entries = list(&config);
        assert_eq!(entries.len(), 1);
        assert!(is_alive(&config, &entries[0]));
        assert!(kill(&config, 1));
        let entries = list(&config);
        assert_eq!(entries[0].termination.as_deref(), Some("killed"));
        assert!(!is_alive(&config, &entries[0]));
    }

    #[test]
    fn finished_job_records_its_exit_code() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        // The inner command runs in a subshell: a bare
        // exit would end the wrapper shell itself before
        // it could record the code, which is the honest
        // unknown ending, not this case.
        let entry = start(&config, "echo bg-hello; (exit 7)").unwrap();
        // Wait for the exit record to land.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut entries = list(&config);
        while entries[0].finished_at_ms.is_none() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
            entries = list(&config);
        }
        assert_eq!(entries[0].exit_code, Some(7));
        assert_eq!(entries[0].termination.as_deref(), Some("exited"));
        assert!(tail(&config, &entry).contains("bg-hello"));
    }

    #[test]
    fn kill_unknown_id_is_false() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        assert!(!kill(&config, 99));
        assert!(list(&config).is_empty());
    }
}

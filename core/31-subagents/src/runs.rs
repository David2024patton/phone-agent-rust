//! Child run records: the subagent side of this tree's
//! run record law. A run is its record, and a child run
//! carries its parent link: every record names the
//! parent run that spawned it (`parent_run_id`, the
//! parent run's thread id) and the record's own id is the
//! task_id the control tools speak. A child ends
//! finished (completed), failed, stopped, or detected
//! interrupted, never killed by a clock: this module has
//! no timers at all.
//!
//! Ported from the original's SubagentRuns store: records
//! persist as one JSON document written atomically (temp
//! file, fsync, rename); on load, a record still marked
//! active becomes interrupted with the original's plain
//! note. Retention keeps every live record plus the last
//! `finished_kept` finished records per parent. Step
//! lines and outputs are redacted and capped before they
//! are stored, at the caps in the config.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::config::SubagentsConfig;
use crate::redact::redact;

/// One child's lifecycle word, the original's six states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChildStatus {
    /// Waiting for a background slot.
    Queued,
    /// Running now.
    Running,
    /// Finished with an answer.
    Completed,
    /// Finished without an answer.
    Failed,
    /// Stopped by a stop call.
    Stopped,
    /// Was active when the process went away.
    Interrupted,
}

impl ChildStatus {
    /// The lowercase word the reports print.
    pub fn word(&self) -> &'static str {
        match self {
            ChildStatus::Queued => "queued",
            ChildStatus::Running => "running",
            ChildStatus::Completed => "completed",
            ChildStatus::Failed => "failed",
            ChildStatus::Stopped => "stopped",
            ChildStatus::Interrupted => "interrupted",
        }
    }

    /// True while the child may still produce a result.
    pub fn active(&self) -> bool {
        matches!(self, ChildStatus::Queued | ChildStatus::Running)
    }
}

/// One child run record, the persisted shape.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChildRun {
    /// The task_id the parent and the control tools use.
    pub id: String,
    /// The parent link: the parent run's thread id.
    pub parent_run_id: String,
    /// The delegate's short name.
    pub name: String,
    /// The delegated task text (the child's own record
    /// keeps it, like the original; it never rides a diag
    /// line or a pulse).
    pub prompt: String,
    /// The model the child runs on.
    pub model: String,
    /// The provider serving the child.
    pub provider_id: String,
    /// True when the child runs in the background.
    pub background: bool,
    /// The lifecycle state.
    pub status: ChildStatus,
    /// Creation time, unix millis.
    pub created_at_ms: i64,
    /// Start time, unix millis, when it started.
    pub started_at_ms: Option<i64>,
    /// Finish time, unix millis, when it ended.
    pub finished_at_ms: Option<i64>,
    /// The last step lines, capped and redacted.
    pub steps: Vec<String>,
    /// The latest visible text, capped and redacted.
    pub preview: String,
    /// The final answer or failure text, capped and
    /// redacted.
    pub output: String,
    /// True once a finished background result has been
    /// delivered to the parent.
    pub delivered: bool,
}

impl ChildRun {
    /// The status report for this child, in the original's
    /// shape: name and id and state, the task, the latest
    /// activity, then the result or the visible update.
    pub fn report(&self, config: &SubagentsConfig) -> String {
        let mut text = format!("{} [{}]: {}", self.name, self.id, self.status.word());
        text.push_str(&format!(
            "\nTask: {}",
            take_chars(&self.prompt, config.report_prompt_chars as usize)
        ));
        if let Some(step) = self.steps.last() {
            text.push_str(&format!("\nLatest activity: {step}"));
        }
        if !self.output.is_empty() {
            text.push_str(&format!(
                "\nResult:\n{}",
                take_chars(&self.output, config.report_output_chars as usize)
            ));
        } else if !self.preview.is_empty() {
            text.push_str(&format!("\nVisible update: {}", self.preview));
        }
        text
    }
}

/// Cut `text` to at most `max` characters, on a char
/// boundary.
pub fn take_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The record store seam: the production store is a JSON
/// file; tests use memory.
pub trait RunStore: Send + Sync {
    /// Load every record, oldest first.
    fn load(&self) -> Vec<ChildRun>;
    /// Persist the whole record set.
    fn save(&self, records: &[ChildRun]) -> Result<(), String>;
}

/// A store over one JSON file, written atomically like
/// the original: temp file, fsync, rename. One process
/// wide lock per path serializes the read-modify-write
/// cycles of every handle over the same file.
pub struct FileStore {
    path: std::path::PathBuf,
}

static FILE_LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();

fn file_lock(path: &std::path::Path) -> Arc<Mutex<()>> {
    let key = path.to_string_lossy().to_string();
    let map = FILE_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

impl FileStore {
    /// A store over `path`.
    pub fn new(path: std::path::PathBuf) -> Self {
        Self { path }
    }

    /// The lock serializing this file's cycles.
    pub fn lock(&self) -> Arc<Mutex<()>> {
        file_lock(&self.path)
    }
}

impl RunStore for FileStore {
    fn load(&self) -> Vec<ChildRun> {
        let lock = file_lock(&self.path);
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        load_unlocked(&self.path)
    }

    fn save(&self, records: &[ChildRun]) -> Result<(), String> {
        let lock = file_lock(&self.path);
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        save_unlocked(&self.path, records)
    }
}

fn load_unlocked(path: &std::path::Path) -> Vec<ChildRun> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn save_unlocked(path: &std::path::Path, records: &[ChildRun]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string(records).map_err(|e| e.to_string())?;
    let temp = path.with_extension("json.next");
    {
        let mut file = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
        use std::io::Write;
        file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&temp, path).map_err(|e| e.to_string())
}

/// An in-memory store for tests.
#[derive(Default)]
pub struct MemoryStore {
    records: Mutex<Vec<ChildRun>>,
}

impl RunStore for MemoryStore {
    fn load(&self) -> Vec<ChildRun> {
        self.records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn save(&self, records: &[ChildRun]) -> Result<(), String> {
        *self.records.lock().unwrap_or_else(|e| e.into_inner()) = records.to_vec();
        Ok(())
    }
}

/// The runs manager: every record change goes through
/// here, so the retention rule, the caps, the redaction,
/// and the interrupted sweep live in exactly one place.
pub struct Runs {
    store: Box<dyn RunStore>,
    config: SubagentsConfig,
    counter: Mutex<u64>,
    stops: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Runs {
    /// Build the manager over a store. Loading sweeps any
    /// record left active by a dead process to
    /// interrupted, the original's load rule.
    pub fn new(store: Box<dyn RunStore>, config: SubagentsConfig, now_ms: i64) -> Self {
        let runs = Self {
            store,
            config,
            counter: Mutex::new(0),
            stops: Mutex::new(HashMap::new()),
        };
        let mut records = runs.store.load();
        let mut swept = false;
        for record in records.iter_mut() {
            if record.status.active() {
                record.status = ChildStatus::Interrupted;
                record.finished_at_ms = Some(now_ms);
                record.output =
                    "Interrupted when the app process stopped. Start a new task to retry."
                        .to_string();
                swept = true;
            }
        }
        if swept {
            let _ = runs.store.save(&records);
        }
        runs
    }

    /// The next child run id. Ids are unique per process
    /// and sortably plain: `sub-<millis>-<count>`.
    pub fn next_id(&self, now_ms: i64) -> String {
        let mut counter = self.counter.lock().unwrap_or_else(|e| e.into_inner());
        *counter += 1;
        format!("sub-{now_ms}-{}", *counter)
    }

    /// Register a new record, applying the retention rule:
    /// every live record stays, plus the last
    /// `finished_kept` finished records of the same
    /// parent.
    pub fn register(&self, run: ChildRun) -> Result<(), String> {
        let records = self.store.load();
        if records
            .iter()
            .any(|r| r.parent_run_id == run.parent_run_id && r.id == run.id)
        {
            return Err("This subagent already exists.".to_string());
        }
        let keep_finished = self.config.finished_kept as usize;
        let mut finished: Vec<ChildRun> = records
            .iter()
            .filter(|r| r.parent_run_id == run.parent_run_id && !r.status.active())
            .cloned()
            .collect();
        let mut next: Vec<ChildRun> = records
            .into_iter()
            .filter(|r| r.parent_run_id != run.parent_run_id || r.status.active())
            .collect();
        if finished.len() > keep_finished {
            finished = finished.split_off(finished.len() - keep_finished);
        }
        next.append(&mut finished);
        next.push(run);
        self.store.save(&next)
    }

    /// Change one record of one parent, in place.
    pub fn change<F: FnOnce(&mut ChildRun)>(&self, parent_run_id: &str, id: &str, f: F) {
        let mut records = self.store.load();
        if let Some(record) = records
            .iter_mut()
            .find(|r| r.parent_run_id == parent_run_id && r.id == id)
        {
            f(record);
            let _ = self.store.save(&records);
        }
    }

    /// Mark a record running, stamping its start time.
    pub fn mark_running(&self, parent_run_id: &str, id: &str, now_ms: i64) {
        self.change(parent_run_id, id, |r| {
            r.status = ChildStatus::Running;
            r.started_at_ms = Some(now_ms);
        });
    }

    /// Append one step line, capped and redacted, keeping
    /// only the configured tail.
    pub fn record_step(&self, parent_run_id: &str, id: &str, line: &str) {
        let capped = take_chars(&redact(line), self.config.step_max_chars as usize);
        let keep = self.config.steps_kept as usize;
        self.change(parent_run_id, id, |r| {
            r.steps.push(capped.clone());
            if r.steps.len() > keep {
                r.steps = r.steps.split_off(r.steps.len() - keep);
            }
        });
    }

    /// Note the latest visible text of a running child.
    pub fn record_preview(&self, parent_run_id: &str, id: &str, text: &str) {
        let capped = take_chars(&redact(text), self.config.preview_max_chars as usize);
        self.change(parent_run_id, id, |r| {
            r.preview = capped.clone();
        });
    }

    /// Finish a record with an outcome: completed when the
    /// outcome is not an error, failed when it is, or the
    /// given forced status (stopped).
    pub fn finish(
        &self,
        parent_run_id: &str,
        id: &str,
        output: &str,
        is_error: bool,
        forced: Option<ChildStatus>,
        now_ms: i64,
    ) {
        let output = take_chars(&redact(output), self.config.output_max_chars as usize);
        self.change(parent_run_id, id, |r| {
            r.status = forced.unwrap_or(if is_error {
                ChildStatus::Failed
            } else {
                ChildStatus::Completed
            });
            r.finished_at_ms = Some(now_ms);
            r.output = output.clone();
        });
    }

    /// Every record of one parent, oldest first.
    pub fn list(&self, parent_run_id: &str) -> Vec<ChildRun> {
        self.store
            .load()
            .into_iter()
            .filter(|r| r.parent_run_id == parent_run_id)
            .collect()
    }

    /// One record of one parent, or None. Ids from another
    /// parent never resolve.
    pub fn get(&self, parent_run_id: &str, id: &str) -> Option<ChildRun> {
        self.list(parent_run_id).into_iter().find(|r| r.id == id)
    }

    /// Finished background results not yet delivered to
    /// this parent.
    pub fn pending(&self, parent_run_id: &str) -> Vec<ChildRun> {
        self.list(parent_run_id)
            .into_iter()
            .filter(|r| r.background && !r.status.active() && !r.delivered)
            .collect()
    }

    /// Mark one background result delivered.
    pub fn acknowledge(&self, parent_run_id: &str, id: &str) {
        self.change(parent_run_id, id, |r| r.delivered = true);
    }

    /// The stop flag for one child, created on first use.
    /// The child loop reads it between steps; a stop call
    /// sets it.
    pub fn stop_flag(&self, id: &str) -> Arc<AtomicBool> {
        let mut stops = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        stops
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(AtomicBool::new(false)))
            .clone()
    }

    /// Ask one child to stop. Returns true when a record
    /// for it exists under this parent.
    pub fn request_stop(&self, parent_run_id: &str, id: &str) -> bool {
        if self.get(parent_run_id, id).is_none() {
            return false;
        }
        self.stop_flag(id).store(true, Ordering::SeqCst);
        true
    }

    /// True when a stop was requested for this child.
    pub fn stop_requested(&self, id: &str) -> bool {
        self.stop_flag(id).load(Ordering::SeqCst)
    }
}

/// The current unix time in millis. One place so tests
/// can pass their own times to the record functions.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> SubagentsConfig {
        SubagentsConfig::default()
    }

    fn run(id: &str, parent: &str) -> ChildRun {
        ChildRun {
            id: id.to_string(),
            parent_run_id: parent.to_string(),
            name: "Checker".to_string(),
            prompt: "check the thing".to_string(),
            model: "m1".to_string(),
            provider_id: "p1".to_string(),
            background: false,
            status: ChildStatus::Queued,
            created_at_ms: 100,
            started_at_ms: None,
            finished_at_ms: None,
            steps: Vec::new(),
            preview: String::new(),
            output: String::new(),
            delivered: false,
        }
    }

    fn runs() -> Runs {
        Runs::new(Box::new(MemoryStore::default()), config(), 1_000)
    }

    #[test]
    fn child_record_carries_the_parent_link() {
        let runs = runs();
        runs.register(run("sub-1", "thread-9")).unwrap();
        let got = runs.get("thread-9", "sub-1").expect("record present");
        assert_eq!(got.parent_run_id, "thread-9");
        assert_eq!(got.id, "sub-1");
        // Ids from another parent never resolve.
        assert!(runs.get("thread-other", "sub-1").is_none());
    }

    #[test]
    fn duplicate_registration_is_refused() {
        let runs = runs();
        runs.register(run("sub-1", "thread-9")).unwrap();
        assert!(runs.register(run("sub-1", "thread-9")).is_err());
    }

    #[test]
    fn finish_words_follow_the_outcome() {
        let runs = runs();
        runs.register(run("sub-1", "thread-9")).unwrap();
        runs.finish("thread-9", "sub-1", "the answer", false, None, 2_000);
        let got = runs.get("thread-9", "sub-1").unwrap();
        assert_eq!(got.status, ChildStatus::Completed);
        assert_eq!(got.output, "the answer");
        assert_eq!(got.finished_at_ms, Some(2_000));

        runs.register(run("sub-2", "thread-9")).unwrap();
        runs.finish("thread-9", "sub-2", "it broke", true, None, 3_000);
        assert_eq!(
            runs.get("thread-9", "sub-2").unwrap().status,
            ChildStatus::Failed
        );

        runs.register(run("sub-3", "thread-9")).unwrap();
        runs.finish(
            "thread-9",
            "sub-3",
            "Stopped by user.",
            true,
            Some(ChildStatus::Stopped),
            4_000,
        );
        assert_eq!(
            runs.get("thread-9", "sub-3").unwrap().status,
            ChildStatus::Stopped
        );
    }

    #[test]
    fn active_records_become_interrupted_on_load() {
        let store = MemoryStore::default();
        let mut active = run("sub-1", "thread-9");
        active.status = ChildStatus::Running;
        store.save(&[active]).unwrap();
        let runs = Runs::new(Box::new(store), config(), 5_000);
        let got = runs.get("thread-9", "sub-1").unwrap();
        assert_eq!(got.status, ChildStatus::Interrupted);
        assert!(got
            .output
            .contains("Interrupted when the app process stopped"));
    }

    #[test]
    fn retention_keeps_live_plus_the_finished_tail() {
        let mut config = config();
        config.finished_kept = 2;
        let runs = Runs::new(Box::new(MemoryStore::default()), config, 1_000);
        for n in 1..=4 {
            let id = format!("sub-{n}");
            runs.register(run(&id, "thread-9")).unwrap();
            runs.finish("thread-9", &id, "done", false, None, 2_000);
        }
        runs.register(run("sub-live", "thread-9")).unwrap();
        let ids: Vec<String> = runs.list("thread-9").into_iter().map(|r| r.id).collect();
        assert_eq!(ids, vec!["sub-3", "sub-4", "sub-live"]);
    }

    #[test]
    fn steps_are_capped_redacted_and_tailed() {
        let mut config = config();
        config.steps_kept = 2;
        config.step_max_chars = 10;
        let runs = Runs::new(Box::new(MemoryStore::default()), config, 1_000);
        runs.register(run("sub-1", "thread-9")).unwrap();
        runs.record_step("thread-9", "sub-1", "first step line");
        runs.record_step("thread-9", "sub-1", "second");
        runs.record_step("thread-9", "sub-1", "third Bearer abcdef");
        let got = runs.get("thread-9", "sub-1").unwrap();
        assert_eq!(got.steps.len(), 2);
        assert_eq!(got.steps[0], "second");
        assert!(got.steps[1].starts_with("third Bear"));
        assert!(!got.steps[1].contains("abcdef"));
    }

    #[test]
    fn report_shape_names_state_task_and_result() {
        let runs = runs();
        runs.register(run("sub-1", "thread-9")).unwrap();
        runs.finish("thread-9", "sub-1", "the answer", false, None, 2_000);
        let got = runs.get("thread-9", "sub-1").unwrap();
        let report = got.report(&config());
        assert!(report.starts_with("Checker [sub-1]: completed"));
        assert!(report.contains("Task: check the thing"));
        assert!(report.contains("Result:\nthe answer"));
    }

    #[test]
    fn pending_and_acknowledge_track_background_delivery() {
        let runs = runs();
        let mut bg = run("sub-1", "thread-9");
        bg.background = true;
        runs.register(bg).unwrap();
        runs.finish("thread-9", "sub-1", "done", false, None, 2_000);
        assert_eq!(runs.pending("thread-9").len(), 1);
        runs.acknowledge("thread-9", "sub-1");
        assert!(runs.pending("thread-9").is_empty());
    }

    #[test]
    fn stop_flag_round_trips() {
        let runs = runs();
        runs.register(run("sub-1", "thread-9")).unwrap();
        assert!(!runs.stop_requested("sub-1"));
        assert!(runs.request_stop("thread-9", "sub-1"));
        assert!(runs.stop_requested("sub-1"));
        assert!(!runs.request_stop("thread-9", "sub-nope"));
    }
}

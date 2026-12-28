//! Global app state for the Android core.
//!
//! One `AppState` lives in a `OnceLock<Mutex<..>>`: the files
//! dir, the loaded settings, the diagnostic log, the telemetry
//! handle, the Android-side facts (app version, device, Android
//! release), and whether the last generate produced a think
//! block. The inference session and the model catalog each
//! live in their own slot beside it.
//!
//! The step-text mirror at the bottom mirrors the C bridge
//! (`app-android/jni/bridge.cpp`): plain static byte buffers for
//! the step file path and the current step text, written with
//! plain unsynchronized writes, so the crash handler can read
//! them from inside a signal handler exactly like the C code
//! read its `g_step` / `g_step_path` globals.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use jni::objects::GlobalRef;
use jni::JavaVM;
use pa_cloud_brain::Catalog;
use pa_config::Settings;
use pa_diagnostics::DiagLog;
use pa_inference::Session;
use pa_telemetry::Telemetry;

/// Everything the JNI exports share, built once at setup.
pub struct AppState {
    /// The app files dir; every other path hangs off this.
    pub files_dir: PathBuf,
    /// Settings loaded from `files_dir/settings.json`.
    pub settings: Settings,
    /// The on-device diagnostic log rooted at `files_dir`.
    pub diag: DiagLog,
    /// Telemetry rooted at `files_dir`, driven by `settings`.
    pub telemetry: Telemetry,
    /// App version name, from the Java shell at setup.
    pub app_version: String,
    /// Device model string, from the Java shell at setup.
    pub device: String,
    /// Android release string, from the Java shell at setup.
    pub android_release: String,
    /// Whether the most recent generate saw a think block.
    pub last_thought: bool,
    /// The live voice recording session (Phase 13 part
    /// one), or `None` when no session is recording. The
    /// session type lives in `crate::voice_jni`.
    pub voice_session: Option<crate::voice_jni::VoiceSession>,
}

static STATE: OnceLock<Mutex<AppState>> = OnceLock::new();

/// The one inference session slot. `Session` holds raw llama.cpp
/// pointers, so it is not `Send` on its own; every access goes
/// through this mutex and the session is only ever used on the
/// calling thread while the lock is held, exactly like the C
/// bridge's globals were only touched from JNI calls.
pub struct SessionSlot(Mutex<Option<Session>>);

// SAFETY: the mutex serializes all access, and the session is
// never moved to or used from another thread outside the lock.
unsafe impl Sync for SessionSlot {}

/// The global session slot: `None` until a model loads.
pub static SESSION: SessionSlot = SessionSlot(Mutex::new(None));

impl SessionSlot {
    /// Lock the slot. A poisoned lock still yields its contents;
    /// a dead generate must not wedge every later call.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Option<Session>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The per-thread system prompt override slot. The Java local
/// provider sets it before every generate from the open
/// thread's stored system prompt (a Pal's prompt, Phase 4);
/// an empty string means no override, and the generate falls
/// back to the configured `system_prompt`. It is a plain
/// string behind a mutex, set and read only from JNI calls.
pub struct SystemPromptSlot(Mutex<String>);

/// The global system prompt override slot: empty until a
/// thread with a system prompt generates.
pub static SYSTEM_PROMPT: SystemPromptSlot = SystemPromptSlot(Mutex::new(String::new()));

impl SystemPromptSlot {
    /// Replace the override. A poisoned lock still takes the
    /// write; a dead generate must not wedge every later call.
    pub fn set(&self, text: String) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = text;
    }

    /// The current override, cloned out of the lock.
    pub fn get(&self) -> String {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// The per-turn local thinking instruction slot (NG10 R3b).
/// The Java local provider sets it before every generate from
/// the turn's resolved local ladder level, beside the system
/// prompt override: Some(true) and Some(false) carry the
/// resolved TOGGLE answer into the prompt render, and None
/// means no instruction, which renders exactly as builds
/// before this release did. It is read once per generate
/// call, so an instruction from one thread's turn can never
/// leak into another's.
pub struct LocalThinkingSlot(Mutex<Option<bool>>);

/// The global local thinking instruction slot: None until a
/// local turn resolves a level.
pub static LOCAL_THINKING: LocalThinkingSlot = LocalThinkingSlot(Mutex::new(None));

impl LocalThinkingSlot {
    /// Replace the instruction. A poisoned lock still takes
    /// the write; a dead generate must not wedge later calls.
    pub fn set(&self, value: Option<bool>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = value;
    }

    /// The current instruction.
    pub fn get(&self) -> Option<bool> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The loaded session's cancel token slot (KG17), beside
/// the local thinking slot. It exists because the cancel
/// path cannot take the session lock: a generate holds
/// that lock for its whole run, so a stop that had to
/// lock it would land only when the step ended, which is
/// the step boundary stop this release removes. The load
/// paths install the session's token here; the bridge's
/// cancel export sets it without touching the session.
pub struct GenerateCancelSlot(Mutex<Option<pa_inference::CancelToken>>);

/// The global generate cancel slot: empty until a model
/// loads.
pub static GENERATE_CANCEL: GenerateCancelSlot = GenerateCancelSlot(Mutex::new(None));

impl GenerateCancelSlot {
    /// Install the loaded session's token, replacing any
    /// token a previous session left behind.
    pub fn set(&self, token: Option<pa_inference::CancelToken>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = token;
    }

    /// Cancel the running generate through the installed
    /// token. Returns whether a token was installed, so
    /// the caller can tell a landed cancel from a stop
    /// pressed with no model loaded.
    pub fn cancel(&self) -> bool {
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(token) => {
                token.cancel();
                true
            }
            None => false,
        }
    }
}

/// The model catalog slot, beside the session slot. `None`
/// until a fetched cache installs a catalog; the read path
/// lazy-loads the bundled snapshot on first use, so a
/// lookup before any fetch still answers.
pub struct CatalogSlot(Mutex<Option<Catalog>>);

/// The global catalog slot: `None` until a catalog loads.
pub static CATALOG: CatalogSlot = CatalogSlot(Mutex::new(None));

impl CatalogSlot {
    /// Lock the slot. A poisoned lock still yields its contents;
    /// one bad catalog call must not wedge the rest.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Option<Catalog>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The memory store slot (Phase 9), beside the catalog slot.
/// `Store` owns a database connection and its key material,
/// so it is not `Send` on its own; every access goes through
/// this mutex and the store is only ever used on the calling
/// thread while the lock is held, exactly like the session
/// slot above.
pub struct MemorySlot(Mutex<Option<pa_memory::Store>>);

// SAFETY: the mutex serializes all access, and the store is
// never moved to or used from another thread outside the lock.
unsafe impl Sync for MemorySlot {}

/// The global memory slot: `None` until the shell opens the
/// store through `nativeMemoryOpen`.
pub static MEMORY: MemorySlot = MemorySlot(Mutex::new(None));

impl MemorySlot {
    /// Lock the slot. A poisoned lock still yields its contents;
    /// one bad memory call must not wedge the rest.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Option<pa_memory::Store>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The skills store state (Phase 10), beside the memory
/// slot. Playbooks are plain files on disk, not a database:
/// the state is only the two paths the shell opened (the
/// user playbook folder and the pins file) plus the one
/// install ask waiting for the owner's answer, if any. The
/// catalog and the pins are re-read from those paths on
/// every call, so this slot never holds a stale copy.
pub struct SkillsState {
    /// The folder holding the owner's own playbooks, one
    /// folder per playbook under it.
    pub user_root: PathBuf,
    /// The pins file: which user playbook text hashes the
    /// owner has approved.
    pub pins_path: PathBuf,
    /// The install ask waiting for an answer, if any:
    /// (playbook name, payload hash, content hash). The
    /// content hash is checked again at answer time, so a
    /// playbook edited after the ask is never installed on
    /// the strength of the old text.
    pub pending: Option<(String, String, String)>,
}

/// The skills slot type, mirroring `MemorySlot`.
pub struct SkillsSlot(Mutex<Option<SkillsState>>);

// SAFETY: the mutex serializes all access, and the state is
// only ever used on the calling thread while the lock is
// held, exactly like the memory slot above.
unsafe impl Sync for SkillsSlot {}

/// The global skills slot: `None` until the shell opens the
/// skills store through `nativeSkillsOpen`.
pub static SKILLS: SkillsSlot = SkillsSlot(Mutex::new(None));

impl SkillsSlot {
    /// Lock the slot. A poisoned lock still yields its contents;
    /// one bad skills call must not wedge the rest.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Option<SkillsState>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The registered Java tool host (Phase 6): the JavaVM it
/// can be reached through, plus a global reference to the
/// `net.itak.phoneagent.ToolHost` object the shell built.
/// Held behind an `Arc` in the slot below so a chat tools
/// registry built for one agent run can share it without
/// cloning the global reference itself.
pub struct ToolHostRef {
    /// The JavaVM the host object lives in.
    pub vm: JavaVM,
    /// Global reference to the ToolHost object.
    pub host: GlobalRef,
}

/// The tool host slot, beside the catalog slot. `None`
/// until the shell registers its ToolHost through
/// `nativeRegisterToolHost`; the chat tools that need the
/// phone side answer honestly while it is empty.
pub struct ToolHostSlot(Mutex<Option<Arc<ToolHostRef>>>);

/// The global tool host slot: `None` until a host registers.
pub static TOOL_HOST: ToolHostSlot = ToolHostSlot(Mutex::new(None));

impl ToolHostSlot {
    /// Lock the slot. A poisoned lock still yields its
    /// contents; one bad tool call must not wedge the rest.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Option<Arc<ToolHostRef>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The hands emergency stop latch, beside the tool host
/// slot. Set by the shell's stop paths (the hardware key
/// and the notification action) through the actions JNI
/// export, read by the actions tool registry before every
/// call so a stopped run's hands halt at the next call
/// instead of finishing the gesture in flight, and reset
/// when a hands run starts. It is a plain atomic: the
/// stop must land even while an action call is running on
/// another thread, so no lock may sit between the press
/// and the latch.
static HANDS_STOPPED: AtomicBool = AtomicBool::new(false);

/// Whether the hands emergency stop latch is set.
pub fn hands_stopped() -> bool {
    HANDS_STOPPED.load(Ordering::SeqCst)
}

/// Set or clear the hands emergency stop latch.
pub fn set_hands_stopped(value: bool) {
    HANDS_STOPPED.store(value, Ordering::SeqCst);
}

/// Register the shell's tool host, replacing any host
/// registered before it.
pub fn set_tool_host(vm: JavaVM, host: GlobalRef) {
    *TOOL_HOST.lock() = Some(Arc::new(ToolHostRef { vm, host }));
}

/// The registered tool host, shared out of the slot, or
/// `None` when no host has registered yet.
pub fn tool_host() -> Option<Arc<ToolHostRef>> {
    TOOL_HOST.lock().clone()
}

/// Install a freshly parsed catalog as the serving catalog,
/// replacing whatever served before it.
pub fn install_catalog(catalog: Catalog) {
    *CATALOG.lock() = Some(catalog);
}

/// Run `f` against the serving catalog, lazy-loading the
/// bundled snapshot into the slot on first use when no
/// fetched catalog has been installed yet.
pub fn with_catalog<R>(f: impl FnOnce(&Catalog) -> R) -> R {
    let mut guard = CATALOG.lock();
    if guard.is_none() {
        *guard = Some(Catalog::bundled_snapshot());
    }
    let catalog = guard.as_ref().expect("catalog set above");
    f(catalog)
}

/// Build a state rooted at `files_dir`, loading settings from
/// `files_dir/settings.json` (defaults when the file is absent
/// or unreadable, per pa-config).
fn build_state(
    files_dir: PathBuf,
    utc_offset_secs: i64,
    app_version: String,
    device: String,
    android_release: String,
) -> AppState {
    let settings = Settings::load_or_default(&files_dir.join("settings.json"));
    AppState {
        diag: DiagLog::new(files_dir.clone(), utc_offset_secs),
        telemetry: Telemetry::new(files_dir.clone(), settings.clone()),
        files_dir,
        settings,
        app_version,
        device,
        android_release,
        last_thought: false,
        voice_session: None,
    }
}

/// Full init from `Core.nativeSetup`. Idempotent: the first call
/// builds the state; a later call refreshes the settings, diag,
/// telemetry, and Android facts in place (keeping
/// `last_thought` and any live voice session), so both the
/// activity and the services can call setup on start, as the
/// Java `Core.setup` documents. The voice session is live
/// only in this state, so a refresh must carry it over: the
/// voice session service calls setup when it starts, which
/// happens after the session was opened, and dropping the
/// session there would orphan the recording.
pub fn init_full(
    files_dir: PathBuf,
    utc_offset_secs: i64,
    app_version: String,
    device: String,
    android_release: String,
) {
    let fresh = build_state(
        files_dir,
        utc_offset_secs,
        app_version,
        device,
        android_release,
    );
    match STATE.get() {
        None => {
            let _ = STATE.set(Mutex::new(fresh));
        }
        Some(lock) => {
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let last_thought = guard.last_thought;
            let voice_session = guard.voice_session.take();
            *guard = AppState {
                last_thought,
                voice_session,
                ..fresh
            };
        }
    }
}

/// Init from `LlamaBridge.nativeSetDiagPath`, which may run
/// before `nativeSetup`: settings defaults load (offset 0, empty
/// Android facts) and a later `init_full` fills the rest in.
/// A no-op when the state already exists.
pub fn ensure_init(files_dir: PathBuf) {
    if STATE.get().is_none() {
        let state = build_state(files_dir, 0, String::new(), String::new(), String::new());
        let _ = STATE.set(Mutex::new(state));
    }
}

/// Run `f` against the state when it exists; returns whether it
/// ran. JNI exports that need the state treat "not set up" as a
/// plain no-op or a default answer, never a panic.
pub fn with_state<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    let lock = STATE.get()?;
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut guard))
}

/// The current settings, or plain defaults when setup has not
/// run yet (the C bridge ran on compiled-in values the same way).
pub fn settings_or_default() -> Settings {
    with_state(|s| s.settings.clone()).unwrap_or_default()
}

/// Append one line to the diagnostic log when setup has run.
pub fn diag_log(msg: &str) {
    with_state(|s| s.diag.log(msg));
}

/// Record whether the last generate produced a think block.
pub fn set_last_thought(thought: bool) {
    with_state(|s| s.last_thought = thought);
}

/// The step mirror and crash handlers live in `crate::step_mirror`;
/// they are re-exported here so call sites read as one state surface.
pub use crate::step_mirror::{install_crash_handlers, set_step, set_step_path};

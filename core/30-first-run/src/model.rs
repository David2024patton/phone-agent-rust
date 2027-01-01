//! The capability facts and the checklist row shape.
//!
//! The shell reads every fact live off the device at the
//! moment the PowerUps step is shown (and again when the
//! step regains focus): permission grant states from the
//! package manager and the system settings, the battery
//! exemption from the power manager, and the Shizuku
//! state from the shell's own Shizuku shim. This crate
//! never reads a device itself; facts arrive as inputs,
//! so the builder is fully testable off device.
//!
//! A capability the build does not carry is marked
//! absent by the shell leaving its fact at the absent
//! value (for Shizuku, `ShizukuFact::Absent`); the
//! builder then emits no row for it at all.

use serde::{Deserialize, Serialize};

/// The Shizuku service state, mirroring the states the
/// shell's Shizuku shim can prove. `Absent` means the
/// build or the phone carries no Shizuku road at all:
/// no row is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShizukuFact {
    /// No Shizuku on this phone and no row.
    Absent,
    /// Shizuku is not installed.
    NotInstalled,
    /// Installed but not running.
    NotRunning,
    /// Running, but Alpha83 has no permission yet.
    RunningNoPermission,
    /// Permission granted, the privileged service is
    /// not ready yet.
    GrantedWaiting,
    /// Permission granted and the service is ready.
    Ready,
}

/// The Linux environment state, mirroring the states
/// the environment backend (core/38-linux-env) can
/// prove from its marker and file records. `Absent`
/// means the environment is turned off in settings:
/// no row is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinuxEnvFact {
    /// The environment is turned off and no row.
    Absent,
    /// Nothing is installed yet.
    NotInstalled,
    /// Installed, but some package files are gone.
    Broken,
    /// Installed and whole.
    Ready,
}

/// Every fact the checklist is built from. Each field is
/// a live read, never a stored claim: a fact that was
/// true yesterday and is false now must build the row
/// the phone shows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CapabilityFacts {
    /// POST_NOTIFICATIONS grant (always true below
    /// Android 13, where the permission does not exist).
    pub notifications_granted: bool,
    /// All-files access (MANAGE_EXTERNAL_STORAGE) grant.
    pub all_files_granted: bool,
    /// RECORD_AUDIO grant, the microphone dictation uses.
    pub microphone_granted: bool,
    /// Battery optimization exemption grant.
    pub battery_exempt: bool,
    /// The Shizuku service state.
    pub shizuku: ShizukuFact,
    /// The Linux environment state.
    pub linux_env: LinuxEnvFact,
}

impl Default for CapabilityFacts {
    fn default() -> Self {
        CapabilityFacts {
            notifications_granted: false,
            all_files_granted: false,
            microphone_granted: false,
            battery_exempt: false,
            shizuku: ShizukuFact::Absent,
            linux_env: LinuxEnvFact::Absent,
        }
    }
}

/// One PowerUps checklist row, rendered by the shell
/// exactly as built here: a done row carries the check
/// badge and no button (`verb` empty); an open row
/// carries a button labeled with its own `verb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChecklistRow {
    /// Stable row id the shell routes the verb tap by:
    /// notifications, storage, microphone, shizuku,
    /// battery, linux_env.
    pub id: String,
    /// The row title.
    pub title: String,
    /// The one-line status body. A done row leads with
    /// the state word (the original's Optional to Ready
    /// swap, in our own words per row).
    pub body: String,
    /// True when the capability is really on.
    pub done: bool,
    /// The button label for an open row; empty when done.
    pub verb: String,
}

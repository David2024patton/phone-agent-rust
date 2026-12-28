//! Module 29-update-download: the background update
//! download hand-off seam (0.36.112).
//!
//! The updater download used to run on a plain thread in
//! the shell's Updater class. When the user switched to
//! another app, Android could kill the process and the
//! thread with it; only the persisted state record and
//! the part file survived, so the returning card showed
//! a paused download. This module is the seam the new
//! foreground service (UpdateDownloadService in the
//! shell) runs on: it owns the state hand-off shape the
//! service publishes and the card restores from.
//!
//! - `state` holds the snapshot and the event machine:
//!   start, progress publish, completion (through the
//!   verifying phase the existing byte count and SHA-256
//!   check runs in), and failure with its reason stated.
//!   Invalid transitions are refused in plain words, so
//!   a service and a card can never disagree silently.
//! - `text` holds the notification wording and the
//!   percent and size math, one source for the service
//!   notification and any surface that names progress.
//! - `config` holds the service configuration shape,
//!   read from the named settings in core/01-config.
//!
//! Diagnostics and telemetry ride the caller's channels:
//! this crate emits no log lines and no pulses itself.
//! The shell fires one pulse per hand-off event using
//! the event names in `config` (names and counts only,
//! never a URL, a fingerprint, or file contents).

pub mod config;
pub mod state;
pub mod text;

pub use config::{config_json, ServiceConfig};
pub use state::{Event, Phase, RestoreView, Snapshot};
pub use text::{notification_text, percent};

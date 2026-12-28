//! Module 33-backup: settings and chat backup and restore
//! (parity item KG41).
//!
//! One package, one restore path. A backup is a single
//! versioned JSON package holding the portable settings
//! document and every chat thread record, with a manifest
//! and a SHA-256 checksum over the payload. It is written
//! and read through the Android file door (the shell's
//! CreateDocument and OpenDocument pickers), the same door
//! the original's backup sheets use.
//!
//! The security rule of this module, set by the Telegram
//! lane and stated on the backup surface itself: a backup
//! never carries credential material. API keys, sign-in
//! tokens, pairing material, and keystore material are
//! stripped at export, the finished package is scanned and
//! refused whole if any credential-shaped field survives,
//! and a restore strips the same fields from an incoming
//! package instead of planting them. KeyVault contents are
//! device-wrapped and never travel.
//!
//! Restore honesty: a package is validated whole (format,
//! version, caps, per-chat shape, checksum) before anything
//! is written, so a malformed, foreign, or tampered package
//! is refused whole and never half-applied. Chats merge the
//! original's way: a chat already on the phone is skipped,
//! never overwritten and never duplicated. Settings replace
//! the portable document. The report says what was
//! restored, what was skipped, and why, in plain words.
//!
//! Backup and restore are the user's own data operations on
//! their own device; they do not ride the approvals ladder.
//! The shell warns before a restore runs that settings will
//! be replaced and existing chats kept.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: diag lines and Beacon pulse events carry event
//! names and counts only, never content (see diag.rs). The
//! wiring lives in app-core's backup_jni, against the
//! landed pa-config settings, and the shell's Backups
//! screen.

pub mod config;
pub mod diag;
pub mod package;
pub mod restore;
pub mod sanitize;

pub use config::BackupConfig;
pub use package::{build_package, decode_package, BackupPackage, Manifest, PackageError};
pub use restore::{apply_restore, preview_restore, BackupStore, MemoryStore, RestoreReport};
pub use sanitize::{count_credential_fields, strip_credentials};

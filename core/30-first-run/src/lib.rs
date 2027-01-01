//! Module 30-first-run: the first-run flow shape (KG42).
//!
//! The first-run flow gains the three steps the original
//! has and ours did not: a storage step, a restore step,
//! and a PowerUps capability checklist. This crate owns
//! the checklist: the one place where the flow states
//! what the build can actually do.
//!
//! File map, one job per file:
//!
//! - `model` holds the capability facts the shell reads
//!   live off the device (permission grants, the battery
//!   exemption, the Shizuku service state) and the
//!   checklist row shape the shell renders.
//! - `checklist` holds the pure builder: rows are built
//!   from the facts only. A granted row carries the done
//!   state and no verb; an ungranted row carries its own
//!   verb (the original's shape). A capability the facts
//!   mark absent never gets a row: the checklist never
//!   claims a capability the build does not have (the
//!   honesty rule from David's phone test, item 4).
//! - `diag` holds the plain words diagnostic notes this
//!   crate hands back; every refusal is a note, never a
//!   panic.
//!
//! The step switches and caps live in core/01-config
//! (`first_run_storage_step_enabled`,
//! `first_run_restore_step_enabled`,
//! `first_run_powerups_step_enabled`,
//! `first_run_restore_name_max_chars`,
//! `first_run_storage_advance_delay_ms`); nothing in
//! this crate hard codes a limit or a label that the
//! settings file should own.
//!
//! Diagnostics: problems are plain words notes returned
//! with the result. Telemetry: the shell emits the
//! `first_run_storage_granted`, `first_run_restore_picked`,
//! `first_run_powerups_shown`, and `first_run_powerup_done`
//! pulses through the app telemetry channel (the Beacon
//! collector, https://pulse.itak.live/pulse) at the
//! moments those things happen; pulses carry event
//! names and counts only, never file names or content,
//! and this crate itself sends nothing.

pub mod checklist;
pub mod diag;
pub mod model;

pub use checklist::build_checklist;
pub use model::{CapabilityFacts, ChecklistRow, LinuxEnvFact, ShizukuFact};

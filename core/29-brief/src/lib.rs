//! Module 29-brief: the morning brief (Phase 21 step 2).
//!
//! Once a day, at the named setting `assistant_brief_time`
//! in core/01-config (switch `assistant_brief_enabled`,
//! default on), the Assistant home shows a brief card
//! assembled on device from stores the harness already
//! keeps. This crate owns the assembly. It collects
//! nothing new and watches nothing: every fact in a brief
//! arrives as an input the shell read out of an existing
//! store.
//!
//! File map, one job per file:
//!
//! - `model` holds the input facts (run facts read from
//!   the run records, waiting asks read from the records
//!   parked at the approvals ladder, the active Pro's name
//!   and starters) and the assembled brief itself.
//! - `schedule` holds the standing jobs interface the
//!   brief reads due and ran lines through, plus the
//!   pre Step 3 source that reads the playbook list and
//!   reports none scheduled. Step 3's schedule store
//!   fills the same interface from app-core's jobs_jni;
//!   the brief did not change when it landed.
//! - `assemble` holds the pure assembly: due check,
//!   since the last brief filtering, line building, caps,
//!   and the speech text. Clock free like the rest of the
//!   core: the shell passes the local date and the local
//!   minutes of day in, this crate never reads a clock.
//! - `store` holds the one small brief store file: the
//!   last assembled brief with its date and the watermark
//!   the next brief reads "since the last brief" from.
//!   Assembly happens once per day; reassembly is a named
//!   action the shell calls, never a silent refresh, and
//!   this store is what makes that provable.
//!
//! Diagnostics: every refusal and store problem is a
//! plain words note returned with the result or passed to
//! the caller's log callback, never a panic. Telemetry:
//! the shell emits the `brief_shown`, `brief_rebuilt`,
//! and `brief_spoken` pulses through the app telemetry
//! channel (the Beacon collector) at the moments those
//! things happen; the pulses carry event names only,
//! never brief text or any other content, and this crate
//! itself sends nothing.

pub mod assemble;
pub mod model;
pub mod schedule;
pub mod store;

pub use assemble::{assemble, brief_due, parse_brief_time, BriefConfig, DEFAULT_BRIEF_TIME};
pub use model::{Brief, BriefInputs, RunFact, WaitingAsk};
pub use schedule::{PlaybookSchedule, StandingJobs};
pub use store::{load_store, save_store, BriefStore};

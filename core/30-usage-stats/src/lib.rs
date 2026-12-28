//! Module 30-usage-stats: the Usage and stats screen
//! (KG44).
//!
//! The screen behind the Settings Usage slot row. It
//! counts only what the app already records: thread
//! records (sessions, turns, messages, and each thread's
//! provider and model fields) and run records (agent
//! runs, steps, run time, and the task budget's spent
//! tokens and estimated cost). It keeps no store of its
//! own and duplicates no record: the shell gathers the
//! records, this crate aggregates them for one period,
//! and the shell renders the result.
//!
//! Figures our records do not carry are reported as
//! unavailable, never estimated silently: the input and
//! output token split, cached tokens and the cache hit
//! rate, per-request provider counts for plain chats,
//! peak token splits, and AI code change line counts.
//! The output names each gap so the screen can say so
//! plainly. See DRIFT-0.36.99 for the per-figure source
//! map.
//!
//! File map, one job per file:
//!
//! - `model` holds the input facts and the output shape.
//! - `window` holds the period windows: local-calendar
//!   ranges in the original's shape (Today, 1 week,
//!   1 month, Lifetime), computed from the instant and
//!   the device's UTC offset the shell passes in. This
//!   crate never reads a clock.
//! - `aggregate` holds the one read path: every figure
//!   on the screen computed from the gathered records.
//!
//! Diagnostics: problems with the input document come
//! back as a plain words note in the output, never a
//! panic. Telemetry: the shell emits the
//! `usage_stats_opened` and `usage_stats_period` pulses
//! (event names only, never figures) through the app
//! telemetry channel (Beacon, pulse.itak.live).

pub mod aggregate;
pub mod model;
pub mod window;

pub use aggregate::summarize;
pub use model::{UsageConfig, UsageInput, UsageReport};
pub use window::{window_for, Period, Window};

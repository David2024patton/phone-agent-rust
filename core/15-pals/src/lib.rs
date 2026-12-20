//! Module 15-pals: Pal presets: brain choice, prompt, tools,
//! strictness. Built-in Pals ship as data, not code.
//!
//! A Pal is a brain choice, a system prompt, a tool set, and an
//! approval strictness, saved as named config (Phase 4 of
//! docs/HARNESS-PLAN.md). Switching Pals is switching jobs: the
//! active Pal shapes the NEXT new chat (its brain scope and its
//! system prompt ride the thread record), never a live chat.
//!
//! File map, one job per file:
//!
//! - `pal` holds the Pal record, its JSON wire shape, and
//!   validation (plain words rejections, never a panic).
//! - `builtins` loads the built-in Pals from the shipped data
//!   file `assets/pals.json` (`include_str!`, the cloud brain
//!   catalog pattern).
//! - `strictness` holds the floor rule that combines a Pal's
//!   strictness with the permission ladder rung in force.
//! - `store` holds the user Pal store file (user Pals and the
//!   active id only) and builds the full state JSON the shell
//!   renders.
//!
//! Two Phase 4 limits ride with this crate, stated plainly:
//! tool sets are stored data only (no tool sets exist until
//! Phase 6, so every Pal carries "none"), and strictness is
//! stored plus computed and shown, with no loosening effect at
//! all until Phase 7. A Pal's strictness is a floor it can
//! raise, never a way past the ladder: a Pal carrying Full
//! access takes effect only when the ladder itself is set to
//! Full access.
//!
//! The feature sits behind the `pals_enabled` switch in
//! pa-config (named opt-out, default on); the shell wiring
//! (app-core `pals_jni`) checks the loaded setting and answers
//! an empty state when the switch is off. Diagnostics: every
//! rejection and store problem is a plain words note returned
//! with the result, and the JNI wire logs each note through the
//! app diag channel.

mod builtins;
mod pal;
mod store;
mod strictness;

pub use builtins::builtins;
pub use pal::Pal;
pub use store::{load, save, state_json, Loaded};
pub use strictness::{effective_strictness, valid_rung};

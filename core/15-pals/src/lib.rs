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
//! - `resolve` holds the known tool family list and resolves
//!   a Pal's stored tool set string against it (Phase 6):
//!   "none", "all", or a comma-separated list of family ids,
//!   with ids that do not exist yet reported as unknown. It
//!   also answers whether a stored value restricts a run's
//!   families at all (U1): "none" and empty name no
//!   restriction, any named set restricts to itself.
//! - `knowledge` holds the knowledge files and skill
//!   snapshots a Pal carries, plus the bounded local passage
//!   search over them.
//! - `prompt` holds the agent prompt block for a Pal, the
//!   tool definitions it offers a model, and the runner that
//!   executes those tools against the Pal's own data.
//! - `roster` holds the master Pro list (Phase 22 addendum
//!   two): every Pro's identity basics (id, name, avatar,
//!   description) and nothing else, in wire and prompt block
//!   shapes. The roster is awareness, never a channel.
//!
//! Strictness is a floor the run's approval rung now takes,
//! and it can only raise the rung, never loosen past the
//! ladder, per `strictness.rs`: a Pal carrying Full access
//! takes effect only when the ladder itself is set to Full
//! access.
//!
//! The feature sits behind the `pals_enabled` switch in
//! pa-config (named opt-out, default on); the shell wiring
//! (app-core `pals_jni`) checks the loaded setting and answers
//! an empty state when the switch is off. Diagnostics: every
//! rejection and store problem is a plain words note returned
//! with the result, and the JNI wire logs each note through the
//! app diag channel.

mod builtins;
mod knowledge;
mod pal;
mod prompt;
mod resolve;
mod roster;
pub mod skill_access;
mod store;
mod strictness;

pub use builtins::{builtins, ORCHESTRATOR_ID};
pub use knowledge::{
    passages, read_knowledge, relevance, search_knowledge, KnowledgeFile, KnowledgeHit,
    SkillSnapshot,
};
pub use pal::Pal;
pub use prompt::{agent_tools_json, prompt_block, run_agent_tool};
pub use resolve::{
    known_families, resolve_tool_set, restriction_for, KnownFamily, ResolvedToolSet,
};
pub use roster::{entry_json, roster_json, roster_of, roster_prompt_block, RosterEntry};
pub use skill_access::{
    access_json, can_load_library_skill, reachable_library_skills, LibrarySkill, SkillRef,
};
pub use store::{load, save, state_json, Loaded, MAX_USER_PALS};
pub use strictness::{effective_strictness, valid_rung};

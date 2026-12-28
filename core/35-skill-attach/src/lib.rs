//! Module 35-skill-attach: attaching a skill from chat
//! (parity KG32).
//!
//! Ours already loads a skill when a run's text opens
//! with its slash name: the prepare seam in app-core
//! (skills_jni, through skill_command::slash_invocation)
//! loads a usable, enabled, user-invocable skill ahead of
//! the trigger matches. What was missing is the
//! discoverable surface the original has: a picker sheet
//! to attach a skill from chat, and a slash list that
//! appears while typing so the owner picks instead of
//! remembering exact names. This crate owns the pure
//! decisions behind both surfaces, ported from the
//! original's SkillsPickerSheet, SlashMenu, and
//! SlashCommands.
//!
//! File map, one job per file:
//!
//! - `config` holds the attach configuration, built by
//!   the shell from the named `skill_attach_*` settings
//!   in core/01-config. No value lives as a literal in
//!   the surfaces.
//! - `diag` holds the telemetry event names. The shell
//!   emits them through the app telemetry channel (the
//!   Beacon collector at pulse.itak.live) at the moments
//!   those things happen; the pulses carry event names
//!   and counts only, never a skill's text, a search
//!   query, or any chat content, and this crate itself
//!   sends nothing.
//! - `model` holds one attachable skill as the surfaces
//!   show it: name, description, category, and the
//!   source word a skill is identified by beside its
//!   name (bundled, yours, workspace), the original's
//!   SkillUsedBadge words. The shell builds the entries
//!   from the one skill catalog in core/13-skills,
//!   winners only, already filtered to the skills the
//!   existing loader may load.
//! - `picker` holds the picker sheet's shape: the
//!   search filter (name, description, or category
//!   contains the query), the grouping by category in
//!   sorted order, the row order inside a group, the
//!   picker cap, and the two empty texts, all the
//!   original's rules.
//! - `slash` holds the slash list's shape: the menu
//!   query over the composer text (the original's
//!   menuQuery), the match ranking (the original's
//!   slashRank), the ranked and capped list, the pick
//!   decision (a skill pick attaches and leaves the
//!   words typed around the slash word in the
//!   composer), textAround, and composeSend, which is
//!   what the composer actually sends.
//!
//! One load path only: attaching sets composer state,
//! and Send composes "/name note" through composeSend,
//! which the existing prepare seam loads. This crate is
//! a door into that loader, never a second skill
//! engine, and attaching grants nothing: a skill's
//! allowed-tools list stays data, and every tool call
//! a loaded skill suggests still rides the normal
//! approvals ladder.

pub mod config;
pub mod diag;
pub mod model;
pub mod picker;
pub mod slash;

pub use config::AttachConfig;
pub use model::AttachEntry;
pub use picker::{grouped_picker, picker_empty_text, PickerGroup};
pub use slash::{
    compose_send, menu_query, pick_skill, ranked_slash, slash_no_match_text, text_around,
    MenuQuery, SlashPick,
};

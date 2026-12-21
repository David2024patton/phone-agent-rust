//! Module 13-skills: SKILL.md playbooks for working in apps.
//!
//! This crate owns the playbook format and everything around
//! it: parsing the frontmatter, loading the catalog (built-in
//! playbooks first, then the owner's own from a folder on
//! disk), the approval pins, the trigger matching that picks
//! a playbook for the moment, the token-capped index page,
//! and each playbook's manifest of named tools and apps.
//!
//! The trust rule, in plain words: playbooks that ship with
//! the app are trusted. A playbook the owner adds loads only
//! when the hash of its exact current text matches the pin
//! the owner approved. If the text changes after approval,
//! the playbook stops counting as approved until the owner
//! approves the new text. A playbook that breaks the format
//! rules is refused whole, with the reason in plain words,
//! never cut down and never guessed at.

pub mod builtins;
pub mod catalog;
pub mod frontmatter;
pub mod index;
pub mod manifest;
pub mod model;
pub mod pins;
pub mod trigger;

pub use catalog::{builtin_skills, load_catalog, scan_user_skills};
pub use frontmatter::{content_hash, declared_name, parse_skill};
pub use index::{build_index, estimate_tokens, IndexPage};
pub use manifest::{manifest, Manifest};
pub use model::{Catalog, Refusal, Skill, Source};
pub use pins::{PinState, PinStore};
pub use trigger::{match_kind, match_triggers};

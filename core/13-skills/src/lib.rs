//! Module 13-skills: SKILL.md playbooks for working in apps.
//!
//! This crate owns the playbook format and everything around
//! it: parsing the frontmatter (every top-level field kept,
//! the original's tiny scalar reader), loading the catalog
//! (built-in, the owner's own, and the workspace's project
//! playbooks, merged by the original's precedence), support
//! files, the third-party compatibility layer (variables,
//! command templating), the approval pins (keyed by name
//! plus source), per-skill enable state, the trigger
//! matching that picks a playbook for the moment, the
//! grouped index page, agent authoring (create, patch,
//! delete), the slash name set, the capability router, and
//! each playbook's manifest of named tools and apps.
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
pub mod diag;
pub mod frontmatter;
pub mod index;
pub mod manage;
pub mod manifest;
pub mod model;
pub mod pins;
pub mod router;
pub mod slash;
pub mod support;
pub mod template;
pub mod trigger;
pub mod variables;

pub use catalog::{builtin_skills, load_catalog, scan_layer, scan_user_skills};
pub use frontmatter::{
    content_hash, declared_name, parse_skill, parse_skill_lenient, parse_user_content,
    validate_user_content, ValidatedSkill,
};
pub use index::{build_index, estimate_tokens, truncate_catalog_description, IndexPage};
pub use manage::{delete_user, patch_user_or_copy, save_user, skill_template};
pub use manifest::{manifest, Manifest};
pub use model::{Catalog, Refusal, Skill, Source};
pub use pins::{PinState, PinStore};
pub use router::{route, skill_capability, Capability, CapabilityKind, RouteStep};
pub use slash::slash_names;
pub use trigger::{match_kind, match_triggers};

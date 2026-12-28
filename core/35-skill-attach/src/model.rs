//! One attachable skill, as the picker sheet and the
//! slash list show it.
//!
//! The shell builds these from the one skill catalog
//! in core/13-skills: the winning copy of each name,
//! already filtered to the skills the existing slash
//! loader may load (enabled, user-invocable, and
//! usable, meaning built in or pinned by the owner to
//! its current text). A skill that may not load never
//! appears on either surface, so a pick can never
//! promise a load the loader would refuse.

use serde::{Deserialize, Serialize};

/// One skill row on the attach surfaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachEntry {
    /// The skill's name. The surfaces show it as
    /// "/name", and the name is the pin key's first
    /// half everywhere else in the app.
    pub name: String,
    /// The skill's description, cut by the shell to
    /// the named description cap.
    pub description: String,
    /// The skill's category, from its frontmatter,
    /// "general" when the file names none. The picker
    /// groups by it.
    pub category: String,
    /// The source word a skill is identified by beside
    /// its name: bundled, yours, or workspace, the
    /// original's SkillUsedBadge words and the second
    /// half of the pin key (pins are keyed by name
    /// plus source).
    pub source_word: String,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn demo_entry(name: &str, category: &str) -> AttachEntry {
        AttachEntry {
            name: name.to_owned(),
            description: format!("The {name} skill"),
            category: category.to_owned(),
            source_word: "bundled".to_owned(),
        }
    }
}

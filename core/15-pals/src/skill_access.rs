//! Per-Pro skill access (Phase 22 addendum one): which
//! skills in the live library a Pro may load, beyond the
//! snapshots pinned on its own record.
//!
//! Two modes. "library": the Pro may load any skill in
//! the library, resolved live at run time. "chosen" (the
//! default): the Pro may load only the library skills
//! named on the Pro, keyed by name plus source the way
//! the approval pins are keyed. The default chosen set is
//! empty, which means snapshots only: that is the reach
//! every Pro had before this field existed, so no Pro
//! gains library access by surprise when the field lands,
//! and a record written before the field existed loads
//! with the default.
//!
//! Live reach is still ruled by the library itself: a
//! disabled skill is not reachable, and a changed skill
//! whose new text is unapproved is not approved. The tool
//! set ceiling is untouched: a Pro whose tool set leaves
//! the skills family out loads no skills at all, by
//! either road.
//!
//! This file holds the record shape and the pure reach
//! rule. The catalog itself lives in core/13-skills; the
//! caller hands the catalog rows in as plain data, so
//! this crate keeps no dependency on it.

use serde_json::{json, Value};

use crate::pal::Pal;
use crate::resolve::restriction_for;

/// Skill access mode words a Pal may carry.
pub const SKILL_ACCESS_MODES: [&str; 2] = ["chosen", "library"];
/// The default skill access mode: the chosen set.
pub const SKILL_ACCESS_DEFAULT_MODE: &str = "chosen";
/// Source words a chosen skill ref may carry, the
/// core/13-skills `Source::as_str` words.
pub const SKILL_SOURCES: [&str; 3] = ["built_in", "user", "project"];
/// Max library skills one Pal may name in its chosen set.
pub const MAX_SKILL_ACCESS_CHOSEN: usize = 32;
/// Max chars in one chosen skill name.
pub const MAX_SKILL_ACCESS_NAME_CHARS: usize = 100;

/// One library skill named on a Pro, keyed by name plus
/// source, the way the approval pins are keyed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRef {
    /// The skill's name in the library.
    pub name: String,
    /// The skill's source word, from `SKILL_SOURCES`.
    pub source: String,
}

/// One row of the live library as the reach rule sees it:
/// plain data handed in by the caller from the
/// core/13-skills catalog and pin store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySkill {
    /// The skill's name.
    pub name: String,
    /// The skill's source word, from `SKILL_SOURCES`.
    pub source: String,
    /// Whether the owner has this skill turned on.
    pub enabled: bool,
    /// Whether the skill's exact current text is approved
    /// (built-ins are approved by construction).
    pub approved: bool,
}

impl SkillRef {
    /// Parse the chosen list from the `skillAccess` JSON
    /// object. A missing or malformed list reads as empty.
    pub fn list_from_json(value: Option<&Value>) -> Vec<SkillRef> {
        let Some(items) = value
            .and_then(|v| v.get("chosen"))
            .and_then(Value::as_array)
        else {
            return Vec::new();
        };
        items
            .iter()
            .map(|item| SkillRef {
                name: item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                source: item
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            })
            .collect()
    }

    /// This ref as a JSON object in the wire shape.
    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "source": self.source })
    }
}

/// The skill access object for one Pal, in the wire shape:
/// `{"mode": "...", "chosen": [{"name","source"}]}`.
pub fn access_json(pal: &Pal) -> Value {
    json!({
        "mode": pal.skill_access_mode,
        "chosen": pal
            .skill_access_chosen
            .iter()
            .map(SkillRef::to_json)
            .collect::<Vec<_>>(),
    })
}

/// True when this Pal's tool set names a restriction and
/// the skills family is not in it: the ceiling that keeps
/// a Pro from loading any skill, snapshot or library.
pub fn skills_family_blocked(pal: &Pal) -> bool {
    match restriction_for(&pal.tool_set) {
        Some(allowed) => !allowed.iter().any(|family| family == "skills"),
        None => false,
    }
}

/// The library skills this Pal may load, from the catalog
/// rows handed in, in catalog order. The rule, in order:
/// the tool set ceiling first (no skills family, no
/// library skills at all), then live state (a disabled or
/// unapproved skill is never reachable), then the mode
/// (the whole library, or only the chosen name plus
/// source pairs). Snapshots are not library skills and
/// never appear here; they ride the record itself.
pub fn reachable_library_skills(pal: &Pal, catalog: &[LibrarySkill]) -> Vec<LibrarySkill> {
    if skills_family_blocked(pal) {
        return Vec::new();
    }
    catalog
        .iter()
        .filter(|skill| skill.enabled && skill.approved)
        .filter(|skill| match pal.skill_access_mode.as_str() {
            "library" => true,
            _ => pal
                .skill_access_chosen
                .iter()
                .any(|r| r.name == skill.name && r.source == skill.source),
        })
        .cloned()
        .collect()
}

/// Whether one named library skill is reachable by this
/// Pal, given its live state. The single-skill form of
/// `reachable_library_skills`, for a caller resolving one
/// load at a time.
pub fn can_load_library_skill(pal: &Pal, skill: &LibrarySkill) -> bool {
    reachable_library_skills(pal, std::slice::from_ref(skill)).len() == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal_with(mode: &str, chosen: Vec<SkillRef>) -> Pal {
        let mut p = Pal {
            id: "mine".to_owned(),
            name: "Mine".to_owned(),
            ..Pal::default()
        };
        p.skill_access_mode = mode.to_owned();
        p.skill_access_chosen = chosen;
        p
    }

    fn skill(name: &str, source: &str, enabled: bool, approved: bool) -> LibrarySkill {
        LibrarySkill {
            name: name.to_owned(),
            source: source.to_owned(),
            enabled,
            approved,
        }
    }

    fn catalog() -> Vec<LibrarySkill> {
        vec![
            skill("Alpha", "built_in", true, true),
            skill("Beta", "user", true, true),
            skill("Beta", "project", true, true),
            skill("Off", "user", false, true),
            skill("Unapproved", "user", true, false),
        ]
    }

    #[test]
    fn default_chosen_empty_reaches_no_library_skill() {
        // The default is today's behavior exactly: an empty
        // chosen set means snapshots only.
        let p = pal_with("chosen", Vec::new());
        assert!(reachable_library_skills(&p, &catalog()).is_empty());
    }

    #[test]
    fn chosen_set_reaches_only_the_named_name_plus_source() {
        let p = pal_with(
            "chosen",
            vec![SkillRef {
                name: "Beta".to_owned(),
                source: "user".to_owned(),
            }],
        );
        let reached = reachable_library_skills(&p, &catalog());
        assert_eq!(reached.len(), 1);
        assert_eq!(reached[0].source, "user");
        // The same name from another source is a different
        // skill and is not reached.
        assert!(!can_load_library_skill(
            &p,
            &skill("Beta", "project", true, true)
        ));
    }

    #[test]
    fn whole_library_reaches_every_live_skill() {
        let p = pal_with("library", Vec::new());
        let reached = reachable_library_skills(&p, &catalog());
        let names: Vec<&str> = reached.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Beta", "Beta"]);
    }

    #[test]
    fn disabled_and_unapproved_are_refused_in_both_modes() {
        for mode in SKILL_ACCESS_MODES {
            let p = pal_with(
                mode,
                vec![
                    SkillRef {
                        name: "Off".to_owned(),
                        source: "user".to_owned(),
                    },
                    SkillRef {
                        name: "Unapproved".to_owned(),
                        source: "user".to_owned(),
                    },
                ],
            );
            assert!(
                !can_load_library_skill(&p, &skill("Off", "user", false, true)),
                "mode {mode}"
            );
            assert!(
                !can_load_library_skill(&p, &skill("Unapproved", "user", true, false)),
                "mode {mode}"
            );
        }
    }

    #[test]
    fn tool_set_ceiling_blocks_both_modes() {
        let mut p = pal_with("library", Vec::new());
        p.tool_set = "workspace".to_owned();
        assert!(reachable_library_skills(&p, &catalog()).is_empty());
        p.tool_set = "skills".to_owned();
        assert_eq!(reachable_library_skills(&p, &catalog()).len(), 3);
        p.tool_set = "all".to_owned();
        assert_eq!(reachable_library_skills(&p, &catalog()).len(), 3);
    }
}

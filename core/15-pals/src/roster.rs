//! The master Pro list: the roster of every Pro on the
//! phone (Phase 22 addendum two).
//!
//! Every Pro can see who exists. The roster carries the
//! identity basics only: each entry is a Pro's id, name,
//! avatar, and description, and the specialty reads from
//! the description. A Pro's instructions, persona,
//! examples, thinking habits, knowledge, and memory are
//! never on the roster: the soul stays the Pro's own.
//! The privacy boundary is structural, not a filter: a
//! [`RosterEntry`] has no field that could carry soul
//! data, and [`roster_of`] copies only the four identity
//! fields out of each Pal record.
//!
//! The roster is the same records the Pro list surface
//! shows David (built-ins first, then user Pros, in store
//! order); there is no second list. Seeing is not
//! talking: the roster gives a Pro awareness of who
//! exists, never a channel to anyone outside its crew.
//! Its purpose is the pull-in (core/29-crew-roster): a
//! Pro cannot ask for help it does not know exists.
//!
//! Two renderings ride out of here. [`roster_json`] is
//! the wire shape the shell and the pull-in module read.
//! [`roster_prompt_block`] is the text a Pro's prompt
//! context carries, in crew work and in solo work alike:
//! the same block either way, with the viewing Pro's own
//! entry marked so it can tell itself from the table.
//!
//! Diagnostics: this module is pure and never fails; the
//! caller (app-core) logs a `crew_roster_built` diag note
//! with the entry count and fires the telemetry event of
//! the same name (event names and counts only, never
//! roster content) when it builds a roster.

use serde_json::{json, Value};

use crate::pal::Pal;

/// One row of the master Pro list: identity basics only.
///
/// There is deliberately no field for a Pro's system
/// prompt, persona, examples, thinking habits, knowledge,
/// skills, brain, tool set, strictness, or memory: what is
/// not a field cannot leak onto the roster.
#[derive(Debug, Clone, PartialEq)]
pub struct RosterEntry {
    /// The Pro's stable id, the name a pull-in request
    /// names its target by.
    pub id: String,
    /// The Pro's display name.
    pub name: String,
    /// The Pro's avatar name.
    pub avatar: String,
    /// The Pro's short description; the specialty reads
    /// from this.
    pub description: String,
}

/// Build the master list from Pro records, in the order
/// given (the store's order: built-ins, then user Pros).
/// Only the four identity fields are copied; everything
/// else on the record stays off the roster by
/// construction.
pub fn roster_of(pals: &[Pal]) -> Vec<RosterEntry> {
    pals.iter()
        .map(|pal| RosterEntry {
            id: pal.id.clone(),
            name: pal.name.clone(),
            avatar: pal.avatar.clone(),
            description: pal.description.clone(),
        })
        .collect()
}

/// One roster entry in its wire shape: exactly the keys
/// `id`, `name`, `avatar`, and `description`, nothing
/// else. The pull-in module and the shell read this
/// shape; a test pins the key set so a future field
/// cannot slip soul data onto the wire unnoticed.
pub fn entry_json(entry: &RosterEntry) -> Value {
    json!({
        "id": entry.id,
        "name": entry.name,
        "avatar": entry.avatar,
        "description": entry.description,
    })
}

/// The whole roster in its wire shape: `{"roster": [...]}`.
pub fn roster_json(roster: &[RosterEntry]) -> String {
    json!({
        "roster": roster.iter().map(entry_json).collect::<Vec<_>>(),
    })
    .to_string()
}

/// The roster as a prompt block for the Pro named by
/// `viewer_id`, or an empty string when the roster is
/// empty. The block names every Pro on the phone with its
/// specialty (the description), marks the viewer's own
/// row, and states the two rules that ride with the list:
/// the roster is awareness, not a channel, and the road
/// to an outsider is a pull-in request. No soul data of
/// any Pro, the viewer's included, appears here: the
/// viewer's own soul rides its own prompt block, built by
/// `crate::prompt_block`, not this one.
pub fn roster_prompt_block(roster: &[RosterEntry], viewer_id: &str) -> String {
    if roster.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("\n\n# Pros on this phone\n");
    out.push_str(
        "Every Pro that exists is listed here by name and what it is for. \
         This list is how you know who exists; it is not a way to talk to \
         anyone outside your own crew. To bring an outside Pro into your \
         crew, ask for a pull-in naming that Pro and the reason.\n",
    );
    for entry in roster {
        out.push_str("- ");
        out.push_str(&entry.name);
        if entry.id == viewer_id {
            out.push_str(" (you)");
        }
        if !entry.description.trim().is_empty() {
            out.push_str(": ");
            out.push_str(&entry.description);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn pal(id: &str, name: &str, description: &str) -> Pal {
        let mut p = Pal {
            id: id.to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            ..Pal::default()
        };
        // Soul data a roster must never carry. Distinctive
        // markers so a leak is visible in the assertions.
        p.system_prompt = "SOUL_INSTRUCTIONS_MARKER".to_owned();
        p.persona = "SOUL_PERSONA_MARKER".to_owned();
        p.examples = "SOUL_EXAMPLES_MARKER".to_owned();
        p.thinking_habits = "SOUL_HABITS_MARKER".to_owned();
        p.provider_id = "SOUL_PROVIDER_MARKER".to_owned();
        p.model_id = "SOUL_MODEL_MARKER".to_owned();
        p.knowledge.push(crate::knowledge::KnowledgeFile {
            id: "k1".to_owned(),
            name: "Notes".to_owned(),
            text: "SOUL_KNOWLEDGE_MARKER".to_owned(),
        });
        p.skills.push(crate::knowledge::SkillSnapshot {
            name: "SOUL_SKILL_MARKER".to_owned(),
            content: "SOUL_SKILL_BODY_MARKER".to_owned(),
        });
        p
    }

    fn roster() -> Vec<RosterEntry> {
        roster_of(&[
            pal("rusty", "Rusty", "Reviews Rust code."),
            pal("penny", "Penny", "Writes marketing copy."),
            pal("sarge", "Sarge", ""),
        ])
    }

    #[test]
    fn roster_carries_identity_basics_in_order() {
        let r = roster();
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].id, "rusty");
        assert_eq!(r[0].name, "Rusty");
        assert_eq!(r[0].avatar, "spark");
        assert_eq!(r[0].description, "Reviews Rust code.");
        assert_eq!(r[2].id, "sarge");
        assert_eq!(r[2].description, "");
    }

    #[test]
    fn roster_json_has_exactly_the_four_identity_keys() {
        let text = roster_json(&roster());
        let parsed: Value = serde_json::from_str(&text).expect("roster parses");
        let rows = parsed["roster"].as_array().expect("roster array");
        assert_eq!(rows.len(), 3);
        let want: BTreeSet<&str> = ["avatar", "description", "id", "name"]
            .into_iter()
            .collect();
        for row in rows {
            let keys: BTreeSet<&str> = row
                .as_object()
                .expect("row object")
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(keys, want, "row keys drifted: {row}");
        }
        assert_eq!(rows[1]["name"], json!("Penny"));
        assert_eq!(rows[1]["description"], json!("Writes marketing copy."));
    }

    #[test]
    fn no_soul_data_reaches_the_roster_json_or_block() {
        let r = roster();
        let json_text = roster_json(&r);
        let block = roster_prompt_block(&r, "rusty");
        for marker in [
            "SOUL_INSTRUCTIONS_MARKER",
            "SOUL_PERSONA_MARKER",
            "SOUL_EXAMPLES_MARKER",
            "SOUL_HABITS_MARKER",
            "SOUL_PROVIDER_MARKER",
            "SOUL_MODEL_MARKER",
            "SOUL_KNOWLEDGE_MARKER",
            "SOUL_SKILL_MARKER",
            "SOUL_SKILL_BODY_MARKER",
        ] {
            assert!(!json_text.contains(marker), "json leaked {marker}");
            assert!(!block.contains(marker), "block leaked {marker}");
        }
    }

    #[test]
    fn prompt_block_names_everyone_and_marks_the_viewer() {
        let block = roster_prompt_block(&roster(), "penny");
        assert!(block.contains("# Pros on this phone"), "{block}");
        assert!(block.contains("- Rusty: Reviews Rust code."), "{block}");
        assert!(
            block.contains("- Penny (you): Writes marketing copy."),
            "{block}"
        );
        // A Pro with no description lists by name alone.
        assert!(block.contains("- Sarge\n"), "{block}");
        // The two rules ride with the list.
        assert!(block.contains("not a way to talk to"), "{block}");
        assert!(block.contains("pull-in"), "{block}");
    }

    #[test]
    fn empty_roster_builds_no_block() {
        assert_eq!(roster_prompt_block(&[], "anyone"), "");
        assert_eq!(roster_json(&[]), "{\"roster\":[]}");
    }
}

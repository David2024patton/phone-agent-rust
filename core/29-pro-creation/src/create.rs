//! The creation gates and the settle rule.
//!
//! Every proposal passes, in order: the forced Examples
//! check (the skill's road only, and this module is the
//! skill's road), the settings caps from core/01-config,
//! and Pal::validate in core/15-pals, which enforces the
//! same caps plus the record's whole shape. A refusal
//! writes nothing.
//!
//! The settle rule (addendum two): David's own word
//! creates in either mode. Otherwise pro_creation_mode
//! decides: "ask" (the default, and the reading of any
//! unknown value) holds the proposal as a prefilled editor
//! draft; "auto" creates at once and the creation note
//! carries the basis.
//!
//! The write itself goes through the Pal store: the
//! existing user Pros and the active id are loaded, the
//! new record is appended, and pa_pals::save persists the
//! set. No existing record is edited, replaced, or
//! deleted by this road, and no crew record is touched.

use std::collections::HashSet;
use std::path::Path;

use serde_json::json;

use pa_config::Settings;
use pa_pals::Pal;

use crate::proposal::Proposal;
use crate::{EVENT_CREATED, EVENT_HELD, EVENT_REFUSED, EVENT_UNRESEARCHED};

/// How one proposal settles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    /// Held as a prefilled editor draft for David's tap.
    Held,
    /// Created at once through the Pal store.
    CreateNow,
}

/// Settle one proposal under the settings.
pub fn settle(settings: &Settings, david_word: bool) -> Settle {
    if david_word {
        return Settle::CreateNow;
    }
    if settings.pro_creation_mode == "auto" {
        Settle::CreateNow
    } else {
        Settle::Held
    }
}

/// The result of running one proposal through `create`.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// Ask mode: nothing was written. The proposal JSON is
    /// the prefilled editor draft; saving it in the editor
    /// is what creates the Pro.
    Held {
        /// The proposal JSON for the shell.
        proposal_json: String,
        /// Plain words notes for the diag channel.
        notes: Vec<String>,
    },
    /// The Pro was written through the Pal store.
    Created {
        /// The created Pro.
        pal: Pal,
        /// The creation note: name, strictness, and basis.
        note: String,
        /// Plain words notes for the diag channel.
        notes: Vec<String>,
    },
    /// Refused, with the plain reason. Nothing was written.
    Refused {
        /// The plain refusal wording.
        reason: String,
        /// Plain words notes for the diag channel.
        notes: Vec<String>,
    },
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

/// The settings-cap check: the tighter reading of the
/// settings surface and the record. Returns the plain
/// refusal for the first cap the draft passes, if any.
fn settings_cap_refusal(pal: &Pal, settings: &Settings) -> Option<String> {
    let checks: [(&str, usize, u32); 6] = [
        (
            "name",
            char_count(&pal.name),
            settings.pro_creation_name_max_chars,
        ),
        (
            "description",
            char_count(&pal.description),
            settings.pro_creation_description_max_chars,
        ),
        (
            "persona",
            char_count(&pal.persona),
            settings.pro_creation_persona_max_chars,
        ),
        (
            "instructions",
            char_count(&pal.system_prompt),
            settings.pro_creation_instructions_max_chars,
        ),
        (
            "examples",
            char_count(&pal.examples),
            settings.pro_creation_examples_max_chars,
        ),
        (
            "thinking habits",
            char_count(&pal.thinking_habits),
            settings.pro_creation_thinking_habits_max_chars,
        ),
    ];
    for (field, count, cap) in checks {
        if count > cap as usize {
            return Some(format!(
                "pro creation: the draft's {field} is {count} characters, over the {cap} character limit, so nothing was written"
            ));
        }
    }
    if pal.starters.len() > settings.pro_creation_starters_max as usize {
        return Some(format!(
            "pro creation: the draft carries {} starters, over the {} starter limit, so nothing was written",
            pal.starters.len(),
            settings.pro_creation_starters_max
        ));
    }
    for starter in &pal.starters {
        if char_count(starter) > settings.pro_creation_starter_max_chars as usize {
            return Some(format!(
                "pro creation: one starter is {} characters, over the {} character limit, so nothing was written",
                char_count(starter),
                settings.pro_creation_starter_max_chars
            ));
        }
    }
    None
}

/// Run one proposal: gate it, settle it, and write it
/// through the Pal store when the settle says create.
/// `store_path` is the Pal store file (the shell roots it
/// at pals.json, the same file the editor writes).
pub fn create(store_path: &Path, proposal: &Proposal, settings: &Settings) -> Outcome {
    let mut notes: Vec<String> = Vec::new();
    if !proposal.basis.researched {
        notes.push(format!(
            "{EVENT_UNRESEARCHED}: proposal for {:?} is marked unresearched",
            proposal.pal.name
        ));
    }
    // The forcing rule first, so an empty Examples section
    // always gets its own plain wording.
    if proposal.pal.examples.trim().is_empty() {
        let reason = crate::EMPTY_EXAMPLES_REFUSAL.to_owned();
        notes.push(format!("{EVENT_REFUSED}: {reason}"));
        return Outcome::Refused { reason, notes };
    }
    if let Some(reason) = settings_cap_refusal(&proposal.pal, settings) {
        notes.push(format!("{EVENT_REFUSED}: {reason}"));
        return Outcome::Refused { reason, notes };
    }
    let loaded = pa_pals::load(store_path);
    let mut seen: HashSet<String> = HashSet::new();
    // Pal::validate refuses a duplicate id, which is what
    // keeps creation from ever overwriting an existing Pro:
    // every known id, built-in and user, is in the seen set.
    let state_text = pa_pals::state_json(store_path, 0).0;
    if let Ok(state) = serde_json::from_str::<serde_json::Value>(&state_text) {
        for key in ["builtins", "user"] {
            if let Some(list) = state.get(key).and_then(|v| v.as_array()) {
                for item in list {
                    if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                        seen.insert(id.to_owned());
                    }
                }
            }
        }
    }
    if let Some(reason) = proposal.pal.validate(&seen) {
        notes.push(format!("{EVENT_REFUSED}: {reason}"));
        return Outcome::Refused { reason, notes };
    }
    match settle(settings, proposal.david_word) {
        Settle::Held => {
            notes.push(format!(
                "{EVENT_HELD}: proposal for {:?} held as a prefilled editor draft under pro_creation_mode=ask",
                proposal.pal.name
            ));
            Outcome::Held {
                proposal_json: proposal.to_json().to_string(),
                notes,
            }
        }
        Settle::CreateNow => {
            let mut user: Vec<Pal> = loaded.user.clone();
            user.push(proposal.pal.clone());
            let body = json!({
                "user": user.iter().map(|p| p.to_json(None)).collect::<Vec<_>>(),
                "activeId": loaded.active_id,
            })
            .to_string();
            let (ok, mut save_notes) = pa_pals::save(store_path, &body);
            notes.append(&mut save_notes);
            if !ok {
                let reason =
                    "pro creation: the Pal store could not be written, so nothing was written"
                        .to_owned();
                notes.push(format!("{EVENT_REFUSED}: {reason}"));
                return Outcome::Refused { reason, notes };
            }
            let note = format!(
                "Created Pro {:?} at strictness {}. {}",
                proposal.pal.name, proposal.pal.strictness, proposal.basis.note
            );
            notes.push(format!(
                "{EVENT_CREATED}: Pro {:?} created at strictness {}",
                proposal.pal.name, proposal.pal.strictness
            ));
            Outcome::Created {
                pal: proposal.pal.clone(),
                note,
                notes,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basis::ResearchBasis;
    use crate::proposal::Proposal;

    fn temp_store(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pa-pro-creation-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("pals.json")
    }

    fn draft(examples: &str) -> Proposal {
        let mut pal = Pal::default();
        pal.id = "u-rust-reviewer".to_owned();
        pal.name = "Rust Reviewer".to_owned();
        pal.description = "Reviews Rust code for ownership and error handling.".to_owned();
        pal.system_prompt = "Review Rust code. Name the borrow problem plainly.".to_owned();
        pal.persona = "Direct and precise.".to_owned();
        pal.examples = examples.to_owned();
        pal.thinking_habits = "Check ownership first. Distrust unwrap.".to_owned();
        pal.strictness = 2;
        pal.starters = vec!["Review this function".to_owned()];
        Proposal {
            pal,
            basis: ResearchBasis {
                researched: true,
                note: "Researched: ownership first.".to_owned(),
            },
            creator_id: "coder".to_owned(),
            david_word: false,
            wanted_crew: String::new(),
        }
    }

    #[test]
    fn defaults_settle_ask_and_david_word_creates() {
        let s = Settings::default();
        assert_eq!(s.pro_creation_mode, "ask");
        assert_eq!(settle(&s, false), Settle::Held);
        assert_eq!(settle(&s, true), Settle::CreateNow);
        let mut auto = Settings::default();
        auto.pro_creation_mode = "auto".to_owned();
        assert_eq!(settle(&auto, false), Settle::CreateNow);
        let mut odd = Settings::default();
        odd.pro_creation_mode = "later".to_owned();
        assert_eq!(settle(&odd, false), Settle::Held);
    }

    #[test]
    fn empty_examples_refused_with_nothing_written() {
        let path = temp_store("empty-examples");
        let outcome = create(&path, &draft("  "), &Settings::default());
        match outcome {
            Outcome::Refused { reason, .. } => {
                assert_eq!(reason, crate::EMPTY_EXAMPLES_REFUSAL);
            }
            other => panic!("expected refusal, got {other:?}"),
        }
        assert!(pa_pals::load(&path).user.is_empty());
    }

    #[test]
    fn over_cap_draft_refused_by_validate_with_nothing_written() {
        let path = temp_store("over-cap");
        let mut proposal = draft("Example: a worked review.");
        proposal.pal.name = "x".repeat(61);
        // The settings cap and Pal::validate agree at 60;
        // either road refuses, and nothing is written.
        let mut auto = Settings::default();
        auto.pro_creation_mode = "auto".to_owned();
        match create(&path, &proposal, &auto) {
            Outcome::Refused { .. } => {}
            other => panic!("expected refusal, got {other:?}"),
        }
        assert!(pa_pals::load(&path).user.is_empty());
    }

    #[test]
    fn ask_mode_holds_a_prefilled_draft_and_writes_nothing() {
        let path = temp_store("ask-holds");
        match create(
            &path,
            &draft("Example: a worked review."),
            &Settings::default(),
        ) {
            Outcome::Held { proposal_json, .. } => {
                let value: serde_json::Value =
                    serde_json::from_str(&proposal_json).expect("proposal json");
                assert_eq!(value["pal"]["name"], "Rust Reviewer");
                assert_eq!(value["pal"]["examples"], "Example: a worked review.");
                assert_eq!(value["strictness"], 2);
                assert_eq!(value["researched"], true);
            }
            other => panic!("expected held, got {other:?}"),
        }
        assert!(pa_pals::load(&path).user.is_empty());
    }

    #[test]
    fn auto_mode_creates_through_the_store_at_proposal_strictness() {
        let path = temp_store("auto-creates");
        let mut auto = Settings::default();
        auto.pro_creation_mode = "auto".to_owned();
        match create(&path, &draft("Example: a worked review."), &auto) {
            Outcome::Created { pal, note, .. } => {
                assert_eq!(pal.strictness, 2);
                assert!(note.contains("strictness 2"));
                assert!(note.contains("Researched:"));
            }
            other => panic!("expected created, got {other:?}"),
        }
        let loaded = pa_pals::load(&path);
        assert_eq!(loaded.user.len(), 1);
        assert_eq!(loaded.user[0].name, "Rust Reviewer");
        assert_eq!(loaded.user[0].strictness, 2);
    }

    #[test]
    fn creation_never_overwrites_an_existing_pro() {
        let path = temp_store("no-overwrite");
        let mut auto = Settings::default();
        auto.pro_creation_mode = "auto".to_owned();
        let first = create(&path, &draft("Example: one."), &auto);
        assert!(matches!(first, Outcome::Created { .. }));
        let mut second = draft("Example: two.");
        second.pal.name = "Impostor".to_owned();
        match create(&path, &second, &auto) {
            Outcome::Refused { .. } => {}
            other => panic!("expected refusal, got {other:?}"),
        }
        let loaded = pa_pals::load(&path);
        assert_eq!(loaded.user.len(), 1);
        assert_eq!(loaded.user[0].name, "Rust Reviewer");
    }

    #[test]
    fn david_word_creates_even_in_ask_mode() {
        let path = temp_store("david-word");
        let mut proposal = draft("Example: a worked review.");
        proposal.david_word = true;
        match create(&path, &proposal, &Settings::default()) {
            Outcome::Created { .. } => {}
            other => panic!("expected created, got {other:?}"),
        }
        assert_eq!(pa_pals::load(&path).user.len(), 1);
    }
}

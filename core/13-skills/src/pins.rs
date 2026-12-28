//! Owner approval pins for user and project playbooks.
//!
//! A non-built-in playbook is trusted only when the hash of
//! its exact current text matches the pin the owner
//! approved. Pins are keyed by name plus source (David's
//! settled ruling, 2026-12-22): a project copy and a user
//! copy of one name are approved separately, so a skill
//! carried in by a workspace can never inherit the approval
//! given to a same-named user skill. The pins live in one
//! small JSON file: {"version":2,"approved":{...}} with
//! keys "user:<name>" and "project:<name>". A version 1
//! file (name-only keys) still loads: its keys were all
//! written for user skills, so they read as user pins.
//! Every failure here is quiet and plain: a store that
//! cannot be read is an empty store, and a save that fails
//! returns false. Nothing panics.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{Skill, Source};

/// Where one skill stands with the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinState {
    /// Ships with the app; no pin needed.
    BuiltIn,
    /// The pin matches the current text exactly.
    Approved,
    /// No pin on record; the owner has not approved it yet.
    NeedsApproval,
    /// A pin exists but the text changed since approval.
    Changed,
}

#[derive(Serialize, Deserialize)]
struct PinFile {
    version: u32,
    #[serde(default)]
    approved: BTreeMap<String, String>,
}

/// The pin key for one skill: source word, a colon, the
/// name. Built-ins never get a key; they need no pin.
fn pin_key(source: Source, name: &str) -> String {
    format!("{}:{}", source.as_str(), name)
}

/// The pin store: a file path plus the pins in memory.
pub struct PinStore {
    path: PathBuf,
    map: BTreeMap<String, String>,
}

impl PinStore {
    /// Load the pins from `path`. A missing or unreadable
    /// file is an empty store, not an error. Version 1
    /// name-only keys are read as user pins.
    pub fn load(path: &Path) -> PinStore {
        let map = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<PinFile>(&text).ok())
            .map(|file| {
                if file.version >= 2 {
                    file.approved
                } else {
                    file.approved
                        .into_iter()
                        .map(|(name, hash)| {
                            if name.contains(':') {
                                (name, hash)
                            } else {
                                (pin_key(Source::User, &name), hash)
                            }
                        })
                        .collect()
                }
            })
            .unwrap_or_default();
        PinStore {
            path: path.to_path_buf(),
            map,
        }
    }

    /// Where this skill stands with the owner.
    pub fn state(&self, skill: &Skill) -> PinState {
        if skill.source == Source::BuiltIn {
            return PinState::BuiltIn;
        }
        match self.map.get(&pin_key(skill.source, &skill.name)) {
            None => PinState::NeedsApproval,
            Some(pin) if *pin == skill.hash => PinState::Approved,
            Some(_) => PinState::Changed,
        }
    }

    /// Record the owner's approval of the skill's current
    /// text and save. Returns false when the save fails.
    pub fn approve(&mut self, skill: &Skill) -> bool {
        if skill.source == Source::BuiltIn {
            return true;
        }
        self.map
            .insert(pin_key(skill.source, &skill.name), skill.hash.clone());
        self.save()
    }

    /// Drop one skill's pin (its own source's pin) and
    /// save. Returns false when the save fails.
    pub fn forget(&mut self, skill: &Skill) -> bool {
        self.forget_key(skill.source, &skill.name)
    }

    /// Drop one pin by its source and name, for callers
    /// holding a name rather than the skill: the delete
    /// road drops the user pin for a name whose winning
    /// skill may come from another source. Returns false
    /// when the save fails.
    pub fn forget_key(&mut self, source: Source, name: &str) -> bool {
        self.map.remove(&pin_key(source, name));
        self.save()
    }

    fn save(&self) -> bool {
        let file = PinFile {
            version: 2,
            approved: self.map.clone(),
        };
        let text = match serde_json::to_string_pretty(&file) {
            Ok(text) => text,
            Err(_) => return false,
        };
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() && std::fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        std::fs::write(&self.path, text).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::parse_skill;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_pins(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "pa-skills-pins-{}-{tag}-{n}.json",
            std::process::id()
        ))
    }

    fn make_skill(source: Source, body: &str) -> Skill {
        let text = format!("---\nname: my-skill\ndescription: Mine\n---\n{body}\n");
        parse_skill(&text, source, "my-skill", 2000).unwrap()
    }

    #[test]
    fn pin_lifecycle_approve_change_forget() {
        let path = temp_pins("life");
        let skill = make_skill(Source::User, "version one");
        let mut store = PinStore::load(&path);
        assert_eq!(store.state(&skill), PinState::NeedsApproval);

        assert!(store.approve(&skill));
        assert_eq!(store.state(&skill), PinState::Approved);

        let edited = make_skill(Source::User, "version two");
        assert_eq!(store.state(&edited), PinState::Changed);

        assert!(store.forget(&skill));
        assert_eq!(store.state(&skill), PinState::NeedsApproval);

        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn pins_are_keyed_by_name_plus_source() {
        let path = temp_pins("keyed");
        let user_copy = make_skill(Source::User, "same body");
        let project_copy = make_skill(Source::Project, "same body");
        assert_eq!(user_copy.hash, project_copy.hash);
        let mut store = PinStore::load(&path);
        assert!(store.approve(&user_copy));
        assert_eq!(store.state(&user_copy), PinState::Approved);
        // The project copy of the same name and text has no
        // pin of its own: it cannot inherit the user's.
        assert_eq!(store.state(&project_copy), PinState::NeedsApproval);
        assert!(store.approve(&project_copy));
        assert_eq!(store.state(&project_copy), PinState::Approved);
        // Forgetting the user pin leaves the project pin.
        assert!(store.forget(&user_copy));
        assert_eq!(store.state(&user_copy), PinState::NeedsApproval);
        assert_eq!(store.state(&project_copy), PinState::Approved);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn pins_survive_a_save_load_round_trip() {
        let path = temp_pins("round");
        let skill = make_skill(Source::User, "round trip body");
        let mut store = PinStore::load(&path);
        assert!(store.approve(&skill));
        drop(store);

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\": 2"), "{text}");
        assert!(text.contains("\"user:my-skill\""), "{text}");
        assert!(text.contains(&skill.hash), "{text}");

        let reloaded = PinStore::load(&path);
        assert_eq!(reloaded.state(&skill), PinState::Approved);

        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn version_one_files_read_as_user_pins() {
        let path = temp_pins("v1");
        let skill = make_skill(Source::User, "legacy body");
        let legacy = format!(
            "{{\"version\":1,\"approved\":{{\"my-skill\":\"{}\"}}}}",
            skill.hash
        );
        std::fs::write(&path, legacy).unwrap();
        let store = PinStore::load(&path);
        assert_eq!(store.state(&skill), PinState::Approved);
        // The same pin does not cover a project copy.
        let project_copy = make_skill(Source::Project, "legacy body");
        assert_eq!(store.state(&project_copy), PinState::NeedsApproval);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn builtins_need_no_pin() {
        let path = temp_pins("builtin");
        let skill = make_skill(Source::BuiltIn, "body");
        let store = PinStore::load(&path);
        assert_eq!(store.state(&skill), PinState::BuiltIn);
    }

    #[test]
    fn unreadable_file_is_an_empty_store() {
        let path = temp_pins("garbage");
        std::fs::write(&path, "this is not json").unwrap();
        let store = PinStore::load(&path);
        let skill = make_skill(Source::User, "anything");
        assert_eq!(store.state(&skill), PinState::NeedsApproval);
        std::fs::remove_file(&path).unwrap();
    }
}

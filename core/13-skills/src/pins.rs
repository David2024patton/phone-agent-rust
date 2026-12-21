//! Owner approval pins for user playbooks.
//!
//! A user playbook is trusted only when the hash of its exact
//! current text matches the pin the owner approved. The pins
//! live in one small JSON file: {"version":1,"approved":{...}}.
//! Every failure here is quiet and plain: a store that cannot
//! be read is an empty store, and a save that fails returns
//! false. Nothing panics.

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

/// The pin store: a file path plus the pins in memory.
pub struct PinStore {
    path: PathBuf,
    map: BTreeMap<String, String>,
}

impl PinStore {
    /// Load the pins from `path`. A missing or unreadable file
    /// is an empty store, not an error.
    pub fn load(path: &Path) -> PinStore {
        let map = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<PinFile>(&text).ok())
            .map(|file| file.approved)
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
        match self.map.get(&skill.name) {
            None => PinState::NeedsApproval,
            Some(pin) if *pin == skill.hash => PinState::Approved,
            Some(_) => PinState::Changed,
        }
    }

    /// Record the owner's approval of the skill's current
    /// text and save. Returns false when the save fails.
    pub fn approve(&mut self, skill: &Skill) -> bool {
        self.map.insert(skill.name.clone(), skill.hash.clone());
        self.save()
    }

    /// Drop a skill's pin and save. Returns false when the
    /// save fails.
    pub fn forget(&mut self, name: &str) -> bool {
        self.map.remove(name);
        self.save()
    }

    fn save(&self) -> bool {
        let file = PinFile {
            version: 1,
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

    fn user_skill(body: &str) -> Skill {
        let text = format!("---\nname: my-skill\ndescription: Mine\n---\n{body}\n");
        parse_skill(&text, Source::User, "my-skill", 2000).unwrap()
    }

    #[test]
    fn pin_lifecycle_approve_change_forget() {
        let path = temp_pins("life");
        let skill = user_skill("version one");
        let mut store = PinStore::load(&path);
        assert_eq!(store.state(&skill), PinState::NeedsApproval);

        assert!(store.approve(&skill));
        assert_eq!(store.state(&skill), PinState::Approved);

        let edited = user_skill("version two");
        assert_eq!(store.state(&edited), PinState::Changed);

        assert!(store.forget("my-skill"));
        assert_eq!(store.state(&skill), PinState::NeedsApproval);

        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn pins_survive_a_save_load_round_trip() {
        let path = temp_pins("round");
        let skill = user_skill("round trip body");
        let mut store = PinStore::load(&path);
        assert!(store.approve(&skill));
        drop(store);

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\": 1"), "{text}");
        assert!(text.contains(&skill.hash), "{text}");

        let reloaded = PinStore::load(&path);
        assert_eq!(reloaded.state(&skill), PinState::Approved);

        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn builtins_need_no_pin() {
        let path = temp_pins("builtin");
        let text = "---\nname: my-skill\ndescription: Mine\n---\nbody\n";
        let skill = parse_skill(text, Source::BuiltIn, "my-skill", 2000).unwrap();
        let store = PinStore::load(&path);
        assert_eq!(store.state(&skill), PinState::BuiltIn);
    }

    #[test]
    fn unreadable_file_is_an_empty_store() {
        let path = temp_pins("garbage");
        std::fs::write(&path, "this is not json").unwrap();
        let store = PinStore::load(&path);
        let skill = user_skill("anything");
        assert_eq!(store.state(&skill), PinState::NeedsApproval);
        std::fs::remove_file(&path).unwrap();
    }
}

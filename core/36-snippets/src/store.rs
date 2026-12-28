//! The snippets store: one small JSON file holding
//! every snippet, the way our other small stores
//! persist (the brief store in core/29-brief is the
//! shape). This store is its own: snippets do not
//! ride the skills store or any other store.
//!
//! The store takes its file path from the caller,
//! like every store in the core. A missing file is a
//! fresh store. A corrupt file reads as a fresh store
//! with a note on the log callback, never a panic.
//! Writes go to a temp file and rename over the
//! store. List order is name ascending, the
//! original's DAO order. A name is the slash command,
//! so the store treats it as an identity: creating or
//! renaming onto a name another snippet already holds
//! (in any letter case) is refused, where the
//! original enforced the same identity at backup
//! merge time.
//!
//! Nothing here logs a snippet's name or body: the
//! log callback carries store health only (a file
//! that did not parse, a write that failed), never
//! content.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::SnippetConfig;
use crate::model::Snippet;
use crate::validate::normalize;

/// The stored state: every snippet, in save order.
/// Reads sort by name at the list seam.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetStore {
    /// Every snippet in the store.
    #[serde(default)]
    pub snippets: Vec<Snippet>,
}

impl SnippetStore {
    /// Every snippet, sorted by name ascending with
    /// the letter case folded, the original's DAO
    /// order made deterministic.
    pub fn list(&self) -> Vec<Snippet> {
        let mut rows = self.snippets.clone();
        rows.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
        });
        rows
    }

    /// The snippet holding `id`, if any.
    pub fn get(&self, id: &str) -> Option<&Snippet> {
        self.snippets.iter().find(|snippet| snippet.id == id)
    }

    /// Create a snippet with a caller-assigned id
    /// (the shell's id source, the original used a
    /// random UUID). Validation runs first; a name
    /// another snippet holds is refused.
    pub fn create(
        &mut self,
        id: String,
        name: &str,
        body: &str,
        config: &SnippetConfig,
    ) -> Result<Snippet, String> {
        if id.trim().is_empty() {
            return Err("The snippet could not be saved: it has no id.".to_owned());
        }
        let clean = normalize(name, body, config)?;
        self.check_name_free(&clean.name, None)?;
        let snippet = Snippet {
            id,
            name: clean.name,
            body: clean.body,
        };
        self.snippets.push(snippet.clone());
        Ok(snippet)
    }

    /// Edit the snippet holding `id`: a new name and
    /// body, validated the same way as a create. The
    /// original has no edit path (its shape is delete
    /// and re-add); ours carries the edit because the
    /// management surface needs it, recorded in the
    /// release DRIFT.
    pub fn update(
        &mut self,
        id: &str,
        name: &str,
        body: &str,
        config: &SnippetConfig,
    ) -> Result<Snippet, String> {
        let clean = normalize(name, body, config)?;
        self.check_name_free(&clean.name, Some(id))?;
        let Some(snippet) = self.snippets.iter_mut().find(|snippet| snippet.id == id) else {
            return Err("That snippet is no longer in the store.".to_owned());
        };
        snippet.name = clean.name;
        snippet.body = clean.body;
        Ok(snippet.clone())
    }

    /// Delete the snippet holding `id`. Returns false
    /// when no snippet holds it.
    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.snippets.len();
        self.snippets.retain(|snippet| snippet.id != id);
        self.snippets.len() != before
    }

    /// Refuse a name another snippet already holds, in
    /// any letter case: the name is the slash command,
    /// so two holders would make invocation a coin
    /// flip decided by storage order.
    fn check_name_free(&self, name: &str, keep_id: Option<&str>) -> Result<(), String> {
        let wanted = name.to_lowercase();
        let taken = self.snippets.iter().any(|snippet| {
            snippet.name.to_lowercase() == wanted && Some(snippet.id.as_str()) != keep_id
        });
        if taken {
            Err(format!(
                "A snippet named /{name} already exists: rename this one, or edit the one you have."
            ))
        } else {
            Ok(())
        }
    }
}

/// Load the store from `path`. A missing or unreadable
/// file is a fresh store; a corrupt file is a fresh
/// store with a note on the log.
pub fn load_store(path: &Path, log: &dyn Fn(&str)) -> SnippetStore {
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<SnippetStore>(&text) {
            Ok(store) => store,
            Err(e) => {
                log(&format!(
                    "snippets store: the store file did not parse ({e}), treating it as empty"
                ));
                SnippetStore::default()
            }
        },
        Err(_) => SnippetStore::default(),
    }
}

/// Save the store to `path`, through a temp file
/// renamed over it. Returns false with a note on the
/// log when the write fails; the in-memory state is
/// the caller's to keep either way.
pub fn save_store(path: &Path, store: &SnippetStore, log: &dyn Fn(&str)) -> bool {
    let text = match serde_json::to_string(store) {
        Ok(text) => text,
        Err(e) => {
            log(&format!(
                "snippets store: the store did not serialize ({e})"
            ));
            return false;
        }
    };
    let tmp: PathBuf = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, text) {
        log(&format!("snippets store: the temp write failed ({e})"));
        return false;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        log(&format!(
            "snippets store: the rename over the store failed ({e})"
        ));
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> SnippetConfig {
        SnippetConfig::default()
    }

    fn seeded() -> SnippetStore {
        let mut store = SnippetStore::default();
        store
            .create("2".to_owned(), "zebra", "Z body", &config())
            .unwrap();
        store
            .create("1".to_owned(), "Apple", "A body", &config())
            .unwrap();
        store
    }

    #[test]
    fn list_is_name_ascending_case_folded() {
        let names: Vec<String> = seeded().list().iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, vec!["Apple".to_owned(), "zebra".to_owned()]);
    }

    #[test]
    fn create_validates_and_trims() {
        let mut store = SnippetStore::default();
        let made = store
            .create("9".to_owned(), "  hi ", "  Body ", &config())
            .unwrap();
        assert_eq!(made.name, "hi");
        assert_eq!(made.body, "Body");
        assert!(store
            .create("10".to_owned(), "", "Body", &config())
            .is_err());
    }

    #[test]
    fn duplicate_name_is_refused_in_any_case() {
        let mut store = seeded();
        assert!(store
            .create("3".to_owned(), "ZEBRA", "Other body", &config())
            .is_err());
    }

    #[test]
    fn update_edits_and_may_keep_its_name() {
        let mut store = seeded();
        let edited = store.update("2", "zebra", "New body", &config()).unwrap();
        assert_eq!(edited.body, "New body");
        assert!(store.update("2", "apple", "Body", &config()).is_err());
        assert!(store.update("missing", "name", "Body", &config()).is_err());
    }

    #[test]
    fn delete_removes_by_id() {
        let mut store = seeded();
        assert!(store.delete("1"));
        assert!(!store.delete("1"));
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn store_round_trips_through_a_file() {
        let dir = std::env::temp_dir().join(format!("pa-snippets-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("snippets.json");
        let store = seeded();
        let log = |_: &str| {};
        assert!(save_store(&path, &store, &log));
        let back = load_store(&path, &log);
        assert_eq!(back, store);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn corrupt_file_reads_as_fresh() {
        let dir = std::env::temp_dir().join(format!("pa-snippets-corrupt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("snippets.json");
        std::fs::write(&path, "{not json").unwrap();
        let noted = std::cell::Cell::new(false);
        let store = load_store(&path, &|line| {
            if line.contains("did not parse") {
                noted.set(true);
            }
        });
        assert!(store.snippets.is_empty());
        assert!(noted.get());
        std::fs::remove_dir_all(&dir).ok();
    }
}

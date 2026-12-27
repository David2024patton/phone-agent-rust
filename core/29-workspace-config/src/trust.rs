//! The trust store: one approved fingerprint per
//! workspace path, in a small JSON file in the app
//! files directory (its name is a pa-config setting).
//!
//! The flow matches the original's intent: a document
//! takes effect only when its fingerprint equals the
//! stored approval for that workspace. First sight and
//! any later change both ask first. Approving stores
//! the fingerprint the user saw; the store never holds
//! document text, only digests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The approvals file shape.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrustStore {
    /// Workspace path (as a string) to approved
    /// fingerprint.
    #[serde(default)]
    pub approvals: BTreeMap<String, String>,
    /// The store file location, kept off the wire shape.
    #[serde(skip)]
    path: PathBuf,
}

impl TrustStore {
    /// Load the store at `path`. A missing or unreadable
    /// file is an empty store: nothing is trusted yet,
    /// which is the safe direction.
    pub fn load(path: &Path) -> Self {
        let mut store: TrustStore = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        store.path = path.to_path_buf();
        store
    }

    /// The approved fingerprint for one workspace, if
    /// any.
    pub fn approved(&self, workspace_key: &str) -> Option<&str> {
        self.approvals.get(workspace_key).map(String::as_str)
    }

    /// Record an approval and write the store back out.
    pub fn approve(&mut self, workspace_key: &str, fingerprint: &str) -> std::io::Result<()> {
        self.approvals
            .insert(workspace_key.to_owned(), fingerprint.to_owned());
        let text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_owned());
        std::fs::write(&self.path, text)
    }
}

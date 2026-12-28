//! The prepared change store for the GitHub write tools.
//!
//! `github_prepare_pull_request` does no network write. It
//! reads the current state of the files it would change,
//! works out an honest diff summary, and stores the whole
//! change set here under a prepare id. The later write
//! steps (`github_push_prepared`, then
//! `github_open_pull_request`) act on the stored entry by
//! id, and the stored entry never changes after prepare
//! time except for its state moving forward, so the id is
//! the binding between what was approved and what runs.
//!
//! The store is in memory for the life of one registry
//! instance, which means a prepared change does not
//! survive the app closing. That limit is stated in the
//! connector case doc (docs/connectors/github.md).

/// One file change inside a prepared change set: replace
/// the file at `path` with `content`, or delete it when
/// `delete` is true (and `content` is None).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileChange {
    /// The path inside the repository.
    pub path: String,
    /// The new file text for a create or update.
    pub content: Option<String>,
    /// True when this change deletes the file.
    pub delete: bool,
}

/// Where a prepared change stands.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PreparedState {
    /// Prepared locally. Nothing has been sent to GitHub.
    Prepared,
    /// The branch was pushed to GitHub.
    Pushed {
        /// The branch that was pushed.
        branch: String,
        /// The commit sha at the head of the branch after
        /// the push.
        head_sha: String,
    },
    /// The pull request was opened on GitHub.
    Opened {
        /// The pull request page URL.
        pr_url: String,
        /// The pull request number.
        pr_number: u64,
    },
}

impl PreparedState {
    /// A plain-words name for the state, for result text.
    pub fn plain_name(&self) -> &'static str {
        match self {
            PreparedState::Prepared => "prepared, not pushed yet",
            PreparedState::Pushed { .. } => "pushed",
            PreparedState::Opened { .. } => "opened as a pull request",
        }
    }
}

/// One prepared change set, stored at prepare time and
/// immutable afterwards apart from its `state`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PreparedChange {
    /// The prepare id, for example "prep-1". Assigned by
    /// the store when the change is inserted.
    pub id: String,
    /// The GitHub user or organization that owns the repo.
    pub owner: String,
    /// The repository name.
    pub repo: String,
    /// The branch the pull request will target.
    pub base: String,
    /// The branch the changes are pushed to.
    pub branch: String,
    /// The pull request title.
    pub title: String,
    /// The pull request body text.
    pub body: String,
    /// The commit message used for each file commit.
    pub commit_message: String,
    /// The file changes, in the order they are applied.
    pub changes: Vec<FileChange>,
    /// A fingerprint of the fields above, computed at
    /// prepare time. It is a binding aid inside this
    /// store, not a security hash: the real binding is
    /// that the entry cannot change once stored.
    pub change_set_hash: String,
    /// The honest diff summary worked out at prepare
    /// time, one line per file, in plain words.
    pub diff_summary: String,
    /// Where the change stands now.
    pub state: PreparedState,
}

impl PreparedChange {
    /// The plain-words summary of this prepared change:
    /// the text an approval prompt can show so the user
    /// sees what a push would do before approving it.
    pub fn summary_text(&self) -> String {
        let paths: Vec<&str> = self.changes.iter().map(|c| c.path.as_str()).collect();
        format!(
            "Push {} file change{} to branch {} in {}/{} (branched from {}): {}. Commit message: {}. Only with a second, separate approval, open a pull request titled \"{}\" against {}.",
            self.changes.len(),
            if self.changes.len() == 1 { "" } else { "s" },
            self.branch,
            self.owner,
            self.repo,
            self.base,
            paths.join(", "),
            self.commit_message,
            self.title,
            self.base,
        )
    }
}

/// The in-memory store of prepared changes for one
/// registry instance. Ids are sequential per instance:
/// "prep-1", "prep-2", and so on.
#[derive(Debug, Default)]
pub struct PreparedStore {
    next_number: u32,
    entries: Vec<PreparedChange>,
}

impl PreparedStore {
    /// An empty store.
    pub fn new() -> Self {
        PreparedStore {
            next_number: 0,
            entries: Vec::new(),
        }
    }

    /// Store a prepared change, assigning its id, and
    /// return the id. The change is stored exactly as
    /// given; nothing about it can be edited afterwards
    /// except its state.
    pub fn insert(&mut self, mut change: PreparedChange) -> String {
        self.next_number += 1;
        change.id = format!("prep-{}", self.next_number);
        let id = change.id.clone();
        self.entries.push(change);
        id
    }

    /// Look up a prepared change by id.
    pub fn get(&self, id: &str) -> Option<&PreparedChange> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// Move a prepared change to the pushed state.
    /// Returns false when the id is unknown.
    pub fn mark_pushed(&mut self, id: &str, head_sha: String) -> bool {
        match self.entries.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => {
                let branch = entry.branch.clone();
                entry.state = PreparedState::Pushed { branch, head_sha };
                true
            }
            None => false,
        }
    }

    /// Move a prepared change to the opened state.
    /// Returns false when the id is unknown.
    pub fn mark_opened(&mut self, id: &str, pr_url: String, pr_number: u64) -> bool {
        match self.entries.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => {
                entry.state = PreparedState::Opened { pr_url, pr_number };
                true
            }
            None => false,
        }
    }
}

/// Fingerprint a change set at prepare time.
///
/// The hash is FNV-1a 64-bit over a length-prefixed
/// listing of every field, so two different change sets
/// do not collide by field boundaries running together.
/// It only has to be stable for the life of the store
/// and different when the change set differs; approval
/// fingerprints are pa-approvals' job, not this one's.
pub fn change_set_hash(change: &PreparedChange) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |text: &str| {
        for byte in text.len().to_string().as_bytes() {
            hash = fnv_step(hash, *byte);
        }
        hash = fnv_step(hash, 0);
        for byte in text.as_bytes() {
            hash = fnv_step(hash, *byte);
        }
        hash = fnv_step(hash, 0xff);
    };
    feed(&change.owner);
    feed(&change.repo);
    feed(&change.base);
    feed(&change.branch);
    feed(&change.title);
    feed(&change.body);
    feed(&change.commit_message);
    for file in &change.changes {
        feed(&file.path);
        feed(if file.delete { "delete" } else { "write" });
        feed(file.content.as_deref().unwrap_or(""));
    }
    format!("fnv1a64:{hash:016x}")
}

/// One FNV-1a step.
fn fnv_step(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(path: &str, content: &str) -> PreparedChange {
        PreparedChange {
            id: String::new(),
            owner: "octocat".to_string(),
            repo: "alpha".to_string(),
            base: "main".to_string(),
            branch: "fix-x".to_string(),
            title: "Fix x".to_string(),
            body: String::new(),
            commit_message: "fix x".to_string(),
            changes: vec![FileChange {
                path: path.to_string(),
                content: Some(content.to_string()),
                delete: false,
            }],
            change_set_hash: String::new(),
            diff_summary: String::new(),
            state: PreparedState::Prepared,
        }
    }

    #[test]
    fn ids_are_sequential_per_store() {
        let mut store = PreparedStore::new();
        assert_eq!(store.insert(change("a.txt", "a")), "prep-1");
        assert_eq!(store.insert(change("b.txt", "b")), "prep-2");
        assert_eq!(store.get("prep-1").expect("first").branch, "fix-x");
        assert!(store.get("prep-3").is_none());
    }

    #[test]
    fn hash_changes_with_the_change_set() {
        let one = change("a.txt", "a");
        let two = change("a.txt", "b");
        assert_ne!(change_set_hash(&one), change_set_hash(&two));
        assert_eq!(change_set_hash(&one), change_set_hash(&one));
    }

    #[test]
    fn state_moves_forward() {
        let mut store = PreparedStore::new();
        let id = store.insert(change("a.txt", "a"));
        assert!(store.mark_pushed(&id, "abc123".to_string()));
        match &store.get(&id).expect("stored").state {
            PreparedState::Pushed { branch, head_sha } => {
                assert_eq!(branch, "fix-x");
                assert_eq!(head_sha, "abc123");
            }
            other => panic!("unexpected state {other:?}"),
        }
        assert!(store.mark_opened(&id, "https://example.invalid/pr/1".to_string(), 1));
        assert!(!store.mark_pushed("prep-99", "x".to_string()));
    }
}

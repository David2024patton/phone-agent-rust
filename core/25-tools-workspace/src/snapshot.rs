//! The workspace snapshot: a bounded count of what is
//! in the workspace folder, taken so the app can state
//! the workspace state it already knows (how many files,
//! how much space, the top-level names) instead of
//! spending a model run rediscovering it.
//!
//! The walk is bounded by an entry budget: it visits at
//! most `max_entries` entries, files and folders
//! together, and marks the snapshot truncated when the
//! budget runs out before the walk finishes. Symlinked
//! folders are never followed, so the walk cannot leave
//! the workspace through a link. An entry that cannot be
//! read is skipped, never a panic.

use std::path::{Path, PathBuf};

/// The result of one snapshot walk over the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    /// Whether the workspace folder exists at all.
    pub exists: bool,
    /// Files counted in the whole tree, nested files
    /// included. Folders are not counted here.
    pub file_count: u64,
    /// Sum of the counted files' sizes, in bytes.
    pub total_bytes: u64,
    /// The top-level entry names, sorted, folders
    /// carrying a trailing "/", capped at the names cap
    /// the walk ran with.
    pub top_names: Vec<String>,
    /// Whether the walk stopped at its entry budget
    /// before it finished, so the counts are a floor,
    /// not the whole tree.
    pub truncated: bool,
    /// Whether the workspace holds more top-level
    /// entries than `top_names` shows, because the
    /// names cap cut the list.
    pub more_names: bool,
}

impl WorkspaceSnapshot {
    /// The snapshot of a folder that is not there:
    /// not existing, and every count at zero.
    fn missing() -> Self {
        Self {
            exists: false,
            file_count: 0,
            total_bytes: 0,
            top_names: Vec::new(),
            truncated: false,
            more_names: false,
        }
    }
}

/// One directory's entries as paths, sorted, or `None`
/// when the directory cannot be read.
fn read_sorted_entries(dir: &Path) -> Option<Vec<PathBuf>> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    paths.sort();
    Some(paths)
}

/// The top-level display name for one entry: the file
/// name, with a trailing "/" when the entry is a real
/// folder. A symlink is never a folder here, because
/// the walk does not follow it.
fn top_level_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let is_dir = std::fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_dir())
        .unwrap_or(false);
    if is_dir {
        format!("{name}/")
    } else {
        name
    }
}

/// Take a snapshot of the workspace rooted at `root`.
///
/// The walk visits at most `max_entries` entries in
/// total. Top-level names are collected from the root
/// listing, sorted, and capped at `names_cap`. A
/// missing folder returns the missing snapshot.
pub fn snapshot(root: &Path, max_entries: u32, names_cap: u32) -> WorkspaceSnapshot {
    let Some(top_entries) = read_sorted_entries(root) else {
        return WorkspaceSnapshot::missing();
    };
    let mut snap = WorkspaceSnapshot {
        exists: true,
        ..WorkspaceSnapshot::missing()
    };
    let mut names: Vec<String> = top_entries
        .iter()
        .map(|path| top_level_name(path))
        .collect();
    names.sort();
    snap.more_names = names.len() > names_cap as usize;
    names.truncate(names_cap as usize);
    snap.top_names = names;

    let mut visited: u32 = 0;
    let mut stack: Vec<PathBuf> = Vec::new();
    let mut dirs: Vec<PathBuf> = top_entries;
    // The stack holds folders still to descend into;
    // `dirs` is the entry list currently being worked
    // through, starting with the top level.
    loop {
        for entry in &dirs {
            if visited >= max_entries {
                snap.truncated = true;
                return snap;
            }
            visited += 1;
            let Ok(meta) = std::fs::symlink_metadata(entry) else {
                continue;
            };
            let kind = meta.file_type();
            if kind.is_dir() {
                stack.push(entry.clone());
            } else if kind.is_file() {
                snap.file_count += 1;
                snap.total_bytes += meta.len();
            }
            // A symlink is visited but never followed
            // and never counted as a file.
        }
        let Some(next) = stack.pop() else {
            return snap;
        };
        let Some(entries) = read_sorted_entries(&next) else {
            continue;
        };
        dirs = entries;
    }
}

/// The one-line plain-words statement of a snapshot,
/// the line the app states before a run.
///
/// Shapes: an empty workspace (no files counted,
/// including a missing folder) reads "Workspace: empty,
/// no files yet". Otherwise the line is "Workspace: N
/// file: names" for one file and "Workspace: N files:
/// names" for more, where a truncated walk puts a plus
/// sign on the count and a names list cut by the cap
/// ends with ", and more".
pub fn snapshot_line(snap: &WorkspaceSnapshot) -> String {
    if snap.file_count == 0 {
        return "Workspace: empty, no files yet".to_string();
    }
    let plus = if snap.truncated { "+" } else { "" };
    let noun = if snap.file_count == 1 {
        "file"
    } else {
        "files"
    };
    let mut line = format!(
        "Workspace: {}{} {}: {}",
        snap.file_count,
        plus,
        noun,
        snap.top_names.join(", ")
    );
    if snap.more_names {
        line.push_str(", and more");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempWorkspace;

    #[test]
    fn missing_folder_reports_not_existing_and_zeros() {
        let ws = TempWorkspace::new();
        std::fs::remove_dir_all(&ws.root).unwrap();
        let snap = snapshot(&ws.root, 5000, 8);
        assert!(!snap.exists);
        assert_eq!(snap.file_count, 0);
        assert_eq!(snap.total_bytes, 0);
        assert!(snap.top_names.is_empty());
        assert!(!snap.truncated);
        assert_eq!(snapshot_line(&snap), "Workspace: empty, no files yet");
    }

    #[test]
    fn empty_folder_exists_with_zero_counts() {
        let ws = TempWorkspace::new();
        let snap = snapshot(&ws.root, 5000, 8);
        assert!(snap.exists);
        assert_eq!(snap.file_count, 0);
        assert_eq!(snap.total_bytes, 0);
        assert!(snap.top_names.is_empty());
        assert!(!snap.truncated);
        assert_eq!(snapshot_line(&snap), "Workspace: empty, no files yet");
    }

    #[test]
    fn nested_files_count_and_names_stay_top_level() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "aa").unwrap();
        std::fs::write(ws.root.join("b.txt"), "b").unwrap();
        std::fs::create_dir_all(ws.root.join("sub")).unwrap();
        std::fs::write(ws.root.join("sub/c.txt"), "ccc").unwrap();
        let snap = snapshot(&ws.root, 5000, 8);
        assert!(snap.exists);
        assert_eq!(snap.file_count, 3);
        assert_eq!(snap.total_bytes, 6);
        assert_eq!(snap.top_names, ["a.txt", "b.txt", "sub/"]);
        assert!(!snap.truncated);
        assert!(!snap.more_names);
        assert_eq!(
            snapshot_line(&snap),
            "Workspace: 3 files: a.txt, b.txt, sub/"
        );
    }

    #[test]
    fn one_file_line_uses_the_singular() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("only.txt"), "x").unwrap();
        let snap = snapshot(&ws.root, 5000, 8);
        assert_eq!(snap.file_count, 1);
        assert_eq!(snapshot_line(&snap), "Workspace: 1 file: only.txt");
    }

    #[test]
    fn names_cap_is_honored_and_the_line_says_and_more() {
        let ws = TempWorkspace::new();
        for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"] {
            std::fs::write(ws.root.join(name), "x").unwrap();
        }
        let snap = snapshot(&ws.root, 5000, 3);
        assert_eq!(snap.file_count, 5);
        assert_eq!(snap.top_names, ["a.txt", "b.txt", "c.txt"]);
        assert!(snap.more_names);
        assert_eq!(
            snapshot_line(&snap),
            "Workspace: 5 files: a.txt, b.txt, c.txt, and more"
        );
    }

    #[test]
    fn entry_budget_marks_the_snapshot_truncated() {
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("a.txt"), "x").unwrap();
        std::fs::create_dir_all(ws.root.join("sub")).unwrap();
        for name in ["w.txt", "x.txt", "y.txt", "z.txt"] {
            std::fs::write(ws.root.join("sub").join(name), "x").unwrap();
        }
        // Six entries in total; a budget of two stops
        // the walk early with a partial count.
        let snap = snapshot(&ws.root, 2, 8);
        assert!(snap.truncated);
        assert!(snap.file_count < 5, "count was {}", snap.file_count);
        assert!(
            snapshot_line(&snap).contains("+ file"),
            "line was {}",
            snapshot_line(&snap)
        );
    }

    #[test]
    fn symlinked_folder_is_never_followed() {
        let ws = TempWorkspace::new();
        let outside = TempWorkspace::new();
        std::fs::write(outside.root.join("secret.txt"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside.root, ws.root.join("link")).unwrap();
        #[cfg(not(unix))]
        return;
        #[cfg(unix)]
        {
            let snap = snapshot(&ws.root, 5000, 8);
            assert_eq!(snap.file_count, 0);
            assert_eq!(snap.top_names, ["link"]);
        }
    }
}

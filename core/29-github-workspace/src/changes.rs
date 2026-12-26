//! The two git output parsers the flow depends on,
//! ported from the original's GitHubRepository.kt:
//! porcelain status (what changed) and numstat (what a
//! pull request would carry). Both read the `-z` forms,
//! so paths with spaces or newlines survive, and both
//! drop the app's private paths (`.harness` and `.git`
//! segments) exactly like the original.

/// One changed file from `git status --porcelain=v1 -z`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GitChange {
    /// The path inside the repository.
    pub path: String,
    /// The two-letter porcelain status, for example " M"
    /// or "??".
    pub status: String,
    /// The path a rename or copy came from, when the
    /// status carries one.
    pub original_path: Option<String>,
}

/// One file in a pull request comparison, from
/// `git diff --numstat -z`. A count is None for a binary
/// file, whose numstat counts are dashes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrFile {
    /// The path inside the repository.
    pub path: String,
    /// Lines added, or None for a binary file.
    pub additions: Option<i64>,
    /// Lines deleted, or None for a binary file.
    pub deletions: Option<i64>,
}

/// True when any path segment is app-private.
fn private_harness_path(path: &str) -> bool {
    path.split('/')
        .any(|part| part == ".harness" || part == ".git")
}

/// Parse `git status --porcelain=v1 -z` output. An entry
/// that does not carry the full status shape is an error,
/// never a guess: the original refuses an incomplete file
/// list rather than commit from one, and so does this.
pub fn parse_git_changes(output: &str) -> Result<Vec<GitChange>, String> {
    let parts: Vec<&str> = output.split('\0').collect();
    let mut result = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let entry = parts[i];
        i += 1;
        if entry.is_empty() {
            continue;
        }
        let chars: Vec<char> = entry.chars().collect();
        if chars.len() < 4 || chars[2] != ' ' {
            return Err(
                "Git returned an incomplete file list. Refresh before committing.".to_string(),
            );
        }
        let status: String = chars[..2].iter().collect();
        let path: String = chars[3..].iter().collect();
        let original = if status.contains('R') || status.contains('C') {
            if i >= parts.len() || parts[i].is_empty() {
                return Err(
                    "Git returned an incomplete rename. Refresh before committing.".to_string(),
                );
            }
            let from = parts[i].to_string();
            i += 1;
            Some(from)
        } else {
            None
        };
        let original_private = original.as_deref().is_some_and(private_harness_path);
        if !private_harness_path(&path) && !original_private {
            result.push(GitChange {
                path,
                status,
                original_path: original,
            });
        }
    }
    Ok(result)
}

/// Parse `git diff --numstat -z` output, capped at
/// `max_files` entries like the original: a rename entry
/// carries an empty path field followed by the old and
/// new paths as separate fields.
pub fn parse_numstat(output: &str, max_files: usize) -> Vec<PrFile> {
    let parts: Vec<&str> = output.split('\0').collect();
    let mut result = Vec::new();
    let mut i = 0;
    while i < parts.len() && result.len() < max_files {
        let entry = parts[i];
        i += 1;
        if entry.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = entry.trim_start_matches('\n').splitn(3, '\t').collect();
        if fields.len() < 3 {
            continue;
        }
        let path = if fields[2].is_empty() && i + 1 < parts.len() {
            let new_path = parts[i + 1].to_string();
            i += 2;
            new_path
        } else {
            fields[2].to_string()
        };
        if private_harness_path(&path) {
            continue;
        }
        result.push(PrFile {
            path,
            additions: fields[0].parse::<i64>().ok(),
            deletions: fields[1].parse::<i64>().ok(),
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_parses_statuses_and_renames() {
        let out = " M src/a.rs\0?? new.txt\0R  new name.rs\0old name.rs\0";
        let changes = parse_git_changes(out).expect("parse");
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[0].path, "src/a.rs");
        assert_eq!(changes[0].status, " M");
        assert_eq!(changes[1].status, "??");
        assert_eq!(changes[2].path, "new name.rs");
        assert_eq!(changes[2].original_path.as_deref(), Some("old name.rs"));
    }

    #[test]
    fn porcelain_drops_private_paths_and_refuses_short_entries() {
        let out = " M .harness/state.json\0 M .git/config\0 M kept.rs\0";
        let changes = parse_git_changes(out).expect("parse");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].path, "kept.rs");
        assert!(parse_git_changes("ab\0").is_err());
        assert!(parse_git_changes("R  only.rs\0").is_err());
    }

    #[test]
    fn numstat_parses_counts_binary_and_renames() {
        let out = "3\t1\tsrc/a.rs\0-\t-\timg.png\00\t0\t\0old.rs\0new.rs\0";
        let files = parse_numstat(out, 300);
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].additions, Some(3));
        assert_eq!(files[1].additions, None);
        assert_eq!(files[2].path, "new.rs");
        assert_eq!(parse_numstat(out, 1).len(), 1);
    }
}

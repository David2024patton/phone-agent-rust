//! The sync engine, ported from the original's
//! SyncEngine: preview walks the source, hashes every
//! file, and plans new copies against the target hash;
//! apply creates the planned folders, skips replacements
//! unless replace is set, rechecks the destination hash
//! immediately before publishing, and verifies the
//! source digest inside the atomic write. Nothing is
//! ever deleted.

use crate::config::TransferConfig;
use crate::files::{hash_of, TransferFiles};
use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum SyncDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SyncChange {
    pub path: String,
    pub size: u64,
    pub source_hash: String,
    pub target_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SyncPlan {
    pub direction: SyncDirection,
    pub changes: Vec<SyncChange>,
    pub directories: Vec<String>,
    pub unchanged: usize,
}

impl SyncPlan {
    pub fn replacements(&self) -> usize {
        self.changes
            .iter()
            .filter(|c| c.target_hash.is_some())
            .count()
    }
    pub fn bytes(&self) -> u64 {
        self.changes.iter().map(|c| c.size).sum()
    }
    pub fn summary(&self) -> String {
        format!("{} new or changed file(s), {} replacement(s), {} byte(s), {} unchanged. Nothing will be deleted.",
            self.changes.len(), self.replacements(), self.bytes(), self.unchanged)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SyncResult {
    pub copied: usize,
    pub skipped: usize,
}

pub fn preview(
    local: &dyn TransferFiles,
    remote: &dyn TransferFiles,
    direction: SyncDirection,
    config: &TransferConfig,
) -> Result<SyncPlan, String> {
    let (source, target): (&dyn TransferFiles, &dyn TransferFiles) = match direction {
        SyncDirection::Upload => (local, remote),
        SyncDirection::Download => (remote, local),
    };
    let mut changes = Vec::new();
    let mut directories = Vec::new();
    let mut pending = std::collections::VecDeque::from([String::new()]);
    let mut entries = 0usize;
    let mut total = 0u64;
    let mut unchanged = 0usize;
    while let Some(directory) = pending.pop_front() {
        for entry in source.list(&directory)? {
            if paths::skip(&entry.path) {
                continue;
            }
            entries += 1;
            if entries > config.max_entries || entry.path.matches('/').count() > config.max_depth {
                return Err("Folder is too large or too deep to sync.".to_owned());
            }
            if entry.directory {
                match target.stat(&entry.path)? {
                    Some(e) if !e.directory => {
                        return Err(format!("A folder conflicts with a file: {}", entry.path))
                    }
                    _ => {}
                }
                directories.push(entry.path.clone());
                pending.push_back(entry.path);
            } else {
                total += entry.size;
                if total > config.max_total_bytes {
                    return Err("Sync at most 1 GB at a time.".to_owned());
                }
                let hash = hash_of(source, &entry.path, config.max_file_bytes)?
                    .ok_or("Source file disappeared. Preview again.")?;
                let previous = hash_of(target, &entry.path, config.max_file_bytes)?;
                if Some(&hash) == previous.as_ref() {
                    unchanged += 1;
                } else {
                    changes.push(SyncChange {
                        path: entry.path,
                        size: entry.size,
                        source_hash: hash,
                        target_hash: previous,
                    });
                }
            }
        }
    }
    Ok(SyncPlan {
        direction,
        changes,
        directories,
        unchanged,
    })
}

pub fn apply(
    local: &dyn TransferFiles,
    remote: &dyn TransferFiles,
    plan: &SyncPlan,
    replace: bool,
    config: &TransferConfig,
) -> Result<SyncResult, String> {
    let (source, target): (&dyn TransferFiles, &dyn TransferFiles) = match plan.direction {
        SyncDirection::Upload => (local, remote),
        SyncDirection::Download => (remote, local),
    };
    let mut copied = 0usize;
    let mut skipped = 0usize;
    for dir in &plan.directories {
        target.mkdir(dir)?;
    }
    for change in &plan.changes {
        if change.target_hash.is_some() && !replace {
            skipped += 1;
            continue;
        }
        if hash_of(target, &change.path, config.max_file_bytes)? != change.target_hash {
            return Err(format!(
                "Destination changed: {}. Preview again.",
                change.path
            ));
        }
        let bytes = source.read(&change.path)?;
        let expected_source = change.source_hash.clone();
        let expected_target = change.target_hash.clone();
        target.write_atomic(&change.path, &bytes, &|| {
            let now_source = hash_of(source, &change.path, config.max_file_bytes)?;
            if now_source.as_deref() != Some(expected_source.as_str()) {
                return Err(format!("Source changed: {}. Preview again.", change.path));
            }
            if hash_of(target, &change.path, config.max_file_bytes)? != expected_target {
                return Err(format!(
                    "Destination changed: {}. Preview again.",
                    change.path
                ));
            }
            Ok(())
        })?;
        copied += 1;
    }
    Ok(SyncResult { copied, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::LocalTransferFiles;
    fn side() -> (crate::files::tempfile_dir::Dir, LocalTransferFiles) {
        let dir = crate::files::tempfile_dir::Dir::new();
        let files = LocalTransferFiles::new(dir.path(), &TransferConfig::default()).unwrap();
        (dir, files)
    }
    #[test]
    fn preview_and_apply_upload() {
        let (_a, local) = side();
        let (_b, remote) = side();
        local.write_atomic("keep.txt", b"same", &|| Ok(())).unwrap();
        remote
            .write_atomic("keep.txt", b"same", &|| Ok(()))
            .unwrap();
        local
            .write_atomic("sub/new.txt", b"fresh", &|| Ok(()))
            .unwrap();
        local
            .write_atomic(".git/config", b"skip", &|| Ok(()))
            .unwrap();
        let cfg = TransferConfig::default();
        let plan = preview(&local, &remote, SyncDirection::Upload, &cfg).unwrap();
        assert_eq!(plan.unchanged, 1);
        assert_eq!(plan.changes.len(), 1);
        let result = apply(&local, &remote, &plan, false, &cfg).unwrap();
        assert_eq!(result.copied, 1);
        assert_eq!(remote.read("sub/new.txt").unwrap(), b"fresh");
        assert!(remote.stat(".git/config").unwrap().is_none());
    }
    #[test]
    fn replacements_skip_without_replace() {
        let (_a, local) = side();
        let (_b, remote) = side();
        local.write_atomic("f.txt", b"v2", &|| Ok(())).unwrap();
        remote.write_atomic("f.txt", b"v1", &|| Ok(())).unwrap();
        let cfg = TransferConfig::default();
        let plan = preview(&local, &remote, SyncDirection::Upload, &cfg).unwrap();
        assert_eq!(plan.replacements(), 1);
        let result = apply(&local, &remote, &plan, false, &cfg).unwrap();
        assert_eq!((result.copied, result.skipped), (0, 1));
        assert_eq!(remote.read("f.txt").unwrap(), b"v1");
        let result = apply(&local, &remote, &plan, true, &cfg).unwrap();
        assert_eq!(result.copied, 1);
        assert_eq!(remote.read("f.txt").unwrap(), b"v2");
    }
}

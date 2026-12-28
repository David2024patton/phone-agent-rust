//! The file history store (KG24): durable checkpoints
//! of workspace files, ported from the original's
//! WorkspaceFileHistory.
//!
//! Each version is two files in the history folder: a
//! content file holding the raw bytes and a JSON metadata
//! file (id, path, SHA-256, bytes, created_at_ms, reason,
//! deleted flag). Recording dedupes by hash against the
//! latest version of the same path. Restore is missing
//! only by default; overwriting an existing file needs
//! its exact current SHA-256, and the current content is
//! checkpointed before it is replaced. Content over the
//! configured cap is refused, never truncated.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::WorkspaceConfig;

/// One saved version of one workspace file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersion {
    /// Version id: a timestamp and counter pair, safe as a file name.
    pub id: String,
    /// Workspace relative path with forward slashes.
    pub path: String,
    /// SHA-256 hex of the content, or the word missing for a deletion.
    pub sha256: String,
    /// Content size in bytes.
    pub bytes: u64,
    /// Creation time in milliseconds since the epoch.
    pub created_at_ms: u64,
    /// Plain reason words, for example before edit.
    pub reason: String,
    /// True when this version records that the file was gone.
    #[serde(default)]
    pub deleted: bool,
}

/// SHA-256 hex of `data`, the original's hash shape.
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The history folder for a workspace.
pub fn history_dir(config: &WorkspaceConfig) -> PathBuf {
    config
        .root
        .join(&config.history_dir)
        .join(&config.history_subdir)
}

fn read_entries(dir: &Path) -> Vec<FileVersion> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in read.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(version) = serde_json::from_str::<FileVersion>(&text) {
                    out.push(version);
                }
            }
        }
    }
    out
}

/// Every saved version of `relative`, newest first.
pub fn versions(config: &WorkspaceConfig, relative: &str) -> Vec<FileVersion> {
    let mut list: Vec<FileVersion> = read_entries(&history_dir(config))
        .into_iter()
        .filter(|v| v.path == relative)
        .collect();
    list.sort_by_key(|v| std::cmp::Reverse(v.created_at_ms));
    list
}

/// Record a checkpoint of the file at `resolved` (workspace
/// relative name `relative`) when its content changed.
/// Returns the version, or None when the file is missing
/// without `record_missing`, is a folder, or is unchanged.
pub fn record(
    config: &WorkspaceConfig,
    resolved: &Path,
    relative: &str,
    reason: &str,
    record_missing: bool,
) -> Result<Option<FileVersion>, String> {
    if !config.history_enabled {
        return Ok(None);
    }
    let dir = history_dir(config);
    let previous = versions(config, relative).into_iter().next();
    let deleted = !resolved.exists();
    if deleted && (!record_missing || previous.is_none()) {
        return Ok(None);
    }
    if !deleted && !resolved.is_file() {
        return Ok(None);
    }
    let data = if deleted {
        Vec::new()
    } else {
        let meta = std::fs::metadata(resolved).map_err(|e| e.to_string())?;
        if meta.len() > config.history_max_bytes as u64 {
            return Err(format!("File is too large to back up safely: {relative}"));
        }
        std::fs::read(resolved).map_err(|e| e.to_string())?
    };
    let digest = if deleted {
        "missing".to_string()
    } else {
        sha256_hex(&data)
    };
    if previous.as_ref().is_some_and(|p| p.sha256 == digest) {
        return Ok(previous);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let created = now_ms().max(previous.as_ref().map(|p| p.created_at_ms + 1).unwrap_or(0));
    // The id joins the creation stamp with a short hash of
    // the path and digest so two files in the same
    // millisecond never collide.
    let id = format!(
        "{created}-{}",
        &sha256_hex(format!("{relative}:{digest}:{created}").as_bytes())[..12]
    );
    let version = FileVersion {
        id: id.clone(),
        path: relative.to_string(),
        sha256: digest,
        bytes: data.len() as u64,
        created_at_ms: created,
        reason: reason.to_string(),
        deleted,
    };
    std::fs::write(dir.join(format!("{id}.bin")), &data).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(&version).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{id}.tmp"));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(format!("{id}.json"))).map_err(|e| e.to_string())?;
    Ok(Some(version))
}

/// Restore one version. `expected_hash` follows the
/// original: the word missing (the default) only restores
/// a missing file; overwriting needs the exact current
/// SHA-256. The current content is checkpointed first.
pub fn restore(
    config: &WorkspaceConfig,
    resolved: &Path,
    relative: &str,
    version_id: &str,
    expected_hash: &str,
) -> Result<FileVersion, String> {
    if version_id.is_empty()
        || !version_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err("Invalid version id".to_string());
    }
    let dir = history_dir(config);
    let meta_path = dir.join(format!("{version_id}.json"));
    if !meta_path.is_file() {
        return Err(format!(
            "Unknown version '{version_id}'. Call FileHistory for this path to list the saved versions."
        ));
    }
    let text = std::fs::read_to_string(&meta_path).map_err(|e| e.to_string())?;
    let version: FileVersion = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if version.path != relative {
        return Err("This version belongs to a different path".to_string());
    }
    if version.deleted {
        return Err(
            "This version records a deletion. Choose an earlier saved version.".to_string(),
        );
    }
    if version.bytes > config.history_max_bytes as u64 {
        return Err("Invalid saved file size".to_string());
    }
    let current = if resolved.exists() {
        if !resolved.is_file() {
            return Err("Current target cannot be safely replaced".to_string());
        }
        let data = std::fs::read(resolved).map_err(|e| e.to_string())?;
        if data.len() as u64 > config.history_max_bytes as u64 {
            return Err("Current target cannot be safely replaced".to_string());
        }
        sha256_hex(&data)
    } else {
        "missing".to_string()
    };
    let expected = expected_hash.trim();
    if !current.eq_ignore_ascii_case(expected) {
        return Err(if expected.eq_ignore_ascii_case("missing") {
            format!("{relative} already exists, so restoring would overwrite it. Inspect it, then pass its current SHA-256 as expected_sha256.")
        } else if current == "missing" {
            format!("{relative} no longer exists, so expected_sha256 does not match. Omit expected_sha256 to restore the missing file.")
        } else {
            format!("expected_sha256 does not match {relative}: the file now hashes to {} and it changed since it was inspected.", &current[..12.min(current.len())])
        });
    }
    let data = std::fs::read(dir.join(format!("{version_id}.bin"))).map_err(|e| e.to_string())?;
    if data.len() as u64 != version.bytes || sha256_hex(&data) != version.sha256 {
        return Err("Saved version failed its integrity check".to_string());
    }
    let _ = record(config, resolved, relative, "before restore", true)?;
    if let Some(parent) = resolved.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(resolved, &data).map_err(|e| e.to_string())?;
    let _ = record(config, resolved, relative, "restored", false)?;
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};

    #[test]
    fn record_dedupes_and_restore_rewinds() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let file = ws.root.join("a.txt");
        std::fs::write(&file, "first").unwrap();
        let v1 = record(&config, &file, "a.txt", "before edit", false)
            .unwrap()
            .unwrap();
        assert_eq!(v1.bytes, 5);
        // Same content records nothing new.
        let again = record(&config, &file, "a.txt", "before edit", false).unwrap();
        assert_eq!(again.unwrap().id, v1.id);
        assert_eq!(versions(&config, "a.txt").len(), 1);
        std::fs::write(&file, "second").unwrap();
        record(&config, &file, "a.txt", "before edit", false).unwrap();
        // Overwrite needs the current hash.
        let err = restore(&config, &file, "a.txt", &v1.id, "missing").unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        let current = sha256_hex(b"second");
        let restored = restore(&config, &file, "a.txt", &v1.id, &current).unwrap();
        assert_eq!(restored.id, v1.id);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "first");
    }

    #[test]
    fn missing_file_restores_without_a_hash() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let file = ws.root.join("gone.txt");
        std::fs::write(&file, "back soon").unwrap();
        let v = record(&config, &file, "gone.txt", "before edit", false)
            .unwrap()
            .unwrap();
        std::fs::remove_file(&file).unwrap();
        restore(&config, &file, "gone.txt", &v.id, "missing").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "back soon");
    }

    #[test]
    fn unknown_and_deleted_versions_are_refused() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let file = ws.root.join("a.txt");
        let err = restore(&config, &file, "a.txt", "nope-1", "missing").unwrap_err();
        assert!(err.contains("Unknown version"), "{err}");
        let err = restore(&config, &file, "a.txt", "../evil", "missing").unwrap_err();
        assert_eq!(err, "Invalid version id");
    }
}

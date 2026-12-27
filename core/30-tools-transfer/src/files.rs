//! The TransferFiles contract and its local
//! implementation, ported from the original's
//! TransferFiles.kt. Only ordinary files below the
//! selected root are served: symbolic links and special
//! files are never followed, and a write stages through
//! a temporary file in the same folder and publishes by
//! rename, after the caller's before-commit check runs.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::config::TransferConfig;
use crate::paths;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TransferEntry {
    pub path: String,
    pub directory: bool,
    pub size: u64,
    pub modified_ms: i64,
}

/// The narrow filesystem contract both sync sides and
/// the FTP server speak.
pub trait TransferFiles {
    fn stat(&self, path: &str) -> Result<Option<TransferEntry>, String>;
    fn list(&self, path: &str) -> Result<Vec<TransferEntry>, String>;
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
    fn mkdir(&self, path: &str) -> Result<(), String>;
    fn write_atomic(
        &self,
        path: &str,
        bytes: &[u8],
        before_commit: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String>;
}

/// Copy with the per file cap, the original's copyTransfer.
pub fn copy_capped(input: &[u8], max_file_bytes: u64) -> Result<Vec<u8>, String> {
    if input.len() as u64 > max_file_bytes {
        return Err("Files must be no larger than 512 MB.".to_owned());
    }
    Ok(input.to_vec())
}

pub struct LocalTransferFiles {
    root: PathBuf,
    max_entries: usize,
    max_file_bytes: u64,
}

impl LocalTransferFiles {
    pub fn new(root: &Path, config: &TransferConfig) -> Result<Self, String> {
        let canonical =
            fs::canonicalize(root).map_err(|_| "Choose an available local folder.".to_owned())?;
        if !canonical.is_dir() {
            return Err("Choose an available local folder.".to_owned());
        }
        Ok(Self {
            root: canonical,
            max_entries: config.max_entries,
            max_file_bytes: config.max_file_bytes,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve a relative transfer path under the root,
    /// refusing any symbolic link step on the way.
    pub fn file(&self, path: &str) -> Result<PathBuf, String> {
        paths::relative(path)?;
        let mut current = self.root.clone();
        if !path.is_empty() {
            for part in path.split('/') {
                current.push(part);
                if let Ok(meta) = fs::symlink_metadata(&current) {
                    if meta.file_type().is_symlink() {
                        return Err("Symbolic links are not shared.".to_owned());
                    }
                }
            }
        }
        if !current.starts_with(&self.root) {
            return Err("Path is outside the shared folder.".to_owned());
        }
        Ok(current)
    }
}

impl TransferFiles for LocalTransferFiles {
    fn stat(&self, path: &str) -> Result<Option<TransferEntry>, String> {
        let target = self.file(path)?;
        let meta = match fs::symlink_metadata(&target) {
            Ok(m) => m,
            Err(_) => return Ok(None),
        };
        if meta.file_type().is_symlink() || !(meta.is_file() || meta.is_dir()) {
            return Err("Special files are not supported.".to_owned());
        }
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Ok(Some(TransferEntry {
            path: path.to_owned(),
            directory: meta.is_dir(),
            size: if meta.is_file() { meta.len() } else { 0 },
            modified_ms,
        }))
    }

    fn list(&self, path: &str) -> Result<Vec<TransferEntry>, String> {
        let target = self.file(path)?;
        if !target.is_dir() {
            return Err("Folder unavailable.".to_owned());
        }
        let read = fs::read_dir(&target).map_err(|_| "Cannot list this folder.".to_owned())?;
        let mut names: Vec<String> = Vec::new();
        for entry in read {
            let entry = entry.map_err(|_| "Cannot list this folder.".to_owned())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.chars().any(|c| c.is_control())
                || name.contains('\\')
                || name.starts_with(".harness-transfer-")
            {
                continue;
            }
            if entry.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
                continue;
            }
            names.push(name);
        }
        if names.len() > self.max_entries {
            return Err("Folder has too many entries.".to_owned());
        }
        let mut out = Vec::new();
        for name in names {
            let child = if path.is_empty() {
                name
            } else {
                format!("{path}/{name}")
            };
            if let Some(entry) = self.stat(&child)? {
                out.push(entry);
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        match self.stat(path)? {
            Some(e) if !e.directory => {}
            _ => return Err("File unavailable.".to_owned()),
        }
        let target = self.file(path)?;
        let mut bytes = Vec::new();
        fs::File::open(&target)
            .map_err(|_| "File unavailable.".to_owned())?
            .take(self.max_file_bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "File unavailable.".to_owned())?;
        copy_capped(&bytes, self.max_file_bytes)
    }

    fn mkdir(&self, path: &str) -> Result<(), String> {
        if path.is_empty() {
            return Ok(());
        }
        let target = self.file(path)?;
        if target.is_dir() {
            return Ok(());
        }
        fs::create_dir_all(&target).map_err(|_| "Could not create folder.".to_owned())
    }

    fn write_atomic(
        &self,
        path: &str,
        bytes: &[u8],
        before_commit: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        if path.is_empty() {
            return Err("Choose a file.".to_owned());
        }
        copy_capped(bytes, self.max_file_bytes)?;
        let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        self.mkdir(parent)?;
        let target = self.file(path)?;
        if target.exists() && !target.is_file() {
            return Err("Cannot replace a folder or special file.".to_owned());
        }
        let dir = target.parent().ok_or("Choose a file.")?.to_path_buf();
        let temp = dir.join(format!(".harness-transfer-{}", unique_suffix()));
        let write = (|| -> Result<(), String> {
            let mut f =
                fs::File::create(&temp).map_err(|_| "Could not stage the file.".to_owned())?;
            f.write_all(bytes)
                .map_err(|_| "Could not stage the file.".to_owned())?;
            f.sync_all()
                .map_err(|_| "Could not stage the file.".to_owned())?;
            Ok(())
        })();
        let result = write.and_then(|_| before_commit()).and_then(|_| {
            fs::rename(&temp, &target).map_err(|_| "Could not publish the file.".to_owned())
        });
        let _ = fs::remove_file(&temp);
        result
    }
}

fn unique_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}

/// SHA-256 of one file through the contract, the
/// original's hash extension. None when absent.
pub fn hash_of(
    files: &dyn TransferFiles,
    path: &str,
    max_file_bytes: u64,
) -> Result<Option<String>, String> {
    use sha2::{Digest, Sha256};
    let entry = match files.stat(path)? {
        Some(e) => e,
        None => return Ok(None),
    };
    if entry.directory || entry.size > max_file_bytes {
        return Err("A file conflicts with a folder, or is larger than 512 MB.".to_owned());
    }
    let bytes = files.read(path)?;
    let mut digest = Sha256::new();
    digest.update(&bytes);
    Ok(Some(
        digest
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile_dir::Dir, LocalTransferFiles) {
        let dir = tempfile_dir::Dir::new();
        let cfg = TransferConfig::default();
        let files = LocalTransferFiles::new(dir.path(), &cfg).unwrap();
        (dir, files)
    }
    #[test]
    fn write_read_stat_round_trip() {
        let (_d, files) = fixture();
        files.write_atomic("a/b.txt", b"hello", &|| Ok(())).unwrap();
        assert_eq!(files.read("a/b.txt").unwrap(), b"hello");
        let e = files.stat("a/b.txt").unwrap().unwrap();
        assert_eq!(e.size, 5);
        assert!(!e.directory);
        assert_eq!(hash_of(&files, "a/b.txt", 1024).unwrap().unwrap().len(), 64);
    }
    #[test]
    fn before_commit_failure_keeps_old_file() {
        let (_d, files) = fixture();
        files.write_atomic("x.txt", b"old", &|| Ok(())).unwrap();
        let r = files.write_atomic("x.txt", b"new", &|| Err("changed".to_owned()));
        assert!(r.is_err());
        assert_eq!(files.read("x.txt").unwrap(), b"old");
    }
    #[test]
    fn escapes_and_temp_names_are_refused_or_hidden() {
        let (_d, files) = fixture();
        assert!(files.stat("../outside").is_err());
        files
            .write_atomic(".harness-transfer-9", b"t", &|| Ok(()))
            .unwrap();
        assert!(files.list("").unwrap().is_empty());
    }
}

/// Tiny test temp dir (no external crate in tests).
#[cfg(test)]
pub mod tempfile_dir {
    use std::path::{Path, PathBuf};
    pub struct Dir(PathBuf);
    impl Dir {
        pub fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "pa-transfer-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        pub fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Default for Dir {
        fn default() -> Self {
            Self::new()
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

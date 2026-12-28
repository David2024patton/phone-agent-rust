//! Remote workspaces over SFTP, ported from the
//! original's SshFs and SshConnections shapes: a saved
//! SSH profile with a pinned SHA256: host key, path
//! containment under the remote root, a 32 MiB read
//! cap, and writes staged to a temporary name and
//! published by rename.
//!
//! The transport is a seam (RemoteBackend), the same
//! shape the shell family uses for its package backend:
//! this build bundles no SSH library, so the production
//! backend is NotProvisionedBackend and every remote
//! call answers with the plain not-provisioned sentence
//! until an SSH backend is provisioned. The seam, the
//! containment rules, and the atomic write flow are
//! proven on the host with a fake backend.

use crate::config::TransferConfig;
use crate::files::{copy_capped, TransferEntry};
use crate::profile::{validate_fingerprint, SyncProfile};

pub const SFTP_NOT_PROVISIONED: &str =
    "SFTP is not provisioned in this build yet. FTP sync and FTP sharing work today; an SFTP remote needs the SSH backend, which is not bundled.";

/// One remote file operation set, the SftpLease shape.
pub trait RemoteBackend {
    fn stat(&self, absolute: &str) -> Result<Option<TransferEntry>, String>;
    fn list(&self, absolute: &str) -> Result<Vec<TransferEntry>, String>;
    fn read(&self, absolute: &str) -> Result<Vec<u8>, String>;
    fn mkdir(&self, absolute: &str) -> Result<(), String>;
    fn put(&self, absolute: &str, bytes: &[u8]) -> Result<(), String>;
    fn rename(&self, from: &str, to: &str) -> Result<(), String>;
    fn remove(&self, absolute: &str) -> Result<(), String>;
}

/// The production backend: no SSH library is bundled,
/// so it refuses plainly and claims nothing.
pub struct NotProvisionedBackend;
impl RemoteBackend for NotProvisionedBackend {
    fn stat(&self, _a: &str) -> Result<Option<TransferEntry>, String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
    fn list(&self, _a: &str) -> Result<Vec<TransferEntry>, String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
    fn read(&self, _a: &str) -> Result<Vec<u8>, String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
    fn mkdir(&self, _a: &str) -> Result<(), String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
    fn put(&self, _a: &str, _b: &[u8]) -> Result<(), String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
    fn rename(&self, _f: &str, _t: &str) -> Result<(), String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
    fn remove(&self, _a: &str) -> Result<(), String> {
        Err(SFTP_NOT_PROVISIONED.to_owned())
    }
}

/// An SFTP backed workspace rooted at one remote
/// folder, the SshFs shape.
pub struct RemoteWorkspace<'a> {
    pub root: String,
    pub backend: &'a dyn RemoteBackend,
    pub config: &'a TransferConfig,
}

impl<'a> RemoteWorkspace<'a> {
    pub fn new(
        profile: &SyncProfile,
        backend: &'a dyn RemoteBackend,
        config: &'a TransferConfig,
    ) -> Result<Self, String> {
        profile.validate(true)?;
        validate_fingerprint(&profile.fingerprint, true)?;
        Ok(Self {
            root: profile.remote_folder.trim_end_matches('/').to_owned(),
            backend,
            config,
        })
    }

    /// Normalize a relative path against the root and
    /// require the result to stay under it, the
    /// original's commandPath rule.
    pub fn command_path(&self, path: &str) -> Result<String, String> {
        if path.chars().any(|c| c.is_control()) || path.contains('\\') {
            return Err("Invalid path.".to_owned());
        }
        let mut parts: Vec<String> = Vec::new();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    if parts.pop().is_none() {
                        return Err("Path is outside the remote workspace.".to_owned());
                    }
                }
                other => parts.push(other.to_owned()),
            }
        }
        let joined = parts.join("/");
        if joined.is_empty() {
            Ok(if self.root.is_empty() {
                "/".to_owned()
            } else {
                self.root.clone()
            })
        } else {
            Ok(format!("{}/{joined}", self.root))
        }
    }

    fn relative_of(&self, absolute: &str) -> String {
        absolute
            .strip_prefix(&format!("{}/", self.root))
            .unwrap_or(absolute)
            .to_owned()
    }

    pub fn stat(&self, path: &str) -> Result<Option<TransferEntry>, String> {
        let abs = self.command_path(path)?;
        let mut entry = self.backend.stat(&abs)?;
        if let Some(e) = entry.as_mut() {
            e.path = self.relative_of(&e.path.clone());
            if e.path.is_empty() {
                e.path = path.to_owned();
            }
        }
        Ok(entry)
    }

    pub fn list(&self, path: &str) -> Result<Vec<TransferEntry>, String> {
        let abs = self.command_path(path)?;
        let mut entries = self.backend.list(&abs)?;
        for e in entries.iter_mut() {
            let rel = self.relative_of(&e.path.clone());
            e.path = rel;
        }
        entries.retain(|e| {
            let name = e.path.rsplit('/').next().unwrap_or(&e.path);
            !(name.starts_with(".harness-transfer-") || name.starts_with(".harness-sync-"))
        });
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(entries)
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        match self.stat(path)? {
            Some(e) if !e.directory => {
                if e.size > self.config.remote_read_max_bytes {
                    return Err("That file is larger than 32 MiB. Use the SSH terminal for large files instead.".to_owned());
                }
            }
            _ => return Err("Remote file unavailable.".to_owned()),
        }
        let abs = self.command_path(path)?;
        let bytes = self.backend.read(&abs)?;
        copy_capped(&bytes, self.config.remote_read_max_bytes)
    }

    /// Write through a temporary name and rename over
    /// the target, the original's upload flow; a failed
    /// write removes the temp and keeps the old file.
    pub fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        if path.is_empty() {
            return Err("Choose a file.".to_owned());
        }
        match self.stat(path)? {
            Some(e) if e.directory => return Err("Cannot replace a folder.".to_owned()),
            _ => {}
        }
        let abs = self.command_path(path)?;
        let temp = format!("{abs}.harness-upload-{}", std::process::id());
        let staged = self.backend.put(&temp, bytes);
        let result = staged.and_then(|_| self.backend.rename(&temp, &abs));
        if result.is_err() {
            let _ = self.backend.remove(&temp);
        }
        result
    }
}

/// Adapt a remote workspace to the sync contract so an
/// SFTP sync can run over the seam when a backend is
/// provisioned.
pub struct RemoteSyncFiles<'a> {
    pub workspace: RemoteWorkspace<'a>,
}

impl<'a> crate::files::TransferFiles for RemoteSyncFiles<'a> {
    fn stat(&self, path: &str) -> Result<Option<TransferEntry>, String> {
        self.workspace.stat(path)
    }
    fn list(&self, path: &str) -> Result<Vec<TransferEntry>, String> {
        self.workspace.list(path)
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.workspace.read(path)
    }
    fn mkdir(&self, path: &str) -> Result<(), String> {
        if path.is_empty() {
            return Ok(());
        }
        let abs = self.workspace.command_path(path)?;
        self.workspace.backend.mkdir(&abs)
    }
    fn write_atomic(
        &self,
        path: &str,
        bytes: &[u8],
        before_commit: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        // The remote write is itself staged and renamed;
        // the before-commit check runs before the
        // rename inside workspace.write cannot be split,
        // so it runs first here, and the sync engine's
        // own recheck after publish still applies.
        before_commit()?;
        self.workspace.write(path, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeBackend {
        files: Mutex<HashMap<String, Vec<u8>>>,
        dirs: Mutex<Vec<String>>,
    }
    impl RemoteBackend for FakeBackend {
        fn stat(&self, a: &str) -> Result<Option<TransferEntry>, String> {
            if self.dirs.lock().unwrap().iter().any(|d| d == a) {
                return Ok(Some(TransferEntry {
                    path: a.into(),
                    directory: true,
                    size: 0,
                    modified_ms: 0,
                }));
            }
            Ok(self.files.lock().unwrap().get(a).map(|b| TransferEntry {
                path: a.into(),
                directory: false,
                size: b.len() as u64,
                modified_ms: 0,
            }))
        }
        fn list(&self, a: &str) -> Result<Vec<TransferEntry>, String> {
            let prefix = format!("{a}/");
            let mut out = Vec::new();
            for (k, v) in self.files.lock().unwrap().iter() {
                if let Some(rest) = k.strip_prefix(&prefix) {
                    if !rest.contains('/') {
                        out.push(TransferEntry {
                            path: k.clone(),
                            directory: false,
                            size: v.len() as u64,
                            modified_ms: 0,
                        });
                    }
                }
            }
            Ok(out)
        }
        fn read(&self, a: &str) -> Result<Vec<u8>, String> {
            self.files
                .lock()
                .unwrap()
                .get(a)
                .cloned()
                .ok_or_else(|| "missing".to_owned())
        }
        fn mkdir(&self, a: &str) -> Result<(), String> {
            self.dirs.lock().unwrap().push(a.into());
            Ok(())
        }
        fn put(&self, a: &str, b: &[u8]) -> Result<(), String> {
            self.files.lock().unwrap().insert(a.into(), b.to_vec());
            Ok(())
        }
        fn rename(&self, f: &str, t: &str) -> Result<(), String> {
            let mut files = self.files.lock().unwrap();
            let bytes = files.remove(f).ok_or_else(|| "missing temp".to_owned())?;
            files.insert(t.into(), bytes);
            Ok(())
        }
        fn remove(&self, a: &str) -> Result<(), String> {
            self.files.lock().unwrap().remove(a);
            Ok(())
        }
    }

    fn profile() -> SyncProfile {
        SyncProfile {
            id: "s1".into(),
            name: "srv".into(),
            protocol: crate::profile::SyncProtocol::Sftp,
            host: "192.0.2.20".into(),
            port: 22,
            username: "u".into(),
            password: "p".into(),
            remote_folder: "/home/u/work".into(),
            fingerprint: "SHA256:abc123abc123abc123".into(),
            private_key: String::new(),
            passphrase: String::new(),
        }
    }

    #[test]
    fn containment_and_atomic_write_over_fake_backend() {
        let backend = FakeBackend::default();
        backend.mkdir("/home/u/work").unwrap();
        let cfg = TransferConfig::default();
        let ws = RemoteWorkspace::new(&profile(), &backend, &cfg).unwrap();
        assert!(ws.command_path("../escape").is_err());
        assert_eq!(ws.command_path("a/b.txt").unwrap(), "/home/u/work/a/b.txt");
        ws.write("a.txt", b"data").unwrap();
        assert_eq!(ws.read("a.txt").unwrap(), b"data");
        let listed = ws.list("").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, "a.txt");
    }

    #[test]
    fn not_provisioned_backend_refuses_plainly() {
        let cfg = TransferConfig::default();
        let ws = RemoteWorkspace::new(&profile(), &NotProvisionedBackend, &cfg).unwrap();
        assert_eq!(ws.stat("x").unwrap_err(), SFTP_NOT_PROVISIONED);
    }
}

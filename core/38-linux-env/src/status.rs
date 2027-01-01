//! The environment's honest state: the port of the
//! original's marker-plus-proof status math
//! (checkMissing, brokenInstalledPackages,
//! hasUsableCore).
//!
//! A package counts as broken when it is marked
//! installed but a known proof binary is gone, or any
//! file recorded at install time has vanished. The
//! marker alone is never trusted: that was the
//! original's silent no-op bug, where a package kept
//! its marker entry after its files were emptied and
//! nothing noticed.

use std::collections::BTreeSet;
use std::path::Path;

use crate::store;

/// Package name to the files (any-of) proving it is
/// actually usable. Byte for byte the original's
/// BINARY_PROOF map.
pub const BINARY_PROOF: &[(&str, &[&str])] = &[
    ("bash", &["bin/bash"]),
    ("busybox", &["bin/busybox"]),
    ("git", &["bin/git"]),
    ("termux-exec", &["lib/libtermux-exec-ld-preload.so"]),
    ("gh", &["bin/gh"]),
    ("python", &["bin/python3", "bin/python"]),
    ("python-pip", &["bin/pip", "bin/pip3"]),
    ("nodejs", &["bin/node"]),
    ("npm", &["bin/npm"]),
    ("ca-certificates", &["etc/tls/cacert.pem"]),
];

/// The proof paths for one package, when it has any.
pub fn proof_paths(name: &str) -> Option<&'static [&'static str]> {
    BINARY_PROOF
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, paths)| *paths)
}

/// True when a package's proof holds: no proof entry
/// (nothing to check), or at least one proof path
/// exists on disk.
pub fn proof_holds(prefix: &Path, name: &str) -> bool {
    match proof_paths(name) {
        None => true,
        Some(paths) => paths.iter().any(|rel| prefix.join(rel).exists()),
    }
}

/// Packages marked installed whose files are gone:
/// a proof binary missing, or (when
/// `check_recorded_files`) any file recorded at
/// install time vanished. Sorted, each name once.
pub fn broken_packages(prefix: &Path, check_recorded_files: bool) -> Vec<String> {
    let installed = store::read_marker(prefix);
    let mut broken: BTreeSet<String> = BTreeSet::new();
    for name in &installed {
        if !proof_holds(prefix, name) {
            broken.insert(name.clone());
        }
    }
    if check_recorded_files {
        for record in store::all_records(prefix) {
            if installed.contains(&record.name) && !store::missing_files(prefix, &record).is_empty()
            {
                broken.insert(record.name.clone());
            }
        }
    }
    broken.into_iter().collect()
}

/// Marked-installed packages among `names` whose
/// install record holds no payload files at all,
/// while the index says the package has content
/// (installed_size_kb at or over the config's
/// minimum). The recorded-file check cannot see this
/// case: there is nothing recorded to miss.
pub fn empty_payload_packages(
    prefix: &Path,
    names: &[String],
    installed_size_kb: impl Fn(&str) -> Option<u64>,
    min_payload_kb: u64,
) -> Vec<String> {
    let installed = store::read_marker(prefix);
    names
        .iter()
        .filter(|name| installed.contains(*name))
        .filter(|name| {
            store::read_record(prefix, name)
                .map(|r| store::payload_file_count(&r) == 0)
                .unwrap_or(false)
        })
        .filter(|name| installed_size_kb(name).is_some_and(|kb| kb >= min_payload_kb))
        .cloned()
        .collect()
}

/// The environment's state word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvState {
    /// Nothing is marked installed.
    NotInstalled,
    /// Everything marked installed checks out.
    Ready,
    /// Something marked installed is missing files.
    Broken,
}

impl EnvState {
    /// The wire word for this state.
    pub fn as_str(&self) -> &'static str {
        match self {
            EnvState::NotInstalled => "not_installed",
            EnvState::Ready => "ready",
            EnvState::Broken => "broken",
        }
    }
}

/// One full status snapshot: the shape env_status and
/// the native status JSON are both built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvStatus {
    /// The state word.
    pub state: EnvState,
    /// Marked-installed package names, sorted.
    pub installed: Vec<String>,
    /// Marked-installed packages whose files are
    /// gone, sorted.
    pub broken: Vec<String>,
    /// Core-set closure names not usable right now
    /// (never installed, or broken).
    pub missing_core: Vec<String>,
    /// Full-set closure names not usable right now.
    pub missing_full: Vec<String>,
    /// The prefix's true size on disk, in bytes
    /// (apparent sizes summed over the tree).
    pub prefix_bytes: u64,
    /// How many files the prefix holds.
    pub prefix_files: usize,
    /// The device abi the marker records for this
    /// prefix (0.36.143), when one is recorded.
    pub marker_abi: Option<String>,
    /// True when the marker records an abi and it is
    /// not the abi the caller expects for this device:
    /// the prefix's binaries are for another
    /// architecture and cannot run here, so every
    /// marked package reads broken.
    pub abi_mismatch: bool,
}

/// True when the marker records an abi for this
/// prefix and it is not `expected_abi` (0.36.143).
/// An unrecorded abi is not a mismatch: the record
/// did not exist before this release, and absence is
/// unknown, not wrong.
pub fn abi_mismatch(prefix: &Path, expected_abi: &str) -> bool {
    store::marker_abi(prefix).is_some_and(|recorded| recorded != expected_abi)
}

/// Compute the status from the disk: marker, proof
/// checks, recorded-file checks, and a tree walk for
/// the size. `core_closure` and `full_closure` are
/// the dependency-closed package sets (the manager
/// resolves them from the index; a caller without
/// the index passes the bare set names).
/// `expected_abi` is the device's own abi (0.36.143):
/// when the marker records a different abi, the
/// prefix was provisioned for another architecture
/// and every marked package reads broken, because
/// the proof checks are presence-based and cannot
/// tell a wrong-architecture binary from a runnable
/// one. A caller that passes None, or a prefix with
/// no abi recorded, gets the presence math alone.
pub fn compute_status(
    prefix: &Path,
    core_closure: &[String],
    full_closure: &[String],
    expected_abi: Option<&str>,
) -> EnvStatus {
    let installed_set = store::read_marker(prefix);
    let marker_abi = store::marker_abi(prefix);
    let abi_mismatch = expected_abi.is_some_and(|expected| abi_mismatch(prefix, expected));
    let mut broken = broken_packages(prefix, true);
    if abi_mismatch {
        // Nothing in this prefix can run on this
        // device, whatever the presence checks say.
        broken = installed_set.iter().cloned().collect();
    }
    let broken_set: BTreeSet<&String> = broken.iter().collect();
    let usable: BTreeSet<String> = installed_set
        .iter()
        .filter(|n| !broken_set.contains(*n))
        .cloned()
        .collect();
    let missing = |closure: &[String]| -> Vec<String> {
        closure
            .iter()
            .filter(|n| !usable.contains(*n))
            .cloned()
            .collect()
    };
    let (prefix_bytes, prefix_files) = prefix_size(prefix);
    EnvStatus {
        state: if installed_set.is_empty() {
            EnvState::NotInstalled
        } else if broken.is_empty() {
            EnvState::Ready
        } else {
            EnvState::Broken
        },
        installed: installed_set.into_iter().collect(),
        broken,
        missing_core: missing(core_closure),
        missing_full: missing(full_closure),
        prefix_bytes,
        prefix_files,
        marker_abi,
        abi_mismatch,
    }
}

/// Sum the prefix tree: apparent byte size and file
/// count. Symlinks count their own metadata, so a
/// link is a few bytes, never its target's size.
pub fn prefix_size(prefix: &Path) -> (u64, usize) {
    fn walk(dir: &Path, bytes: &mut u64, files: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Ok(link_meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if link_meta.file_type().is_symlink() {
                *bytes += link_meta.len();
                *files += 1;
            } else if meta.is_dir() {
                walk(&entry.path(), bytes, files);
            } else if meta.is_file() {
                *bytes += link_meta.len();
                *files += 1;
            }
        }
    }
    let mut bytes = 0;
    let mut files = 0;
    if prefix.exists() {
        walk(prefix, &mut bytes, &mut files);
    }
    (bytes, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_prefix(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pa-linux-env-status-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn status_reads_broken_from_proof_not_the_marker() {
        let prefix = temp_prefix("proof");
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/bash"), b"elf").unwrap();
        let mut names = BTreeSet::new();
        names.insert("bash".to_owned());
        names.insert("git".to_owned());
        store::write_marker(&prefix, &names);
        let status = compute_status(
            &prefix,
            &["bash".to_owned(), "git".to_owned()],
            &["bash".to_owned(), "git".to_owned(), "gh".to_owned()],
            None,
        );
        assert_eq!(status.state, EnvState::Broken);
        assert_eq!(status.broken, ["git"]);
        assert_eq!(status.missing_core, ["git"]);
        assert_eq!(status.missing_full, ["git", "gh"]);
        assert!(status.prefix_bytes > 0);
        assert_eq!(status.prefix_files, 2); // bin/bash + the marker
        std::fs::remove_dir_all(&prefix).ok();
    }

    #[test]
    fn empty_prefix_is_not_installed() {
        let prefix = temp_prefix("empty");
        let status = compute_status(&prefix, &[], &[], None);
        assert_eq!(status.state, EnvState::NotInstalled);
        assert_eq!(status.prefix_bytes, 0);
        std::fs::remove_dir_all(&prefix).ok();
    }

    #[test]
    fn a_wrong_architecture_prefix_reads_broken_not_ready() {
        // 0.36.143: the proof checks are presence-based,
        // so a prefix copied from another architecture
        // would read Ready with binaries this device
        // cannot run. The marker's abi record is what
        // makes the state honest.
        let prefix = temp_prefix("abi");
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/bash"), b"elf").unwrap();
        std::fs::write(prefix.join("bin/git"), b"elf").unwrap();
        let mut names = BTreeSet::new();
        names.insert("bash".to_owned());
        names.insert("git".to_owned());
        store::write_marker(&prefix, &names);
        store::record_marker_abi(&prefix, "x86_64");
        let closure = &["bash".to_owned(), "git".to_owned()];
        // No expectation: presence math alone, Ready.
        let status = compute_status(&prefix, closure, closure, None);
        assert_eq!(status.state, EnvState::Ready);
        assert!(!status.abi_mismatch);
        // The same device abi: still Ready.
        let status = compute_status(&prefix, closure, closure, Some("x86_64"));
        assert_eq!(status.state, EnvState::Ready);
        assert!(!status.abi_mismatch);
        assert_eq!(status.marker_abi.as_deref(), Some("x86_64"));
        // A different device abi: everything broken.
        let status = compute_status(&prefix, closure, closure, Some("aarch64"));
        assert_eq!(status.state, EnvState::Broken);
        assert!(status.abi_mismatch);
        assert_eq!(status.broken, ["bash", "git"]);
        assert_eq!(status.missing_core, ["bash", "git"]);
        std::fs::remove_dir_all(&prefix).ok();
    }
}

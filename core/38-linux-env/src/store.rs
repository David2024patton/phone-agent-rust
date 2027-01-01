//! Installed state: the port of the original's
//! marker file and per-package file records.
//!
//! The marker (.alpha83-installed, one package name
//! per line) is the fast answer to "what is
//! installed", and it is never trusted alone: every
//! marked package also has a record under
//! .alpha83-env/records/ naming every file it owns
//! with a content stamp (path, size, SHA-256). A
//! package whose recorded files are gone reads as
//! broken, not installed, and the repair pass
//! reinstalls it.
//!
//! This build deliberately does not port the
//! original's removal-protection stamping layer (its
//! SharedToolStore content-addressed copy of every
//! file). The study's v1 scope is the marker, the
//! records, and honest broken detection.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::http::hex;
use crate::index::PkgMeta;

/// The marker file's name inside the prefix.
pub const MARKER_FILE: &str = ".alpha83-installed";
/// The bookkeeping folder inside the prefix.
pub const STATE_DIR: &str = ".alpha83-env";

/// One recorded file: its path inside the prefix and
/// the stamp taken when the package landed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStamp {
    /// Path relative to the prefix.
    pub path: String,
    /// Byte size (for a symlink, the target text's
    /// length).
    pub size: u64,
    /// SHA-256 of the content (for a symlink, of the
    /// target text).
    pub sha256: String,
}

/// One package's record: what the index said, every
/// path the package owned, and the stamps of the
/// files that were there to stamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageRecord {
    /// Package name.
    pub name: String,
    /// Version from the index at install time.
    pub version: String,
    /// Dependencies from the index at install time.
    pub depends: Vec<String>,
    /// Every non-directory path the package owned,
    /// in archive order (including paths a repair
    /// deliberately dropped, like bridge wrappers).
    pub installed_paths: Vec<String>,
    /// Stamps for the owned paths that exist.
    pub files: Vec<FileStamp>,
    /// True when every owned path was stamped.
    pub complete: bool,
}

/// The marker file's path.
pub fn marker_path(prefix: &Path) -> PathBuf {
    prefix.join(MARKER_FILE)
}

/// The records folder.
pub fn records_dir(prefix: &Path) -> PathBuf {
    prefix.join(STATE_DIR).join("records")
}

/// The downloads folder (outside the prefix, so the
/// prefix stays payload only): the original's
/// pkg-debs under the files root.
pub fn downloads_dir(files_root: &Path) -> PathBuf {
    files_root.join("pkg-debs")
}

/// The marker's abi line prefix (0.36.143): the marker
/// also records the device abi the prefix was
/// provisioned for, as a metadata line starting with
/// '#'. Package names never start with '#' (the name
/// validation admits only alphanumerics and +_.-), so
/// a '#' line is metadata, never a package.
pub const ABI_LINE_PREFIX: &str = "# abi: ";

/// Read the marker's package names. Metadata lines
/// (starting with '#') are not package names.
pub fn read_marker(prefix: &Path) -> BTreeSet<String> {
    let Ok(text) = std::fs::read_to_string(marker_path(prefix)) else {
        return BTreeSet::new();
    };
    text.lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// The device abi the marker records for this prefix,
/// when one is recorded. Prefixes provisioned before
/// 0.36.143 carry no abi line and read None here: an
/// unrecorded abi is unknown, not wrong.
pub fn marker_abi(prefix: &Path) -> Option<String> {
    let text = std::fs::read_to_string(marker_path(prefix)).ok()?;
    text.lines().find_map(|line| {
        line.trim()
            .strip_prefix(ABI_LINE_PREFIX)
            .map(|abi| abi.trim().to_owned())
            .filter(|abi| !abi.is_empty())
    })
}

/// Write the marker from a name set (sorted, one per
/// line). A recorded abi line survives the rewrite:
/// every mark and unmark passes through here, and the
/// abi record must not fall off when a package lands.
pub fn write_marker(prefix: &Path, names: &BTreeSet<String>) {
    write_marker_with_abi(prefix, names, marker_abi(prefix).as_deref());
}

/// Write the marker with an explicit abi record (or
/// none). The abi line goes first, then the names.
pub fn write_marker_with_abi(prefix: &Path, names: &BTreeSet<String>, abi: Option<&str>) {
    let _ = std::fs::create_dir_all(prefix);
    let mut body = String::new();
    if let Some(abi) = abi {
        body.push_str(ABI_LINE_PREFIX);
        body.push_str(abi);
        body.push('\n');
    }
    for name in names {
        body.push_str(name);
        body.push('\n');
    }
    let _ = std::fs::write(marker_path(prefix), body);
}

/// Record the device abi this prefix was provisioned
/// for (0.36.143): called by the install routine when
/// a provision lands, so a prefix copied or restored
/// onto a different-architecture device reads broken
/// instead of Ready (the status math compares the
/// record against the device's own abi).
pub fn record_marker_abi(prefix: &Path, abi: &str) {
    let names = read_marker(prefix);
    write_marker_with_abi(prefix, &names, Some(abi));
}

/// Add one package to the marker.
pub fn mark_installed(prefix: &Path, name: &str) {
    let mut names = read_marker(prefix);
    names.insert(name.to_owned());
    write_marker(prefix, &names);
}

/// Remove one package from the marker.
pub fn unmark(prefix: &Path, name: &str) {
    let mut names = read_marker(prefix);
    if names.remove(name) {
        write_marker(prefix, &names);
    }
}

/// Record one package's files: stamp every owned
/// path that exists and write the record.
/// Add one extra path to a package's record, for a
/// file the install itself materializes after
/// extraction (the CA bundle copy). No-op when the
/// package has no record or the path is already
/// recorded.
pub fn note_extra_file(prefix: &Path, name: &str, rel: &str) {
    let Some(mut record) = read_record(prefix, name) else {
        return;
    };
    if record.installed_paths.iter().any(|p| p == rel) {
        return;
    }
    record.installed_paths.push(rel.to_string());
    if let Some(stamp) = stamp_path(&prefix.join(rel), rel) {
        record.files.push(stamp);
    }
    record.complete =
        !record.files.is_empty() && record.files.len() == record.installed_paths.len();
    write_record(prefix, &record);
}

pub fn record_package_files(
    prefix: &Path,
    meta: &PkgMeta,
    installed_paths: &[String],
) -> PackageRecord {
    // The original stamps each owned path once.
    let mut paths: Vec<String> = Vec::new();
    for rel in installed_paths {
        if !paths.contains(rel) {
            paths.push(rel.clone());
        }
    }
    let mut files = Vec::new();
    for rel in &paths {
        if let Some(stamp) = stamp_path(&prefix.join(rel), rel) {
            files.push(stamp);
        }
    }
    let record = PackageRecord {
        name: meta.name.clone(),
        version: meta.version.clone(),
        depends: meta.depends.clone(),
        installed_paths: paths.clone(),
        // The original's rule: complete means every
        // owned path stamped AND at least one stamp.
        complete: !files.is_empty() && files.len() == paths.len(),
        files,
    };
    write_record(prefix, &record);
    record
}

/// Stamp one path: content hash for a regular file,
/// target-text hash for a symlink, None when the
/// path is not there.
fn stamp_path(path: &Path, rel: &str) -> Option<FileStamp> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(path).ok()?;
        let text = target.to_string_lossy().into_owned();
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        return Some(FileStamp {
            path: rel.to_owned(),
            size: text.len() as u64,
            sha256: hex(&hasher.finalize()),
        });
    }
    if !meta.is_file() {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut size = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    Some(FileStamp {
        path: rel.to_owned(),
        size,
        sha256: hex(&hasher.finalize()),
    })
}

/// Write one record to disk.
pub fn write_record(prefix: &Path, record: &PackageRecord) {
    let dir = records_dir(prefix);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(record) {
        let _ = std::fs::write(dir.join(format!("{}.json", record.name)), text);
    }
}

/// Read one package's record, when one exists.
pub fn read_record(prefix: &Path, name: &str) -> Option<PackageRecord> {
    let text = std::fs::read_to_string(records_dir(prefix).join(format!("{name}.json"))).ok()?;
    serde_json::from_str(&text).ok()
}

/// Read every record on disk, sorted by name.
pub fn all_records(prefix: &Path) -> Vec<PackageRecord> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(records_dir(prefix)) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(pkg) = name.strip_suffix(".json") {
                if let Some(record) = read_record(prefix, pkg) {
                    out.push(record);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The stamped payload files of a record: how many
/// real files the package put down. The empty-payload
/// judgment compares this against the index's
/// Installed-Size.
pub fn payload_file_count(record: &PackageRecord) -> usize {
    record.files.len()
}

/// The recorded paths of one package that are no
/// longer on disk: the honest broken test.
pub fn missing_files(prefix: &Path, record: &PackageRecord) -> Vec<String> {
    record
        .files
        .iter()
        .map(|f| f.path.clone())
        .filter(|rel| std::fs::symlink_metadata(prefix.join(rel)).is_err())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_prefix(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pa-linux-env-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn meta(name: &str) -> PkgMeta {
        PkgMeta {
            name: name.to_owned(),
            version: "1.0".to_owned(),
            depends: vec![],
            filename: format!("pool/{name}.deb"),
            size: 10,
            sha256: "x".to_owned(),
            description: String::new(),
            installed_size_kb: 300,
        }
    }

    #[test]
    fn marker_and_records_round_trip_and_break_honestly() {
        let prefix = temp_prefix("roundtrip");
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/git"), b"elf-bytes").unwrap();
        std::os::unix::fs::symlink("../bin/git", prefix.join("bin/gitk")).unwrap();
        let record = record_package_files(
            &prefix,
            &meta("git"),
            &["bin/git".to_owned(), "bin/gitk".to_owned()],
        );
        assert!(record.complete);
        assert_eq!(payload_file_count(&record), 2);
        mark_installed(&prefix, "git");
        assert!(read_marker(&prefix).contains("git"));
        assert!(missing_files(&prefix, &record).is_empty());
        // Delete the binary: the record now calls it
        // broken even though the marker still claims
        // the package.
        std::fs::remove_file(prefix.join("bin/git")).unwrap();
        assert_eq!(missing_files(&prefix, &record), ["bin/git"]);
        unmark(&prefix, "git");
        assert!(read_marker(&prefix).is_empty());
        std::fs::remove_dir_all(&prefix).ok();
    }

    #[test]
    fn the_abi_record_round_trips_and_survives_mark_and_unmark() {
        let prefix = temp_prefix("abi");
        assert_eq!(marker_abi(&prefix), None);
        mark_installed(&prefix, "bash");
        record_marker_abi(&prefix, "aarch64");
        assert_eq!(marker_abi(&prefix), Some("aarch64".to_owned()));
        // The abi line is metadata, never a package name.
        assert_eq!(read_marker(&prefix), BTreeSet::from(["bash".to_owned()]));
        // Marking and unmarking rewrite the marker; the
        // abi record must survive both.
        mark_installed(&prefix, "git");
        assert_eq!(marker_abi(&prefix), Some("aarch64".to_owned()));
        unmark(&prefix, "git");
        assert_eq!(marker_abi(&prefix), Some("aarch64".to_owned()));
        assert_eq!(read_marker(&prefix), BTreeSet::from(["bash".to_owned()]));
        std::fs::remove_dir_all(&prefix).ok();
    }
}

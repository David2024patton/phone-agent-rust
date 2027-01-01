//! Fetching the index and the package files: the
//! port of the original's fetchIndex and
//! downloadPoolFile.
//!
//! The index is fetched from the official hosts in
//! order until one answers. A package file is
//! fetched from the ranked hosts in turn; every file
//! is SHA-256 verified against the index as it lands,
//! and a mismatch or a failed download deletes the
//! partial file and moves to the next host. Without
//! a checksum, only the official hosts are trusted.

use std::path::{Path, PathBuf};

use crate::config::LinuxEnvConfig;
use crate::http::Fetcher;
use crate::index::index_url;

/// Fetch the package index text from the official
/// hosts, in order. The first host that answers wins;
/// when none does, the last failure is the error.
pub fn fetch_index_text(fetcher: &dyn Fetcher, config: &LinuxEnvConfig) -> Result<String, String> {
    let mut failure: Option<String> = None;
    for base in &config.official_hosts {
        match fetcher.fetch_text(&index_url(base, &config.abi)) {
            Ok(text) => return Ok(text),
            Err(e) => failure = Some(e),
        }
    }
    Err(failure.unwrap_or_else(|| "Could not reach the package repository".to_owned()))
}

/// Validate an index Filename field before it becomes
/// a URL or a local path. The index is a network
/// response, so the field is untrusted: it must stay
/// inside the repository pool and name a .deb. Returns
/// the file's base name. The port of the original's
/// guard in installLocked and downloadPackageDeb.
pub fn validate_pool_filename(field: &str) -> Result<String, String> {
    let base = field.rsplit('/').next().unwrap_or("");
    let bad = field.starts_with('/')
        || field.contains('\\')
        || field
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
        || !base.ends_with(".deb");
    if bad {
        return Err(format!("Unsafe package filename in the index: {field}"));
    }
    Ok(base.to_owned())
}

/// Download one package file into `dest`, verified
/// against `expected_sha256` (an empty checksum means
/// only the official hosts are trusted). Hosts come
/// from the ranked order, capped at the config's
/// per-package host limit. `on_verifying` fires when
/// a download completes and its checksum is about to
/// be compared; `on_progress` rides the download.
#[allow(clippy::too_many_arguments)]
pub fn download_pool_file(
    fetcher: &dyn Fetcher,
    config: &LinuxEnvConfig,
    ranked_hosts: &[String],
    file_field: &str,
    dest: &Path,
    expected_sha256: &str,
    on_verifying: &mut dyn FnMut(),
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    validate_pool_filename(file_field)?;
    let mut hosts: Vec<String> = if expected_sha256.is_empty() {
        ranked_hosts
            .iter()
            .filter(|h| config.official_hosts.contains(h))
            .cloned()
            .collect()
    } else {
        ranked_hosts.to_vec()
    };
    if hosts.is_empty() {
        hosts = config.official_hosts.clone();
    }
    hosts.truncate(config.max_download_hosts.max(1));
    let mut failure: Option<String> = None;
    for host in &hosts {
        let url = format!("{}/{}", host.trim_end_matches('/'), file_field);
        match fetcher.download(&url, dest, on_progress) {
            Ok((_bytes, actual)) => {
                on_verifying();
                if !expected_sha256.is_empty() && !actual.eq_ignore_ascii_case(expected_sha256) {
                    let _ = std::fs::remove_file(dest);
                    failure = Some(format!(
                        "Checksum mismatch for {}",
                        dest.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    ));
                    continue;
                }
                return Ok(dest.to_path_buf());
            }
            Err(e) => {
                let _ = std::fs::remove_file(dest);
                failure = Some(e);
            }
        }
    }
    Err(failure.unwrap_or_else(|| format!("Could not download {file_field}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// A fetcher that serves canned downloads per URL
    /// and records the URLs it was asked for.
    type Canned = Result<(u64, String), String>;

    struct FakeFetcher {
        downloads: Mutex<HashMap<String, Canned>>,
        asked: Mutex<Vec<String>>,
    }

    impl Fetcher for FakeFetcher {
        fn fetch_text(&self, _url: &str) -> Result<String, String> {
            Err("not used".to_owned())
        }
        fn probe_ms(&self, _url: &str) -> Option<u64> {
            None
        }
        fn download(
            &self,
            url: &str,
            dest: &Path,
            on_progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<(u64, String), String> {
            self.asked.lock().unwrap().push(url.to_owned());
            let canned = self
                .downloads
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .unwrap_or_else(|| Err("no such url".to_owned()))?;
            std::fs::write(dest, b"deb-bytes").unwrap();
            on_progress(9, Some(9));
            Ok(canned)
        }
    }

    fn config() -> LinuxEnvConfig {
        LinuxEnvConfig {
            official_hosts: vec!["https://off".to_owned()],
            ..LinuxEnvConfig::default()
        }
    }

    #[test]
    fn filename_guard_rejects_traversal() {
        assert!(validate_pool_filename("pool/main/b/bash/bash_1_aarch64.deb").is_ok());
        assert!(validate_pool_filename("../evil.deb").is_err());
        assert!(validate_pool_filename("/abs/path.deb").is_err());
        assert!(validate_pool_filename("pool//x.deb").is_err());
        assert!(validate_pool_filename("pool/x.tar").is_err());
        assert!(validate_pool_filename("pool\\x.deb").is_err());
    }

    #[test]
    fn checksum_mismatch_moves_to_the_next_host() {
        let dir = std::env::temp_dir().join(format!("pa-linux-env-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("bash.deb");
        let mut downloads = HashMap::new();
        downloads.insert(
            "https://m1/pool/bash.deb".to_owned(),
            Ok((9, "wrong".to_owned())),
        );
        downloads.insert(
            "https://off/pool/bash.deb".to_owned(),
            Ok((9, "right".to_owned())),
        );
        let fetcher = FakeFetcher {
            downloads: Mutex::new(downloads),
            asked: Mutex::new(Vec::new()),
        };
        let out = download_pool_file(
            &fetcher,
            &config(),
            &["https://m1".to_owned(), "https://off".to_owned()],
            "pool/bash.deb",
            &dest,
            "right",
            &mut || {},
            &mut |_, _| {},
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(fetcher.asked.lock().unwrap().len(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_checksum_trusts_officials_only() {
        let dir = std::env::temp_dir().join(format!("pa-linux-env-dl2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("bash.deb");
        let mut downloads = HashMap::new();
        downloads.insert(
            "https://off/pool/bash.deb".to_owned(),
            Ok((9, "anything".to_owned())),
        );
        let fetcher = FakeFetcher {
            downloads: Mutex::new(downloads),
            asked: Mutex::new(Vec::new()),
        };
        let out = download_pool_file(
            &fetcher,
            &config(),
            &["https://m1".to_owned(), "https://off".to_owned()],
            "pool/bash.deb",
            &dest,
            "",
            &mut || {},
            &mut |_, _| {},
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(
            fetcher.asked.lock().unwrap().as_slice(),
            ["https://off/pool/bash.deb"]
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

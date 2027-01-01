//! The install preview: what an install WOULD do,
//! computed without installing anything (0.36.143,
//! environment series part C).
//!
//! The package install approval ask is fed by this:
//! the card names the packages being installed, the
//! full list when the closure adds dependencies, the
//! download size from the index, and where the files
//! land. The preview resolves the closure from the
//! index and reads the marker for what is already
//! usable; it downloads nothing and writes nothing.
//!
//! The preview never blocks the ask. When the index
//! cannot be read, the preview carries the requested
//! names alone with `index_available` false, and the
//! card lines say the list and size are not shown:
//! absence of detail is stated, never papered over.

use crate::closure::{resolve_closure, unknown_names};
use crate::manager::LinuxEnvManager;

/// One install, previewed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPreview {
    /// The names the caller asked for, in call order.
    pub requested: Vec<String>,
    /// The packages an install would actually fetch
    /// and unpack: the dependency closure minus what
    /// is already installed and whole, in install
    /// order, each with its download size in bytes
    /// from the index.
    pub to_install: Vec<(String, u64)>,
    /// The to-install names that are not in
    /// `requested`: the dependencies coming with them.
    pub dependencies: Vec<String>,
    /// Requested names already installed and whole:
    /// an install would leave them alone.
    pub already_installed: Vec<String>,
    /// Requested names the index does not carry.
    pub unknown: Vec<String>,
    /// The total download size of `to_install`, in
    /// bytes, from the index.
    pub download_bytes: u64,
    /// Whether the index could be read. When false,
    /// the closure fields are empty and only the
    /// requested names are known.
    pub index_available: bool,
    /// Whether the environment's core set is usable
    /// right now. When false, the install cannot run
    /// until the environment is set up (the in-run
    /// environment request's job, a different surface
    /// from the approval ask).
    pub env_ready: bool,
    /// Where the files land: the prefix path, as text.
    pub prefix: String,
}

impl LinuxEnvManager {
    /// Preview an install of `wanted`: resolve the
    /// closure against the index and the marker,
    /// without downloading or writing anything.
    pub fn install_preview(&self, wanted: &[String]) -> InstallPreview {
        let prefix = self.prefix();
        let status = self.status();
        let usable: std::collections::BTreeSet<&String> = status
            .installed
            .iter()
            .filter(|name| !status.broken.contains(name))
            .collect();
        let already_installed: Vec<String> = wanted
            .iter()
            .filter(|name| usable.contains(name))
            .cloned()
            .collect();
        let base = InstallPreview {
            requested: wanted.to_vec(),
            to_install: Vec::new(),
            dependencies: Vec::new(),
            already_installed,
            unknown: Vec::new(),
            download_bytes: 0,
            index_available: false,
            env_ready: status.missing_core.is_empty(),
            prefix: prefix.to_string_lossy().into_owned(),
        };
        let Ok(index) = self.index(false) else {
            return base;
        };
        let closure = resolve_closure(&index, wanted);
        let to_install: Vec<(String, u64)> = closure
            .iter()
            .filter(|meta| !usable.contains(&meta.name))
            .map(|meta| (meta.name.clone(), meta.size))
            .collect();
        let dependencies: Vec<String> = to_install
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| !wanted.contains(name))
            .collect();
        let download_bytes = to_install.iter().map(|(_, size)| size).sum();
        InstallPreview {
            to_install,
            dependencies,
            unknown: unknown_names(&index, wanted),
            download_bytes,
            index_available: true,
            ..base
        }
    }
}

/// A byte count in plain words for the card: bytes
/// under a kilobyte as-is, then KB, MB, GB with one
/// decimal where the unit is not whole.
pub fn human_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes < KB {
        format!("{bytes} bytes")
    } else if bytes < MB {
        format!("{} KB", bytes / KB)
    } else if bytes < GB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    }
}

/// The approval card's lines for one preview, in the
/// order they read on the card. `reason` is the tool
/// call's own reason argument, shown when the caller
/// gave one (the original's card shows it too).
pub fn preview_lines(preview: &InstallPreview, reason: &str) -> Vec<String> {
    let mut lines = Vec::new();
    if !preview.requested.is_empty() {
        lines.push(format!(
            "Packages to install: {}",
            preview.requested.join(", ")
        ));
    }
    if !preview.dependencies.is_empty() {
        lines.push(format!(
            "Dependencies coming with them: {}",
            preview.dependencies.join(", ")
        ));
    }
    if !preview.already_installed.is_empty() {
        lines.push(format!(
            "Already installed: {}",
            preview.already_installed.join(", ")
        ));
    }
    if !preview.unknown.is_empty() {
        lines.push(format!(
            "Not in the repository: {}",
            preview.unknown.join(", ")
        ));
    }
    if preview.index_available {
        if preview.download_bytes > 0 {
            lines.push(format!(
                "Download size: about {}",
                human_bytes(preview.download_bytes)
            ));
        }
    } else {
        lines.push(
            "The package list could not be read, so the dependency list and download size are not shown."
                .to_owned(),
        );
    }
    lines.push(format!("Files land in: {}", preview.prefix));
    if !preview.env_ready {
        lines.push(
            "The Linux environment is not set up yet, so this install cannot run until it is."
                .to_owned(),
        );
    }
    let reason = reason.trim();
    if !reason.is_empty() {
        lines.push(format!("Reason: {reason}"));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LinuxEnvConfig;
    use crate::http::Fetcher;
    use crate::store;
    use std::collections::BTreeSet;
    use std::sync::Arc;

    /// A fetcher serving one canned index; downloads
    /// are never reached by a preview.
    struct IndexOnlyFetcher {
        index_text: String,
    }

    impl Fetcher for IndexOnlyFetcher {
        fn fetch_text(&self, _url: &str) -> Result<String, String> {
            Ok(self.index_text.clone())
        }
        fn probe_ms(&self, _url: &str) -> Option<u64> {
            Some(1)
        }
        fn download(
            &self,
            _url: &str,
            _dest: &std::path::Path,
            _on_progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<(u64, String), String> {
            Err("a preview never downloads".to_owned())
        }
    }

    struct FailingFetcher;

    impl Fetcher for FailingFetcher {
        fn fetch_text(&self, _url: &str) -> Result<String, String> {
            Err("offline".to_owned())
        }
        fn probe_ms(&self, _url: &str) -> Option<u64> {
            None
        }
        fn download(
            &self,
            _url: &str,
            _dest: &std::path::Path,
            _on_progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<(u64, String), String> {
            Err("offline".to_owned())
        }
    }

    const INDEX: &str = "\
Package: jq
Version: 1.7.1
Depends: libjq, oniguruma
Filename: pool/jq.deb
Size: 100000
SHA256: aaaa
Description: command-line JSON processor
Installed-Size: 400

Package: libjq
Version: 1.7.1
Filename: pool/libjq.deb
Size: 200000
SHA256: bbbb
Description: JSON library
Installed-Size: 800

Package: oniguruma
Version: 6.9.9
Filename: pool/oniguruma.deb
Size: 50000
SHA256: cccc
Description: regex library
Installed-Size: 200
";

    fn manager_with(fetcher: Arc<dyn Fetcher>, tag: &str) -> (LinuxEnvManager, std::path::PathBuf) {
        let root =
            std::env::temp_dir().join(format!("pa-linux-env-preview-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config = LinuxEnvConfig {
            files_root: root.clone(),
            temp_root: root.join("env-tmp"),
            core_packages: vec!["bash".to_owned()],
            full_extra_packages: vec![],
            ..LinuxEnvConfig::default()
        };
        (LinuxEnvManager::new(config, fetcher), root)
    }

    #[test]
    fn preview_resolves_the_closure_and_the_size() {
        let (manager, root) = manager_with(
            Arc::new(IndexOnlyFetcher {
                index_text: INDEX.to_owned(),
            }),
            "closure",
        );
        let preview = manager.install_preview(&["jq".to_owned()]);
        assert!(preview.index_available);
        let names: Vec<&str> = preview
            .to_install
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ["libjq", "oniguruma", "jq"]);
        assert_eq!(preview.dependencies, ["libjq", "oniguruma"]);
        assert_eq!(preview.download_bytes, 350_000);
        assert!(preview.unknown.is_empty());
        assert!(preview.already_installed.is_empty());
        // bash is a core package and not installed, so
        // the environment does not read ready.
        assert!(!preview.env_ready);
        let lines = preview_lines(&preview, "needed for the JSON step");
        assert!(lines[0].contains("Packages to install: jq"), "{lines:?}");
        assert!(lines
            .iter()
            .any(|l| l.contains("Dependencies coming with them: libjq, oniguruma")));
        assert!(lines.iter().any(|l| l.starts_with("Download size: about")));
        assert!(lines.iter().any(|l| l.starts_with("Files land in:")));
        assert!(lines
            .iter()
            .any(|l| l.contains("environment is not set up yet")));
        assert!(lines
            .iter()
            .any(|l| l == "Reason: needed for the JSON step"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn preview_skips_what_is_already_installed_and_names_unknowns() {
        let (manager, root) = manager_with(
            Arc::new(IndexOnlyFetcher {
                index_text: INDEX.to_owned(),
            }),
            "installed",
        );
        let prefix = manager.prefix();
        let mut names = BTreeSet::new();
        names.insert("libjq".to_owned());
        store::write_marker(&prefix, &names);
        let preview = manager.install_preview(&["jq".to_owned(), "nosuchpkg".to_owned()]);
        let to_install: Vec<&str> = preview
            .to_install
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(to_install, ["oniguruma", "jq"]);
        assert_eq!(preview.unknown, ["nosuchpkg"]);
        // libjq is usable already, so it is neither
        // downloaded nor listed as a dependency.
        assert_eq!(preview.download_bytes, 150_000);
        assert!(!preview.dependencies.contains(&"libjq".to_owned()));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn preview_without_an_index_still_names_the_request() {
        let (manager, root) = manager_with(Arc::new(FailingFetcher), "noindex");
        let preview = manager.install_preview(&["jq".to_owned()]);
        assert!(!preview.index_available);
        assert_eq!(preview.requested, ["jq"]);
        assert!(preview.to_install.is_empty());
        let lines = preview_lines(&preview, "");
        assert!(lines
            .iter()
            .any(|l| l.contains("package list could not be read")));
        assert!(lines.iter().any(|l| l.starts_with("Files land in:")));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn human_bytes_reads_plainly() {
        assert_eq!(human_bytes(512), "512 bytes");
        assert_eq!(human_bytes(2048), "2 KB");
        assert_eq!(human_bytes(3_500_000), "3.3 MB");
        assert_eq!(human_bytes(2_147_483_648), "2.0 GB");
    }
}

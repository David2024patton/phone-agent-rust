//! The environment manager: the port of the
//! original's LinuxEnvironmentManager, scoped to the
//! study's part A. One install routine behind every
//! door (first-run, Settings, the chat sheet, the
//! in-run request), the index with its process-life
//! cache, search, status, update, the start-of-app
//! repair, and uninstall.
//!
//! Not ported, by the study's own scoping: the
//! Android build toolchain repair (a different
//! feature) and the removal-protection requirement
//! registry (the study's v1 state is the marker plus
//! the file records). Part B added the execution
//! road beside this manager (crate::exec,
//! crate::shims, crate::deploy); the manager owns
//! the staging freshness those modules read (an
//! install or a repair drops the staging marker).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use crate::closure::resolve_closure;
use crate::config::LinuxEnvConfig;
use crate::download::{download_pool_file, fetch_index_text, validate_pool_filename};
use crate::envmap;
use crate::extract::extract_deb;
use crate::http::Fetcher;
use crate::index::{parse_index, search_index, PackageIndex, PkgMeta};
use crate::mirrors::{now_ms, rank_hosts, rank_is_fresh, MirrorRank};
use crate::repairs;
use crate::status::{self, EnvStatus};
use crate::store;

/// Where an install stands, the phases the doors
/// render. The port of PackageInstallPhase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallPhase {
    /// Queued, nothing fetched yet.
    Waiting,
    /// The index and the closure are being worked
    /// out.
    Resolving,
    /// A package file is coming down.
    Downloading,
    /// A downloaded file's checksum is being
    /// compared.
    Verifying,
    /// A package is being extracted.
    Unpacking,
    /// Records and the marker are being written.
    Configuring,
}

impl InstallPhase {
    /// The wire word for this phase.
    pub fn as_str(&self) -> &'static str {
        match self {
            InstallPhase::Waiting => "WAITING",
            InstallPhase::Resolving => "RESOLVING",
            InstallPhase::Downloading => "DOWNLOADING",
            InstallPhase::Verifying => "VERIFYING",
            InstallPhase::Unpacking => "UNPACKING",
            InstallPhase::Configuring => "CONFIGURING",
        }
    }
}

/// One install progress snapshot, the port of
/// PackageInstallStatus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallStatus {
    /// The names the install was asked for.
    pub requested: Vec<String>,
    /// The current phase.
    pub phase: InstallPhase,
    /// The dependency-closed set being installed, in
    /// install order.
    pub packages: Vec<String>,
    /// Packages fully installed so far.
    pub completed: Vec<String>,
    /// The package the current phase is about.
    pub current_package: Option<String>,
    /// Bytes down for the current package.
    pub downloaded_bytes: u64,
    /// The current package's expected size, when
    /// known.
    pub total_bytes: Option<u64>,
}

impl InstallStatus {
    /// A fresh status for one request.
    pub fn new(requested: Vec<String>) -> Self {
        Self {
            requested,
            phase: InstallPhase::Waiting,
            packages: Vec::new(),
            completed: Vec::new(),
            current_package: None,
            downloaded_bytes: 0,
            total_bytes: None,
        }
    }
}

/// The manager: one config, one fetcher, the index
/// and ranking caches, and the install lock (the
/// original's installMutex: installs never overlap).
pub struct LinuxEnvManager {
    config: LinuxEnvConfig,
    fetcher: Arc<dyn Fetcher>,
    index_cache: Mutex<Option<PackageIndex>>,
    rank_cache: Mutex<Option<MirrorRank>>,
    install_lock: Mutex<()>,
}

impl LinuxEnvManager {
    /// Build a manager over a config and a fetcher.
    pub fn new(config: LinuxEnvConfig, fetcher: Arc<dyn Fetcher>) -> Self {
        Self {
            config,
            fetcher,
            index_cache: Mutex::new(None),
            rank_cache: Mutex::new(None),
            install_lock: Mutex::new(()),
        }
    }

    /// The config this manager runs under.
    pub fn config(&self) -> &LinuxEnvConfig {
        &self.config
    }

    /// The environment prefix.
    pub fn prefix(&self) -> PathBuf {
        self.config.prefix()
    }

    /// The parsed repository index, cached for the
    /// life of the process unless `force_refresh`.
    pub fn index(&self, force_refresh: bool) -> Result<PackageIndex, String> {
        {
            let cache = self.index_cache.lock().unwrap();
            if !force_refresh {
                if let Some(index) = &*cache {
                    return Ok(index.clone());
                }
            }
        }
        let text = fetch_index_text(self.fetcher.as_ref(), &self.config)?;
        let map = parse_index(&text);
        *self.index_cache.lock().unwrap() = Some(map.clone());
        Ok(map)
    }

    /// Search the index by name or description, the
    /// original's ranking. A failed index fetch reads
    /// as no matches, like the original.
    pub fn search(&self, query: &str) -> Vec<PkgMeta> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let Ok(index) = self.index(false) else {
            return Vec::new();
        };
        search_index(&index, &q)
    }

    /// The environment's status. Closures for the
    /// missing lists are resolved from the cached
    /// index when one is already in memory; without
    /// it the bare set names stand in (a status read
    /// never forces a network fetch).
    pub fn status(&self) -> EnvStatus {
        let (core, full) = {
            let cache = self.index_cache.lock().unwrap();
            match &*cache {
                Some(index) => (
                    resolve_closure(index, &self.config.core_packages)
                        .iter()
                        .map(|m| m.name.clone())
                        .collect(),
                    resolve_closure(index, &self.config.full_packages())
                        .iter()
                        .map(|m| m.name.clone())
                        .collect(),
                ),
                None => (
                    self.config.core_packages.clone(),
                    self.config.full_packages(),
                ),
            }
        };
        status::compute_status(&self.prefix(), &core, &full, Some(&self.config.abi))
    }

    /// The ranked download hosts, probed when the
    /// cached ranking is absent or stale.
    fn ranked_hosts(&self) -> Vec<String> {
        let now = now_ms();
        {
            let cache = self.rank_cache.lock().unwrap();
            if let Some(rank) = &*cache {
                if rank_is_fresh(rank, &self.config, now) {
                    return rank.order.clone();
                }
            }
        }
        let rank = rank_hosts(self.fetcher.as_ref(), &self.config, now);
        let order = rank.order.clone();
        *self.rank_cache.lock().unwrap() = Some(rank);
        order
    }

    /// Install the wanted packages and everything
    /// they depend on. The one install routine behind
    /// every door. Progress snapshots go to
    /// `on_progress` as the work moves.
    pub fn install(
        &self,
        wanted: &[String],
        on_progress: &(dyn Fn(&InstallStatus) + Sync),
    ) -> Result<(), String> {
        on_progress(&InstallStatus::new(wanted.to_vec()));
        let _guard = self.install_lock.lock().unwrap();
        // Packages marked installed that left no
        // payload behind are un-marked first, so the
        // locked install downloads them again.
        if let Ok(index) = self.index(false) {
            let empty = status::empty_payload_packages(
                &self.prefix(),
                wanted,
                |name| index.get(name).map(|m| m.installed_size_kb),
                self.config.min_payload_kb,
            );
            for name in &empty {
                store::unmark(&self.prefix(), name);
            }
        }
        if status::abi_mismatch(&self.prefix(), &self.config.abi) {
            // A prefix provisioned for another
            // architecture (0.36.143): every marked
            // package is unusable on this device even
            // though its files are present, so the
            // marks come off and the install below
            // downloads this device's packages.
            for name in store::read_marker(&self.prefix()) {
                store::unmark(&self.prefix(), &name);
            }
        }
        let marker = store::read_marker(&self.prefix());
        let broken = status::broken_packages(&self.prefix(), true);
        let ready = !marker.is_empty() && broken.is_empty();
        if ready
            && wanted
                .iter()
                .all(|name| marker.contains(name) && !broken.contains(name))
        {
            return Ok(());
        }
        self.install_locked(wanted, on_progress)
    }

    /// The locked install body.
    fn install_locked(
        &self,
        wanted: &[String],
        on_progress: &(dyn Fn(&InstallStatus) + Sync),
    ) -> Result<(), String> {
        let prefix = self.prefix();
        let progress = Arc::new(Mutex::new(InstallStatus::new(wanted.to_vec())));
        let publish = |progress: &Arc<Mutex<InstallStatus>>| {
            let snapshot = progress.lock().unwrap().clone();
            on_progress(&snapshot);
        };
        {
            let mut p = progress.lock().unwrap();
            p.phase = InstallPhase::Resolving;
        }
        publish(&progress);
        let index = self.index(false)?;
        let broken_now = status::broken_packages(&prefix, true);
        let already: BTreeSet<String> = store::read_marker(&prefix)
            .into_iter()
            .filter(|name| !broken_now.contains(name))
            .collect();
        let unknown: Vec<&String> = wanted
            .iter()
            .filter(|name| !index.contains_key(*name))
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "Unknown package(s): {}. Not found in repository.",
                unknown
                    .iter()
                    .map(|n| n.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let closure: Vec<PkgMeta> = resolve_closure(&index, wanted)
            .into_iter()
            .filter(|meta| !already.contains(&meta.name))
            .collect();
        {
            let mut p = progress.lock().unwrap();
            p.packages = closure.iter().map(|m| m.name.clone()).collect();
        }
        publish(&progress);
        if closure.is_empty() {
            for name in wanted {
                store::mark_installed(&prefix, name);
            }
            // The provision is confirmed on this device:
            // record its abi in the marker (0.36.143).
            store::record_marker_abi(&prefix, &self.config.abi);
            return Ok(());
        }
        // The index is a network response, so its
        // Filename fields are untrusted: validate all
        // of them before any download starts.
        let downloads_dir = store::downloads_dir(&self.config.files_root);
        std::fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("Could not create the download folder: {e}"))?;
        let mut staged: Vec<PathBuf> = Vec::new();
        for meta in &closure {
            let base = validate_pool_filename(&meta.filename)?;
            staged.push(downloads_dir.join(base));
        }
        let hosts = self.ranked_hosts();
        let deployed = self.config.deployed_prefix();
        let results = run_downloads(
            self.fetcher.clone(),
            &self.config,
            &hosts,
            &closure,
            &staged,
            &progress,
            on_progress,
        );
        for (i, meta) in closure.iter().enumerate() {
            results[i].as_ref().map_err(|e| e.clone())?;
            {
                let mut p = progress.lock().unwrap();
                p.phase = InstallPhase::Unpacking;
                p.current_package = Some(meta.name.clone());
            }
            publish(&progress);
            let installed_paths = extract_deb(&staged[i], &prefix, &deployed)?;
            {
                let mut p = progress.lock().unwrap();
                p.phase = InstallPhase::Configuring;
            }
            publish(&progress);
            let record = store::record_package_files(&prefix, meta, &installed_paths);
            let _ = std::fs::remove_file(&staged[i]);
            if meta.installed_size_kb >= self.config.min_payload_kb
                && store::payload_file_count(&record) == 0
            {
                return Err(format!(
                    "{} unpacked no files (the repository lists {} KB). Try the install again.",
                    meta.name, meta.installed_size_kb
                ));
            }
            store::mark_installed(&prefix, &meta.name);
            {
                let mut p = progress.lock().unwrap();
                p.completed.push(meta.name.clone());
            }
            publish(&progress);
        }
        self.ensure_ca_bundle();
        for dir in ["home", "tmp", "etc/termux"] {
            let _ = std::fs::create_dir_all(prefix.join(dir));
        }
        for name in wanted {
            store::mark_installed(&prefix, name);
        }
        // The provision landed on this device: record
        // its abi in the marker (0.36.143), so a prefix
        // later read on another architecture reports
        // broken instead of Ready.
        store::record_marker_abi(&prefix, &self.config.abi);
        {
            let mut p = progress.lock().unwrap();
            p.phase = InstallPhase::Configuring;
            p.current_package = None;
        }
        publish(&progress);
        // The tree changed under any staged copy: the
        // next stage re-packs instead of trusting the
        // old tarball (the deploy tag would catch a
        // set change, but a same-set reinstall changes
        // bytes too).
        drop_staging_marker(&self.config);
        Ok(())
    }

    /// Materialize etc/tls/cacert.pem, the path the
    /// TLS environment variables point at. The live
    /// ca-certificates package ships the bundle as
    /// etc/tls/cert.pem only; the original app
    /// materialized cacert.pem from a bundled asset,
    /// this build copies the package's own bundle
    /// instead, so the bytes still come from the
    /// repository. The copy joins ca-certificates'
    /// file record, so the records stay truthful and
    /// the proof check (which names cacert.pem)
    /// passes on what is really on disk.
    fn ensure_ca_bundle(&self) {
        let prefix = self.prefix();
        let tls = prefix.join("etc/tls");
        let cert = tls.join("cert.pem");
        let bundle = tls.join("cacert.pem");
        if cert.is_file() && !bundle.exists() && std::fs::copy(&cert, &bundle).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&bundle, std::fs::Permissions::from_mode(0o644));
            }
        }
        if bundle.is_file() {
            store::note_extra_file(&prefix, "ca-certificates", "etc/tls/cacert.pem");
        }
    }

    /// Update: un-mark the broken packages and install
    /// the full set plus them, the original's
    /// updateEnvironment.
    pub fn update(&self, on_progress: &(dyn Fn(&InstallStatus) + Sync)) -> Result<(), String> {
        let broken = status::broken_packages(&self.prefix(), true);
        for name in &broken {
            store::unmark(&self.prefix(), name);
        }
        let mut wanted = self.config.full_packages();
        for name in broken {
            if !wanted.contains(&name) {
                wanted.push(name);
            }
        }
        self.install(&wanted, on_progress)
    }

    /// The start-of-app repair, the port of
    /// repairIfNeeded: ensure the gitconfig, relink
    /// and re-patch the tree, and reinstall packages
    /// whose proof files are gone. Returns a summary
    /// sentence when anything changed, None when the
    /// tree was already healthy or nothing is
    /// installed. A failed or network-less heal never
    /// demotes a ready environment: the summary says
    /// the toolchain is still incomplete and the next
    /// launch retries.
    ///
    /// One deliberate narrowing against the original:
    /// the heal reinstalls broken packages only. The
    /// original also finished any missing full-set
    /// package at start, because its first run always
    /// installed the full set; this build's doors
    /// offer a core-only install, so a start-time heal
    /// must not silently download the rest of the full
    /// set. Finishing a set is the doors' and
    /// update()'s job.
    pub fn repair(&self) -> Option<String> {
        let prefix = self.prefix();
        let _ = envmap::ensure_gitconfig(&self.config);
        if !store::marker_path(&prefix).exists() {
            return None;
        }
        let report = repairs::repair_tree(&prefix, &self.config.deployed_prefix());
        // Proof-only broken check at start: a package
        // that fails only the recorded-file check is
        // repaired when someone asks for it, never by
        // a silent download at launch. A wrong-arch
        // prefix (0.36.143) is the exception: every
        // marked package is unusable here, so the
        // whole marked set is the broken set.
        let mut broken = status::broken_packages(&prefix, false);
        if status::abi_mismatch(&prefix, &self.config.abi) {
            broken = store::read_marker(&prefix).into_iter().collect();
        }
        let mut heal_note: Option<String> = None;
        if !broken.is_empty() {
            for name in &broken {
                store::unmark(&prefix, name);
            }
            let _ = self.install(&broken, &|_| {});
            let still_broken: Vec<String> = status::broken_packages(&prefix, false)
                .into_iter()
                .filter(|name| broken.contains(name))
                .collect();
            heal_note = Some(if still_broken.is_empty() {
                format!("restored toolchain (reinstalled {})", broken.join(", "))
            } else {
                format!(
                    "toolchain still incomplete ({}); will retry on next launch",
                    still_broken.join(", ")
                )
            });
        }
        if report.is_empty() && heal_note.is_none() {
            return None;
        }
        // The repair changed prefix content without
        // necessarily changing the package set: drop
        // the staging marker so the next shell-tier
        // stage re-packs instead of trusting the stale
        // tarball, the original's repair behavior.
        drop_staging_marker(&self.config);
        let mut parts: Vec<String> = Vec::new();
        if report.relinked > 0 {
            parts.push(format!("relinked {} dangling symlinks", report.relinked));
        }
        if report.wrappers_removed > 0 {
            parts.push(format!(
                "removed {} dead Termux shim(s) shadowing system binaries",
                report.wrappers_removed
            ));
        }
        if report.shebangs_rewritten > 0 {
            parts.push(format!(
                "rewrote {} Termux shebang(s) into the deployed prefix",
                report.shebangs_rewritten
            ));
        }
        if report.git_files_patched > 0 {
            parts.push(format!(
                "patched {} git binary(ies) with a working shell path",
                report.git_files_patched
            ));
        }
        if let Some(note) = heal_note {
            parts.push(note);
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("; "))
        }
    }

    /// Remove the whole environment: the prefix tree
    /// and the staged downloads.
    pub fn uninstall(&self) -> Result<(), String> {
        let _guard = self.install_lock.lock().unwrap();
        let prefix = self.prefix();
        if prefix.exists() {
            std::fs::remove_dir_all(&prefix)
                .map_err(|e| format!("Could not remove the full toolchain: {e}"))?;
        }
        if prefix.exists() {
            return Err("Could not remove the full toolchain.".to_owned());
        }
        let downloads = store::downloads_dir(&self.config.files_root);
        if downloads.exists() {
            let _ = std::fs::remove_dir_all(&downloads);
        }
        Ok(())
    }

    /// The process environment map for this prefix.
    pub fn process_env(&self) -> Vec<(String, String)> {
        envmap::process_env(&self.config)
    }

    /// The execution invocation for one command
    /// string on the app-uid tier, or None when the
    /// environment cannot execute (no bash in the
    /// prefix). The road itself lives in crate::exec;
    /// this is the manager-shaped door onto it.
    pub fn invocation_for(&self, command: &str) -> Option<crate::exec::Invocation> {
        crate::exec::invocation_for(&self.config, command)
    }

    /// Stage the prefix for the shell tier (the
    /// deployed copy's tarball), the core's own
    /// machinery in crate::deploy.
    pub fn stage_for_shell(&self) -> Result<Option<crate::deploy::StageOutcome>, String> {
        crate::deploy::stage(&self.config)
    }

    /// The tag a deployed copy must carry to be
    /// trusted right now, or None when staging is
    /// behind the installed set.
    pub fn deployed_tag(&self) -> Option<String> {
        crate::deploy::deployed_tag(&self.config)
    }
}

/// Drop the staging marker, so the next stage
/// re-packs the tree: installs and repairs change
/// bytes the package-set hash cannot see.
fn drop_staging_marker(config: &LinuxEnvConfig) {
    let _ = std::fs::remove_file(crate::deploy::staging_marker(config));
}

/// Run the closure's downloads a bounded number at a
/// time, ahead of the installer, and return each
/// package's result in closure order. Extraction is
/// the caller's, strictly in order; this only moves
/// bytes. Progress publishes only for the package the
/// installer is currently waiting on (the head), so a
/// progress card reads one package at a time, the
/// original's rule.
#[allow(clippy::too_many_arguments)]
fn run_downloads(
    fetcher: Arc<dyn Fetcher>,
    config: &LinuxEnvConfig,
    hosts: &[String],
    closure: &[PkgMeta],
    staged: &[PathBuf],
    progress: &Arc<Mutex<InstallStatus>>,
    on_progress: &(dyn Fn(&InstallStatus) + Sync),
) -> Vec<Result<(), String>> {
    let head = Arc::new((Mutex::new(0usize), Condvar::new()));
    let gate = Arc::new(Gate::new(config.parallel_downloads.max(1)));
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (i, meta) in closure.iter().enumerate() {
            let fetcher = fetcher.clone();
            let config = config.clone();
            let hosts = hosts.to_vec();
            let head = head.clone();
            let gate = gate.clone();
            let progress = progress.clone();
            let dest = staged[i].clone();
            let meta = meta.clone();
            handles.push(scope.spawn(move || {
                {
                    let (lock, cvar) = &*head;
                    let mut current = lock.lock().unwrap();
                    while i > *current + config.parallel_downloads.max(1) {
                        current = cvar.wait(current).unwrap();
                    }
                }
                gate.acquire();
                let name = meta.name.clone();
                let size = meta.size;
                let result = download_pool_file(
                    fetcher.as_ref(),
                    &config,
                    &hosts,
                    &meta.filename,
                    &dest,
                    &meta.sha256,
                    &mut {
                        let progress = progress.clone();
                        let head = head.clone();
                        let name = name.clone();
                        move || {
                            if *head.0.lock().unwrap() == i {
                                let snapshot = {
                                    let mut p = progress.lock().unwrap();
                                    p.phase = InstallPhase::Verifying;
                                    p.current_package = Some(name.clone());
                                    p.clone()
                                };
                                on_progress(&snapshot);
                            }
                        }
                    },
                    &mut {
                        let progress = progress.clone();
                        let head = head.clone();
                        let name = name.clone();
                        move |downloaded, total| {
                            if *head.0.lock().unwrap() == i {
                                let snapshot = {
                                    let mut p = progress.lock().unwrap();
                                    p.phase = InstallPhase::Downloading;
                                    p.current_package = Some(name.clone());
                                    p.downloaded_bytes = downloaded;
                                    p.total_bytes = total.or_else(|| (size > 0).then_some(size));
                                    p.clone()
                                };
                                on_progress(&snapshot);
                            }
                        }
                    },
                )
                .map(|_| ());
                gate.release();
                result
            }));
        }
        // Advance the head as the installer would: the
        // caller joins in order, so the head moves
        // when each handle is taken.
        let mut out = Vec::new();
        for (i, handle) in handles.into_iter().enumerate() {
            {
                let (lock, cvar) = &*head;
                *lock.lock().unwrap() = i;
                cvar.notify_all();
            }
            out.push(
                handle
                    .join()
                    .unwrap_or_else(|_| Err("A package download stopped unexpectedly".to_owned())),
            );
        }
        out
    })
}

/// A counting gate over scoped threads: at most
/// `permits` holders at once.
struct Gate {
    state: Mutex<usize>,
    cvar: Condvar,
    permits: usize,
}

impl Gate {
    fn new(permits: usize) -> Self {
        Self {
            state: Mutex::new(0),
            cvar: Condvar::new(),
            permits,
        }
    }

    fn acquire(&self) {
        let mut held = self.state.lock().unwrap();
        while *held >= self.permits {
            held = self.cvar.wait(held).unwrap();
        }
        *held += 1;
    }

    fn release(&self) {
        let mut held = self.state.lock().unwrap();
        *held = held.saturating_sub(1);
        self.cvar.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::hex;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    /// A fetcher that serves one canned index and
    /// canned .deb bytes keyed by file name.
    struct FakeFetcher {
        index_text: String,
        debs: std::collections::HashMap<String, Vec<u8>>,
    }

    impl Fetcher for FakeFetcher {
        fn fetch_text(&self, _url: &str) -> Result<String, String> {
            Ok(self.index_text.clone())
        }
        fn probe_ms(&self, _url: &str) -> Option<u64> {
            Some(1)
        }
        fn download(
            &self,
            url: &str,
            dest: &std::path::Path,
            on_progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<(u64, String), String> {
            let base = url.rsplit('/').next().unwrap_or("").to_owned();
            let bytes = self
                .debs
                .get(&base)
                .ok_or_else(|| format!("no canned deb for {base}"))?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(dest, bytes).unwrap();
            on_progress(bytes.len() as u64, Some(bytes.len() as u64));
            let mut hasher = Sha256::new();
            hasher.update(bytes);
            Ok((bytes.len() as u64, hex(&hasher.finalize())))
        }
    }

    fn ar_member(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut header = format!("{name:<16}").into_bytes();
        header.extend(format!("{:<12}", 0).bytes());
        header.extend(format!("{:<6}", 0).bytes());
        header.extend(format!("{:<6}", 0).bytes());
        header.extend(format!("{:<8}", 0o100644).bytes());
        header.extend(format!("{:<10}", data.len()).bytes());
        header.extend(b"`\n");
        out.extend(header);
        out.extend(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
        out
    }

    /// Build one .deb whose data.tar.gz holds the
    /// given (path, kind, bytes) entries rooted at the
    /// Termux payload path. Kind is "file" or
    /// "symlink" (bytes are the target then).
    fn build_deb(entries: &[(&str, &str, &[u8])]) -> Vec<u8> {
        let mut tar_bytes: Vec<u8> = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_bytes);
            for (path, kind, bytes) in entries {
                let mut header = tar::Header::new_gnu();
                header.set_size(if *kind == "symlink" {
                    0
                } else {
                    bytes.len() as u64
                });
                header.set_mode(0o755);
                if *kind == "symlink" {
                    header.set_entry_type(tar::EntryType::Symlink);
                    header
                        .set_link_name(String::from_utf8_lossy(bytes).into_owned())
                        .unwrap();
                } else {
                    header.set_entry_type(tar::EntryType::Regular);
                }
                header.set_cksum();
                // A symlink entry carries no body: its
                // bytes are the link target, which lives
                // in the header, not the data stream.
                let body: &[u8] = if *kind == "symlink" { &[] } else { bytes };
                builder.append_data(&mut header, path, body).unwrap();
            }
            builder.finish().unwrap();
        }
        let mut gz = Vec::new();
        {
            let mut encoder = flate2::write::GzEncoder::new(&mut gz, flate2::Compression::fast());
            encoder.write_all(&tar_bytes).unwrap();
            encoder.finish().unwrap();
        }
        let mut deb = b"!<arch>\n".to_vec();
        deb.extend(ar_member("debian-binary", b"2.0\n"));
        deb.extend(ar_member("data.tar.gz", &gz));
        deb
    }

    fn sha(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex(&hasher.finalize())
    }

    /// A two-package world: git (with a proof binary,
    /// a Termux-shebang script, and an absolute
    /// symlink) depending on libbase.
    fn fixture(tag: &str) -> (LinuxEnvManager, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("pa-linux-env-manager-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let git_deb = build_deb(&[
            (
                "./data/data/com.termux/files/usr/bin/git",
                "file",
                b"\x7fELF..../data/data/com.termux/files/usr/bin/sh\0pad",
            ),
            (
                "./data/data/com.termux/files/usr/libexec/git-core/git-remote-https",
                "file",
                b"#!/data/data/com.termux/files/usr/bin/sh\necho helper\n",
            ),
            (
                "./data/data/com.termux/files/usr/bin/gitk",
                "symlink",
                b"/data/data/com.termux/files/usr/bin/git",
            ),
        ]);
        let lib_deb = build_deb(&[(
            "./data/data/com.termux/files/usr/lib/libbase.so",
            "file",
            b"shared-library-bytes",
        )]);
        // The live ca-certificates shape: the bundle
        // ships as cert.pem only, no cacert.pem.
        let ca_deb = build_deb(&[(
            "./data/data/com.termux/files/usr/etc/tls/cert.pem",
            "file",
            b"-----BEGIN CERTIFICATE-----\nfake\n-----END CERTIFICATE-----\n",
        )]);
        let index_text = format!(
            "Package: git\nVersion: 2.0\nDepends: libbase\nFilename: pool/git.deb\nSize: {}\nSHA256: {}\nInstalled-Size: 300\nDescription: the git tool\n\nPackage: libbase\nVersion: 1.0\nFilename: pool/libbase.deb\nSize: {}\nSHA256: {}\nInstalled-Size: 300\nDescription: a base library\n\nPackage: ca-certificates\nVersion: 1.0\nFilename: pool/ca.deb\nSize: {}\nSHA256: {}\nInstalled-Size: 300\nDescription: the CA bundle\n",
            git_deb.len(),
            sha(&git_deb),
            lib_deb.len(),
            sha(&lib_deb),
            ca_deb.len(),
            sha(&ca_deb),
        );
        let mut debs = std::collections::HashMap::new();
        debs.insert("git.deb".to_owned(), git_deb);
        debs.insert("libbase.deb".to_owned(), lib_deb);
        debs.insert("ca.deb".to_owned(), ca_deb);
        let config = LinuxEnvConfig {
            files_root: root.clone(),
            temp_root: root.join("env-tmp"),
            core_packages: vec!["git".to_owned()],
            full_extra_packages: vec![],
            ..LinuxEnvConfig::default()
        };
        let manager = LinuxEnvManager::new(config, Arc::new(FakeFetcher { index_text, debs }));
        (manager, root)
    }

    #[test]
    fn install_repairs_break_and_self_heal_end_to_end() {
        let (manager, root) = fixture("e2e");
        let prefix = manager.prefix();
        let phases = Mutex::new(Vec::new());
        manager
            .install(&["git".to_owned()], &|status| {
                phases.lock().unwrap().push(status.phase);
            })
            .unwrap();
        let status = manager.status();
        assert_eq!(status.state, crate::status::EnvState::Ready);
        assert_eq!(status.installed, ["git", "libbase"]);
        assert!(phases.lock().unwrap().contains(&InstallPhase::Unpacking));
        // Repair 3: the git ELF no longer names the
        // Termux shell.
        let git_bytes = std::fs::read(prefix.join("bin/git")).unwrap();
        assert!(!String::from_utf8_lossy(&git_bytes).contains("com.termux"));
        assert!(String::from_utf8_lossy(&git_bytes).contains("/system/bin/sh"));
        // Repair 2: the helper script's shebang points
        // at the deployed prefix.
        let script =
            std::fs::read_to_string(prefix.join("libexec/git-core/git-remote-https")).unwrap();
        assert!(script.starts_with("#!/data/local/tmp/alpha83/"), "{script}");
        // Repair 1: the symlink is relative now.
        let target = std::fs::read_link(prefix.join("bin/gitk")).unwrap();
        assert_eq!(target.to_string_lossy(), "../bin/git");
        // Break it: the records and the proof agree it
        // is broken, not installed.
        std::fs::remove_file(prefix.join("bin/git")).unwrap();
        let status = manager.status();
        assert_eq!(status.state, crate::status::EnvState::Broken);
        assert_eq!(status.broken, ["git"]);
        // The start-of-app repair reinstalls it.
        let summary = manager.repair().expect("a heal summary");
        assert!(summary.contains("reinstalled git"), "{summary}");
        assert!(prefix.join("bin/git").exists());
        assert_eq!(manager.status().state, crate::status::EnvState::Ready);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn ca_bundle_is_materialized_from_the_package_cert() {
        let (manager, root) = fixture("cabundle");
        let prefix = manager.prefix();
        manager
            .install(&["ca-certificates".to_owned()], &|_| {})
            .unwrap();
        // The package shipped cert.pem only; the
        // install materialized cacert.pem from it, so
        // the proof file the status check names is
        // really on disk and the state reads Ready.
        let bundle = std::fs::read(prefix.join("etc/tls/cacert.pem")).unwrap();
        let cert = std::fs::read(prefix.join("etc/tls/cert.pem")).unwrap();
        assert_eq!(bundle, cert);
        let status = manager.status();
        assert_eq!(status.state, crate::status::EnvState::Ready);
        assert_eq!(status.installed, ["ca-certificates"]);
        // The copy is on the package's record too.
        let record = crate::store::read_record(&prefix, "ca-certificates").unwrap();
        assert!(record
            .installed_paths
            .contains(&"etc/tls/cacert.pem".to_owned()));
        assert!(record.complete);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn unknown_package_fails_before_any_download() {
        let (manager, root) = fixture("unknown");
        let err = manager.install(&["nope".to_owned()], &|_| {}).unwrap_err();
        assert!(err.contains("Unknown package(s): nope"), "{err}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn search_uses_the_real_index() {
        let (manager, root) = fixture("search");
        let hits = manager.search("git");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "git");
        assert!(manager.search("").is_empty());
        std::fs::remove_dir_all(&root).ok();
    }
}

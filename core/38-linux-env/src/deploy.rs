//! The deployed copy: the shell tier's own copy of
//! the prefix under /data/local/tmp (part B of the
//! environment series).
//!
//! SELinux walls the shell uid out of the app's
//! private storage entirely, and shared storage is
//! mounted noexec, so a privileged shell can only run
//! the toolchain from a copy staged somewhere it can
//! both read and execute: /data/local/tmp. This
//! module is the environment core's own machinery
//! for that copy: staging (the prefix packed as a
//! tarball, content-hashed), the tag a deployed copy
//! must carry to be trusted, and the shell scripts
//! the tier runs to deploy and to check freshness.
//! The scripts are data here; the privilege bridge
//! call that runs them is the approval surface's
//! wiring (part C), by the study's cut. What this
//! module guarantees is that the copy is deployed and
//! refreshed by these rules and no other: never by
//! hand, never trusted on a package list alone.
//!
//! Auth entries never ride the tarball: it is the
//! longest-lived, most widely readable copy of the
//! tree, so the token file, the gh hosts file, and
//! the gitconfig (whose provisioned body carries the
//! credential rewrite) are excluded at stage time,
//! the original's rule. The deploy script writes the
//! plain gitconfig body (identity and safe.directory,
//! no rewrite) into the copy; the auth sync script
//! below (part C, 0.36.143) then carries the app
//! prefix's provisioned gitconfig body into the
//! deployed copy as a separate bridge step, so the
//! shell tier's git works with the same credential
//! rewrite the app tier uses. That script holds a
//! credential by construction: it is built in memory,
//! handed to the on-device privilege bridge, and
//! never written to a file, a diag line, or a pulse.
//!
//! A copy is trusted only when its tag matches the
//! tag computed from the current staging: the
//! installed package set's hash plus the staged
//! tarball's content hash. A package-list fingerprint
//! alone would accept a stale tarball forever; the
//! content half is what makes a swapped or half-
//! written stage read as stale. Installs and repairs
//! drop the staging marker, so the next stage always
//! re-packs a changed tree.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::config::LinuxEnvConfig;
use crate::envmap;
use crate::http::hex;
use crate::shims::shell_quote;
use crate::store;

/// The staging folder's name under the files root.
pub const STAGING_DIR_NAME: &str = "linux-deploy";
/// The staged tarball's file name.
pub const STAGING_TAR_NAME: &str = "prefix.tar.gz";
/// The staging marker's file name: line one is the
/// package set hash, line two the tarball's content
/// hash.
pub const STAGING_MARKER_NAME: &str = ".alpha83-staged";
/// The tag file a deployed copy carries, at the root
/// of the deployed base folder.
pub const DEPLOYED_TAG_NAME: &str = ".alpha83-deployed-tag";

/// Prefix-relative paths that never ride the staging
/// tarball: the NG29 auth files and the gitconfig,
/// whose provisioned body may carry the credential
/// rewrite. The names mirror the provisioning
/// defaults (29-github-provision's config); they are
/// file names, never values.
pub const AUTH_EXCLUDED_RELS: &[&str] = &[
    "home/.gh-token",
    "home/.config/gh/hosts.yml",
    "etc/gitconfig",
];

/// The staging folder for one config.
pub fn staging_dir(config: &LinuxEnvConfig) -> PathBuf {
    config.files_root.join(STAGING_DIR_NAME)
}

/// The staged tarball's path.
pub fn staging_tar(config: &LinuxEnvConfig) -> PathBuf {
    staging_dir(config).join(STAGING_TAR_NAME)
}

/// The staging marker's path.
pub fn staging_marker(config: &LinuxEnvConfig) -> PathBuf {
    staging_dir(config).join(STAGING_MARKER_NAME)
}

/// The deployed base folder: <tmp_root>/<package>.
pub fn deployed_base(config: &LinuxEnvConfig) -> String {
    format!(
        "{}/{}",
        config.tmp_root.trim_end_matches('/'),
        config.package_name
    )
}

/// The hash of one installed package set: a format
/// word plus the sorted names, the port of the
/// original's packageSetHash (without its build-
/// toolchain inputs, a different feature).
pub fn package_set_hash(installed: &std::collections::BTreeSet<String>) -> String {
    let mut body = String::from("alpha83-deploy-v1\n");
    for name in installed {
        body.push_str(name);
        body.push('\n');
    }
    let mut hasher = Sha256::new();
    hasher.update(body.as_bytes());
    hex(&hasher.finalize())
}

/// One file's SHA-256, hex.
fn file_sha256(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).ok()?;
    Some(hex(&hasher.finalize()))
}

/// What one stage did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageOutcome {
    /// The staged tarball.
    pub tarball: PathBuf,
    /// The tag a deployed copy of this stage must
    /// carry: "<set hash> <content hash>".
    pub tag: String,
    /// True when the tarball was (re)written by this
    /// call; false when the existing stage already
    /// matched the installed set and its own content.
    pub restaged: bool,
}

/// Read the staging marker's two lines, when both
/// are present and non-empty.
fn read_marker(config: &LinuxEnvConfig) -> Option<(String, String)> {
    let text = std::fs::read_to_string(staging_marker(config)).ok()?;
    let mut lines = text.lines();
    let set = lines.next()?.trim().to_owned();
    let content = lines.next()?.trim().to_owned();
    if set.is_empty() || content.is_empty() {
        return None;
    }
    Some((set, content))
}

/// The tag a deployed copy must carry to be trusted
/// right now, or None when staging is behind the
/// installed set (the marker is missing, names a
/// different set, or the tarball's bytes no longer
/// hash to the marker's content line). A caller
/// deploys only under Some; deploying under None
/// would stamp a stale copy current.
pub fn deployed_tag(config: &LinuxEnvConfig) -> Option<String> {
    let installed = store::read_marker(&config.prefix());
    let (set, content) = read_marker(config)?;
    if set != package_set_hash(&installed) {
        return None;
    }
    if file_sha256(&staging_tar(config)).as_deref() != Some(content.as_str()) {
        return None;
    }
    Some(format!("{set} {content}"))
}

/// Pack the prefix into the staging tarball, or keep
/// the existing stage when it already matches the
/// installed set and its own content hash. None when
/// there is nothing to stage (no bash in the prefix:
/// the environment is not installed). The tarball's
/// root folder is "linux", so an untar at the
/// deployed base produces the deployed prefix.
pub fn stage(config: &LinuxEnvConfig) -> Result<Option<StageOutcome>, String> {
    let prefix = config.prefix();
    if !prefix.join("bin/bash").is_file() {
        return Ok(None);
    }
    // The plain gitconfig must exist before packing
    // decisions: it is excluded from the tarball
    // itself, but seeding it keeps the app prefix
    // whole (and the deploy script writes its own).
    let _ = envmap::ensure_gitconfig(config);
    let installed = store::read_marker(&prefix);
    let set_hash = package_set_hash(&installed);
    let tarball = staging_tar(config);
    if tarball.is_file() {
        if let Some((set, content)) = read_marker(config) {
            if set == set_hash && file_sha256(&tarball).as_deref() == Some(content.as_str()) {
                return Ok(Some(StageOutcome {
                    tag: format!("{set} {content}"),
                    tarball,
                    restaged: false,
                }));
            }
        }
    }
    std::fs::create_dir_all(staging_dir(config))
        .map_err(|e| format!("Could not create the staging folder: {e}"))?;
    let tmp = staging_dir(config).join(format!("{STAGING_TAR_NAME}.tmp"));
    let content_hash = write_tarball(&prefix, &tmp)?;
    std::fs::rename(&tmp, &tarball)
        .map_err(|e| format!("Could not replace the staged tarball: {e}"))?;
    std::fs::write(
        staging_marker(config),
        format!("{set_hash}\n{content_hash}"),
    )
    .map_err(|e| format!("Could not write the staging marker: {e}"))?;
    Ok(Some(StageOutcome {
        tag: format!("{set_hash} {content_hash}"),
        tarball,
        restaged: true,
    }))
}

/// Write the prefix tree as a gzipped tar at `dest`,
/// hashing the bytes as they land, and return the
/// content hash. gzip runs at the fastest level: a
/// full set is hundreds of MB and the next shell
/// command waits on this, the original's measured
/// trade (about a third of the time for a file a few
/// percent larger).
fn write_tarball(prefix: &Path, dest: &Path) -> Result<String, String> {
    let file = std::fs::File::create(dest)
        .map_err(|e| format!("Could not create the staged tarball: {e}"))?;
    let hashing = HashingWriter {
        inner: file,
        hasher: Sha256::new(),
    };
    let encoder = flate2::write::GzEncoder::new(hashing, flate2::Compression::fast());
    let mut tar = tar::Builder::new(encoder);
    tar.mode(tar::HeaderMode::Deterministic);
    write_entries(&mut tar, prefix, "linux")?;
    let encoder = tar
        .into_inner()
        .map_err(|e| format!("Could not finish the staged tarball: {e}"))?;
    let hashing = encoder
        .finish()
        .map_err(|e| format!("Could not finish the staged tarball: {e}"))?;
    Ok(hex(&hashing.hasher.finalize()))
}

/// Append one folder's entries (and its children's,
/// recursively) to the tar under `base`.
fn write_entries<W: std::io::Write>(
    tar: &mut tar::Builder<W>,
    dir: &Path,
    base: &str,
) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("Could not read the prefix for staging: {e}"))?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let entry_name = format!("{base}/{name}");
        let rel = entry_name.strip_prefix("linux/").unwrap_or("").to_owned();
        let link_target = std::fs::read_link(&path).ok();
        if link_target.is_none() && !path.is_dir() && AUTH_EXCLUDED_RELS.contains(&rel.as_str()) {
            continue;
        }
        let mut header = tar::Header::new_gnu();
        match &link_target {
            Some(target) => {
                header.set_entry_type(tar::EntryType::Symlink);
                header
                    .set_link_name(target.to_string_lossy().into_owned())
                    .map_err(|e| format!("Could not stage a link: {e}"))?;
                header.set_size(0);
                header.set_mode(0o777);
            }
            None if path.is_dir() => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                header.set_mode(0o755);
            }
            None => {
                let meta =
                    std::fs::metadata(&path).map_err(|e| format!("Could not stage a file: {e}"))?;
                header.set_size(meta.len());
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt as _;
                    header.set_mode(if meta.permissions().mode() & 0o111 != 0 {
                        0o755
                    } else {
                        0o644
                    });
                }
                #[cfg(not(unix))]
                header.set_mode(0o644);
            }
        }
        header.set_cksum();
        if link_target.is_some() || path.is_dir() {
            // Directory entries carry a trailing
            // slash: without it some untars extract
            // them as 0-byte files and their children
            // cannot unpack, the original's note.
            let name = if path.is_dir() {
                format!("{entry_name}/")
            } else {
                entry_name.clone()
            };
            tar.append_data(&mut header, &name, std::io::empty())
                .map_err(|e| format!("Could not stage an entry: {e}"))?;
        } else {
            let mut file =
                std::fs::File::open(&path).map_err(|e| format!("Could not stage a file: {e}"))?;
            tar.append_data(&mut header, &entry_name, &mut file)
                .map_err(|e| format!("Could not stage a file: {e}"))?;
        }
        if link_target.is_none() && path.is_dir() {
            write_entries(tar, &path, &entry_name)?;
        }
    }
    Ok(())
}

/// A writer that hashes everything passing through.
struct HashingWriter<W: std::io::Write> {
    inner: W,
    hasher: Sha256,
}

impl<W: std::io::Write> std::io::Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.hasher.update(&buf[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// The shell script the tier runs to deploy the
/// staged tarball as the deployed copy and stamp it
/// with `tag`: replace the old copy whole, untar at
/// the deployed base, ensure the home and tmp
/// folders, write the plain gitconfig (auth entries
/// never ride the tarball), and write the tag file
/// last, so a copy interrupted mid-deploy never
/// reads as current.
pub fn deploy_script(config: &LinuxEnvConfig, tag: &str) -> String {
    let base = deployed_base(config);
    let deployed = config.deployed_prefix();
    let tarball = staging_tar(config);
    let gitconfig = envmap::gitconfig_body(&config.git_user_name, &config.git_user_email);
    // One && chain on one logical line, the heredoc
    // body after it: the tag write stays inside the
    // chain (it is named on the cat line, before the
    // body), so a deploy that fails anywhere before
    // the end never stamps the copy current.
    format!(
        "mkdir -p {base} && rm -rf {deployed} && tar -xzf {tar} -C {base} \
         && mkdir -p {deployed}/home {deployed}/tmp {deployed}/etc \
         && cat > {deployed}/etc/gitconfig <<'ALPHA83_GITCONFIG' \
         && printf '%s' {tag} > {base}/{tag_name}\n{gitconfig}ALPHA83_GITCONFIG",
        base = shell_quote(&base),
        deployed = shell_quote(&deployed),
        tar = shell_quote(&tarball.to_string_lossy()),
        gitconfig = gitconfig,
        tag = shell_quote(tag),
        tag_name = DEPLOYED_TAG_NAME,
    )
}

/// The shell script the tier runs after a deploy to
/// sync auth into the deployed copy (part C): write
/// `provisioned_gitconfig` (the app prefix's own
/// etc/gitconfig body, credential rewrite included
/// when one is provisioned) over the deployed copy's
/// plain gitconfig. The tarball never carries this
/// body; the sync is a separate step so a deploy can
/// land the plain tree first and the auth follows
/// only over the bridge. The caller reads the body
/// from the app prefix at sync time, so a re-provision
/// (a fresh token) is picked up by the next sync.
pub fn auth_sync_script(config: &LinuxEnvConfig, provisioned_gitconfig: &str) -> String {
    let deployed = config.deployed_prefix();
    let mut body = provisioned_gitconfig.to_owned();
    if !body.ends_with('\n') {
        body.push('\n');
    }
    format!(
        "mkdir -p {deployed}/etc && cat > {deployed}/etc/gitconfig <<'ALPHA83_AUTH_GITCONFIG'\n{body}ALPHA83_AUTH_GITCONFIG",
        deployed = shell_quote(&deployed),
        body = body,
    )
}

/// The shell command the tier runs to answer whether
/// its deployed copy is current: it echoes "current"
/// when the copy's tag file holds exactly `tag`,
/// "stale" otherwise. The check runs on the tier
/// because the app uid cannot read the deployed tree.
pub fn deploy_check_script(config: &LinuxEnvConfig, tag: &str) -> String {
    format!(
        "test \"$(cat {} 2>/dev/null)\" = {} && echo current || echo stale",
        shell_quote(&format!("{}/{}", deployed_base(config), DEPLOYED_TAG_NAME)),
        shell_quote(tag),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(tag: &str) -> (LinuxEnvConfig, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("pa-linux-env-deploy-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let config = LinuxEnvConfig {
            files_root: root.clone(),
            tmp_root: "/data/local/tmp/alpha83".to_owned(),
            ..LinuxEnvConfig::default()
        };
        (config, root)
    }

    fn seed_prefix(config: &LinuxEnvConfig) {
        let prefix = config.prefix();
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::create_dir_all(prefix.join("etc")).unwrap();
        std::fs::create_dir_all(prefix.join("home/.config/gh")).unwrap();
        std::fs::write(prefix.join("bin/bash"), b"\x7fELFfake").unwrap();
        std::fs::write(prefix.join("etc/gitconfig"), b"secret-bearing body").unwrap();
        std::fs::write(prefix.join("home/.gh-token"), b"token").unwrap();
        std::fs::write(prefix.join("home/.config/gh/hosts.yml"), b"hosts").unwrap();
        let mut names = std::collections::BTreeSet::new();
        names.insert("bash".to_owned());
        store::write_marker(&prefix, &names);
    }

    fn tar_names(tarball: &Path) -> Vec<String> {
        let file = std::fs::File::open(tarball).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
        archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn stage_packs_the_tree_without_the_auth_entries() {
        let (config, root) = temp_config("stage");
        seed_prefix(&config);
        let outcome = stage(&config).unwrap().expect("staged");
        assert!(outcome.restaged);
        let names = tar_names(&outcome.tarball);
        assert!(names.iter().any(|n| n == "linux/bin/bash"), "{names:?}");
        assert!(!names.iter().any(|n| n.contains(".gh-token")), "{names:?}");
        assert!(!names.iter().any(|n| n.contains("hosts.yml")), "{names:?}");
        assert!(
            !names.iter().any(|n| n == "linux/etc/gitconfig"),
            "{names:?}"
        );
        // The tag trusts this stage, and a second
        // stage is a no-op while nothing changed.
        assert_eq!(deployed_tag(&config).as_deref(), Some(outcome.tag.as_str()));
        let again = stage(&config).unwrap().expect("staged");
        assert!(!again.restaged);
        assert_eq!(again.tag, outcome.tag);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_changed_set_or_a_swapped_tarball_reads_stale() {
        let (config, root) = temp_config("stale");
        seed_prefix(&config);
        let outcome = stage(&config).unwrap().expect("staged");
        // A swapped tarball: the marker no longer
        // matches the bytes.
        std::fs::write(&outcome.tarball, b"different bytes").unwrap();
        assert_eq!(deployed_tag(&config), None);
        // A changed package set: the marker names the
        // old set.
        let _ = stage(&config).unwrap();
        let mut names = store::read_marker(&config.prefix());
        names.insert("git".to_owned());
        store::write_marker(&config.prefix(), &names);
        assert_eq!(deployed_tag(&config), None);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn nothing_to_stage_without_bash() {
        let (config, root) = temp_config("empty");
        assert!(stage(&config).unwrap().is_none());
        assert_eq!(deployed_tag(&config), None);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn deploy_script_replaces_stamps_and_never_carries_auth() {
        let (config, root) = temp_config("script");
        let script = deploy_script(&config, "abc def");
        assert!(script.contains("rm -rf"), "{script}");
        assert!(script.contains("tar -xzf"), "{script}");
        assert!(script.contains(".alpha83-deployed-tag"), "{script}");
        // The tag is written last and quoted as one
        // word; the gitconfig heredoc carries the
        // plain body only (identity, safe.directory),
        // never a token rewrite.
        assert!(script.contains("printf '%s' 'abc def'"), "{script}");
        assert!(script.contains("directory = *"), "{script}");
        assert!(!script.contains("insteadOf"), "{script}");
        let check = deploy_check_script(&config, "abc def");
        assert!(check.contains("echo current"), "{check}");
        assert!(check.contains("echo stale"), "{check}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn auth_sync_writes_the_provisioned_body_into_the_deployed_copy() {
        let (config, root) = temp_config("authsync");
        let body = "[user]\n\tname = Dev\n[url \"https://x-access-token:TOKEN@github.com/\"]\n\tinsteadOf = https://github.com/\n";
        let script = auth_sync_script(&config, body);
        // The sync targets the deployed copy's
        // gitconfig, carries the provisioned body
        // whole (rewrite included: that is its job),
        // and ends the heredoc cleanly even when the
        // body lacks a trailing newline.
        assert!(script.contains("/etc/gitconfig"), "{script}");
        assert!(
            script.contains("insteadOf = https://github.com/"),
            "{script}"
        );
        assert!(script.ends_with("ALPHA83_AUTH_GITCONFIG"), "{script}");
        let script = auth_sync_script(&config, "[user]\n\tname = Dev");
        assert!(
            script.contains("name = Dev\nALPHA83_AUTH_GITCONFIG"),
            "{script}"
        );
        std::fs::remove_dir_all(&root).ok();
    }
}

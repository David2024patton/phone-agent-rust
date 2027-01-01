//! The three extraction repairs, ported pure from the
//! original's TermuxLinkRewrite, TermuxShebangs, and
//! TermuxShellPath, plus the repair pass that applies
//! the same fixes to a tree installed before they
//! existed (the original's repairIfNeeded local half:
//! repairLegacySymlinks, purgeDeadTermuxShims,
//! repairGitShellPaths).
//!
//! Termux packages are built for the Termux app's own
//! prefix, /data/data/com.termux/files/usr. Inside any
//! other app that prefix never exists, so:
//! 1. absolute symlinks into it dangle; they are
//!    rewritten relative to the link's own directory;
//! 2. scripts whose shebang points into it cannot
//!    run; they are rewritten to this build's
//!    deployed prefix, and the Android-bridge wrapper
//!    commands termux-tools ships (pm, am, cmd, ...)
//!    are dropped outright, because they shadow the
//!    real /system binaries and die with exit 126;
//! 3. git's ELF embeds its build shell path as a
//!    literal no environment variable can redirect;
//!    the string is patched in place, same length,
//!    to /system/bin/sh.

use std::path::Path;

/// The Termux build prefix every repair is relative
/// to.
pub const TERMUX_USR: &str = "/data/data/com.termux/files/usr/";

/// The match marker for any Termux-prefixed shebang.
pub const TERMUX_PREFIX_MARK: &str = "#!/data/data/com.termux/";

// ----------------------------------------------------------------
// Repair 1: symlink rewrite
// ----------------------------------------------------------------

/// Rewrite an absolute Termux symlink target as a
/// path relative to the link's own directory, pointing
/// at the same file inside our prefix. `link_path` is
/// the link's path inside the prefix (for example
/// "bin/bzcmp"). None when the target is not a Termux
/// prefix path and needs no rewriting.
pub fn relative_target(link_name: &str, link_path: &str) -> Option<String> {
    let inside = link_name.strip_prefix(TERMUX_USR)?;
    let depth = link_path
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .count()
        .saturating_sub(1);
    Some("../".repeat(depth) + inside)
}

// ----------------------------------------------------------------
// Repair 2: shebang rewrite and wrapper drops
// ----------------------------------------------------------------

/// Android-bridge wrapper commands shipped by
/// termux-tools.
pub const SYSTEM_WRAPPERS: &[&str] = &[
    "am",
    "bmgr",
    "bu",
    "cmd",
    "content",
    "device_config",
    "dpm",
    "dumpsys",
    "getprop",
    "ime",
    "input",
    "log",
    "logcat",
    "media",
    "mount",
    "notify",
    "pm",
    "settings",
    "setprop",
    "sm",
    "svc",
    "uiautomator",
    "umount",
    "wm",
    "start",
    "stop",
];

/// True for bridge binaries that can never work here:
/// cmd is shipped as an ELF bridge, and termux-am
/// needs Termux's socket service, which this app does
/// not run. Android's system commands are used
/// instead.
pub fn is_unsupported_bridge(name: &str) -> bool {
    matches!(name, "cmd" | "termux-am" | "termux-am-socket")
}

/// True when `name` is a termux-tools Android-bridge
/// wrapper. The wrappers are POSIX shell scripts, so
/// they all carry a Termux bin/sh shebang; a non-shell
/// script that happens to share a name is tooling
/// that should be rewritten, not dropped.
pub fn is_wrapper_script(name: &str, first_line: &str) -> bool {
    first_line.starts_with(&format!("#!{TERMUX_USR}bin/sh")) && SYSTEM_WRAPPERS.contains(&name)
}

/// Rewrite a Termux-absolute shebang into the
/// deployed prefix. None when the line cannot be
/// repaired (not under files/usr, or still referencing
/// the Termux prefix after rewriting). Env-style
/// launchers use the bundled coreutils env in bin/env;
/// older rewrites that assumed busybox supplied
/// bin/applets/env are repaired too.
pub fn rewritten_first_line(first_line: &str, deployed_prefix: &str) -> Option<String> {
    let applets_env = format!("#!{deployed_prefix}/bin/applets/env ");
    let mut line = if let Some(rest) = first_line.strip_prefix(&format!("#!{TERMUX_USR}")) {
        format!("#!{deployed_prefix}/{rest}")
    } else if first_line.starts_with(&applets_env) {
        first_line.to_owned()
    } else {
        return None;
    };
    line = line.replacen(&applets_env, &format!("#!{deployed_prefix}/bin/env "), 1);
    if line.contains("/data/data/com.termux") {
        None
    } else {
        Some(line)
    }
}

// ----------------------------------------------------------------
// Repair 3: git's embedded SHELL_PATH
// ----------------------------------------------------------------

/// The shell path Termux's git carries in its ELF.
pub const TERMUX_SHELL: &str = "/data/data/com.termux/files/usr/bin/sh";
/// The neutral shell both execution tiers can run.
pub const NEUTRAL_SHELL: &str = "/system/bin/sh";

/// True when `rel_path` is git territory whose ELFs
/// may embed SHELL_PATH.
pub fn shell_path_applies_to(rel_path: &str) -> bool {
    rel_path.starts_with("bin/git") || rel_path.starts_with("libexec/git-core/")
}

/// Replace every occurrence of the Termux shell path
/// in `bytes` with the neutral shell, in place: a
/// same-length replacement keeps the ELF's layout
/// intact and NUL padding terminates the shorter
/// path. Returns how many were replaced.
pub fn patch_shell_path_bytes(bytes: &mut [u8]) -> usize {
    let needle = TERMUX_SHELL.as_bytes();
    let replacement = NEUTRAL_SHELL.as_bytes();
    if bytes.len() < needle.len() {
        return 0;
    }
    let mut count = 0;
    let mut i = 0;
    let last = bytes.len() - needle.len();
    while i <= last {
        if &bytes[i..i + needle.len()] == needle {
            bytes[i..i + replacement.len()].copy_from_slice(replacement);
            for slot in &mut bytes[i + replacement.len()..i + needle.len()] {
                *slot = 0;
            }
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

/// Patch one file in place; returns the number of
/// occurrences rewritten. ELF-gated: git's scripts
/// under libexec are handled by the shebang rewriter,
/// and a text file containing the literal must not be
/// touched.
pub fn patch_shell_path_file(path: &Path) -> usize {
    let Ok(mut bytes) = std::fs::read(path) else {
        return 0;
    };
    if !is_elf(&bytes) {
        return 0;
    }
    let n = patch_shell_path_bytes(&mut bytes);
    if n > 0 {
        let _ = std::fs::write(path, &bytes);
    }
    n
}

/// True when the bytes start with the ELF magic.
pub fn is_elf(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[0] == 0x7f && &bytes[1..4] == b"ELF"
}

// ----------------------------------------------------------------
// The tree repair pass (existing installs)
// ----------------------------------------------------------------

/// What one repair pass over an installed tree
/// changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RepairReport {
    /// Dangling Termux-absolute symlinks repointed.
    pub relinked: usize,
    /// Dead bridge wrappers and unrepairable shims
    /// removed from bin/.
    pub wrappers_removed: usize,
    /// Termux shebangs rewritten into the deployed
    /// prefix.
    pub shebangs_rewritten: usize,
    /// Files whose git ELFs were patched.
    pub git_files_patched: usize,
}

impl RepairReport {
    /// True when the pass changed nothing.
    pub fn is_empty(&self) -> bool {
        self.relinked == 0
            && self.wrappers_removed == 0
            && self.shebangs_rewritten == 0
            && self.git_files_patched == 0
    }
}

/// Apply the three repairs to an already-installed
/// tree: relink dangling Termux symlinks in bin/ and
/// bin/applets, purge or rewrite dead Termux shims in
/// bin/, and patch git ELFs still carrying the dead
/// shell path. Healthy trees cost a directory scan and
/// a first-line read per bin file.
pub fn repair_tree(prefix: &Path, deployed_prefix: &str) -> RepairReport {
    let relinked = repair_legacy_symlinks(prefix);
    let (wrappers_removed, shebangs_rewritten) = purge_dead_shims(prefix, deployed_prefix);
    let git_files_patched = repair_git_shell_paths(prefix);
    RepairReport {
        relinked,
        wrappers_removed,
        shebangs_rewritten,
        git_files_patched,
    }
}

/// Repoint dangling termux-absolute symlinks in bin/
/// and bin/applets to relative targets.
fn repair_legacy_symlinks(prefix: &Path) -> usize {
    let mut fixed = 0;
    for dir in [prefix.join("bin"), prefix.join("bin/applets")] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(target) = std::fs::read_link(&path) else {
                continue;
            };
            let target_text = target.to_string_lossy().into_owned();
            let rel = path
                .strip_prefix(prefix)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let Some(rewritten) = relative_target(&target_text, &rel) else {
                continue;
            };
            if std::fs::remove_file(&path).is_ok()
                && std::os::unix::fs::symlink(&rewritten, &path).is_ok()
            {
                fixed += 1;
            }
        }
    }
    fixed
}

/// Clean bin/: drop the unsupported bridge binaries
/// and the wrapper scripts, rewrite the shebangs of
/// real tooling into the deployed prefix. Returns
/// (removed, rewritten).
fn purge_dead_shims(prefix: &Path, deployed_prefix: &str) -> (usize, usize) {
    let mut removed = 0;
    let mut rewritten = 0;
    let bin_dir = prefix.join("bin");
    let Ok(entries) = std::fs::read_dir(&bin_dir) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_unsupported_bridge(&name) {
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
            continue;
        }
        // Only the first line decides; read a small
        // head first so a large binary costs nothing.
        let Ok(head) = read_head(&path, 512) else {
            continue;
        };
        if is_elf(&head) {
            continue;
        }
        let head_text = String::from_utf8_lossy(&head).into_owned();
        let first_line = head_text.lines().next().unwrap_or("").trim().to_owned();
        let repaired = rewritten_first_line(&first_line, deployed_prefix);
        if !first_line.starts_with(TERMUX_PREFIX_MARK) && repaired.is_none() {
            continue;
        }
        match repaired {
            Some(new_line) if !is_wrapper_script(&name, &first_line) => {
                if let Ok(bytes) = std::fs::read(&path) {
                    if let Some(nl) = bytes.iter().position(|b| *b == b'\n') {
                        let mut out = new_line.into_bytes();
                        out.extend_from_slice(&bytes[nl..]);
                        if std::fs::write(&path, &out).is_ok() {
                            rewritten += 1;
                        }
                    }
                }
            }
            _ => {
                if std::fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    (removed, rewritten)
}

/// Patch git ELFs in bin/ and libexec/git-core/ that
/// still carry the dead Termux SHELL_PATH.
fn repair_git_shell_paths(prefix: &Path) -> usize {
    let mut patched = 0;
    if let Ok(entries) = std::fs::read_dir(prefix.join("bin")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("git") && patch_shell_path_file(&entry.path()) > 0 {
                patched += 1;
            }
        }
    }
    if let Ok(entries) = std::fs::read_dir(prefix.join("libexec/git-core")) {
        for entry in entries.flatten() {
            if patch_shell_path_file(&entry.path()) > 0 {
                patched += 1;
            }
        }
    }
    patched
}

/// Read at most `max` bytes from the head of a file.
fn read_head(path: &Path, max: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut buf = vec![0u8; max];
    let mut filled = 0;
    while filled < max {
        let n = file.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    buf.truncate(filled);
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symlink_rewrite_is_relative_to_the_link() {
        assert_eq!(
            relative_target("/data/data/com.termux/files/usr/bin/busybox", "bin/bzcmp"),
            Some("../bin/busybox".to_owned())
        );
        assert_eq!(
            relative_target(
                "/data/data/com.termux/files/usr/share/man/man1/ls.1.gz",
                "share/man/man1/bzcmp.1.gz"
            ),
            Some("../../../share/man/man1/ls.1.gz".to_owned())
        );
        assert_eq!(relative_target("/system/bin/sh", "bin/sh"), None);
        assert_eq!(relative_target("../bin/busybox", "bin/bzcmp"), None);
    }

    #[test]
    fn shebang_rewrite_points_into_the_deployed_prefix() {
        let deployed = "/data/local/tmp/alpha83/net.itak.phoneagent/linux";
        assert_eq!(
            rewritten_first_line("#!/data/data/com.termux/files/usr/bin/sh", deployed),
            Some(format!("#!{deployed}/bin/sh"))
        );
        assert_eq!(
            rewritten_first_line(
                "#!/data/data/com.termux/files/usr/bin/env python3",
                deployed
            ),
            Some(format!("#!{deployed}/bin/env python3"))
        );
        // Not under files/usr: unrepairable.
        assert_eq!(
            rewritten_first_line("#!/data/data/com.termux/files/home/x", deployed),
            None
        );
        // A plain system shebang is not ours to touch.
        assert_eq!(rewritten_first_line("#!/system/bin/sh", deployed), None);
    }

    #[test]
    fn wrapper_scripts_are_the_shell_ones() {
        assert!(is_wrapper_script(
            "pm",
            "#!/data/data/com.termux/files/usr/bin/sh"
        ));
        assert!(!is_wrapper_script(
            "pm",
            "#!/data/data/com.termux/files/usr/bin/python"
        ));
        assert!(!is_wrapper_script(
            "pip3",
            "#!/data/data/com.termux/files/usr/bin/sh"
        ));
        assert!(is_unsupported_bridge("cmd"));
        assert!(is_unsupported_bridge("termux-am"));
        assert!(!is_unsupported_bridge("git"));
    }

    #[test]
    fn shell_path_patch_is_same_length_and_nul_padded() {
        let mut bytes = b"\x7fELF..../data/data/com.termux/files/usr/bin/sh\0rest".to_vec();
        let n = patch_shell_path_bytes(&mut bytes);
        assert_eq!(n, 1);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert!(text.contains("/system/bin/sh\0"));
        assert!(!text.contains("com.termux"));
        assert_eq!(
            bytes.len(),
            b"\x7fELF..../data/data/com.termux/files/usr/bin/sh\0rest".len()
        );
    }
}

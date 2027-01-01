//! Extraction: the port of the original's
//! extractDeb. The data.tar member is decompressed by
//! its suffix (xz, gz, zst, or plain; bzip2 names
//! itself in a plain error, no Termux package uses
//! it), and every entry lands under the prefix with
//! the three repairs applied as it is written:
//! Termux-absolute paths are stripped to the prefix,
//! symlinks are rewritten relative, bridge wrappers
//! are dropped, shebangs are rewritten to the
//! deployed prefix, and git's ELFs are shell-path
//! patched while their bytes are hot.
//!
//! A crafted entry with .. segments is refused
//! outright: real packages never ship them, and the
//! refusal fails the whole package install rather
//! than writing outside the prefix.

use std::io::{Cursor, Read};
use std::path::Path;

use crate::deb;
use crate::repairs;

/// The path Termux packages root their payload at,
/// stripped to land the payload in our prefix.
const TERMUX_PAYLOAD_ROOT: &str = "data/data/com.termux/files/usr";

/// Extract one downloaded .deb into the prefix.
/// Returns the installed relative paths (every
/// non-directory entry, in archive order), the same
/// list the original's extractDeb returns and the
/// file records are built from.
pub fn extract_deb(
    deb_path: &Path,
    prefix: &Path,
    deployed_prefix: &str,
) -> Result<Vec<String>, String> {
    let deb_bytes =
        std::fs::read(deb_path).map_err(|e| format!("Could not read the package file: {e}"))?;
    let (member_name, data) = deb::read_data_member(&deb_bytes).map_err(|e| {
        format!(
            "{}: {e}",
            deb_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        )
    })?;
    let reader = decompress(&member_name, Cursor::new(data))?;
    let mut archive = tar::Archive::new(reader);
    let mut installed_paths: Vec<String> = Vec::new();
    let entries = archive
        .entries()
        .map_err(|e| format!("Could not read the package archive: {e}"))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("Could not read a package entry: {e}"))?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|e| format!("Bad package entry path: {e}"))?;
        let raw = raw_path.to_string_lossy().into_owned();
        let Some(rel) = strip_payload_root(&raw) else {
            continue;
        };
        if rel.is_empty() || rel.starts_with("data/data") {
            continue;
        }
        if rel.split('/').any(|seg| seg == "..") {
            return Err(format!("Refusing traversal path in the package: {raw}"));
        }
        let target = prefix.join(&rel);
        if entry_type.is_dir() {
            std::fs::create_dir_all(&target)
                .map_err(|e| format!("Could not create a folder in the environment: {e}"))?;
            continue;
        }
        installed_paths.push(rel.clone());
        if entry_type.is_symlink() {
            let link_name = entry
                .header()
                .link_name()
                .ok()
                .flatten()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let rewritten = repairs::relative_target(&link_name, &rel).unwrap_or(link_name);
            let _ = std::fs::remove_file(&target);
            let _ = std::os::unix::fs::symlink(&rewritten, &target);
            continue;
        }
        if entry_type.is_hard_link() {
            // A hardlink entry carries no bytes of its
            // own: link it to the already-extracted
            // target, or copy that target when linking
            // is refused. When the target has not landed
            // yet the path stays missing, and the file
            // records call the package broken so a
            // reinstall heals it (the original wrote an
            // empty file here instead).
            let link_name = entry
                .header()
                .link_name()
                .ok()
                .flatten()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(source_rel) = strip_payload_root(&link_name) {
                let source = prefix.join(&source_rel);
                if let Some(parent) = target.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::remove_file(&target);
                if std::fs::hard_link(&source, &target).is_err() {
                    let _ = std::fs::copy(&source, &target);
                }
            }
            continue;
        }
        if !entry_type.is_file() {
            // Devices, fifos, and other special entries
            // cannot be created unprivileged; the
            // original wrote them as empty files. They
            // are skipped instead, and the path is not
            // in the returned list's promise: it was
            // pushed above to mirror the original's
            // list, so drop it back out.
            installed_paths.pop();
            continue;
        }
        extract_file(&mut entry, &target, &rel, deployed_prefix)?;
    }
    Ok(installed_paths)
}

/// Strip the leading ./ and the Termux payload root
/// from an archive path. None when the path is not
/// payload (control metadata lives outside the
/// payload root and is not installed).
fn strip_payload_root(raw: &str) -> Option<String> {
    let rel = raw.trim_start_matches("./").trim_start_matches('/');
    if let Some(rest) = rel.strip_prefix(TERMUX_PAYLOAD_ROOT) {
        return Some(rest.trim_start_matches('/').to_owned());
    }
    if rel == TERMUX_PAYLOAD_ROOT {
        return Some(String::new());
    }
    // Payload shipped without the Termux root (a
    // package built for a plain prefix): take it as
    // it stands, except anything still rooted at
    // data/, which is another app's tree.
    if rel.starts_with("data/") {
        return None;
    }
    Some(rel.to_owned())
}

/// Write one regular file entry, applying the
/// shebang decisions: the first bytes are peeked
/// (the original peeks 256), a bridge wrapper is
/// drained without being written, a repairable
/// Termux shebang is rewritten as the first line,
/// and everything else is written verbatim with the
/// git shell-path patch applied to git ELFs.
fn extract_file(
    entry: &mut tar::Entry<'_, Box<dyn Read>>,
    target: &Path,
    rel: &str,
    deployed_prefix: &str,
) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create a folder in the environment: {e}"))?;
    }
    let mut peek = [0u8; 256];
    let mut filled = 0;
    while filled < peek.len() {
        let n = entry
            .read(&mut peek[filled..])
            .map_err(|e| format!("Could not read a package file: {e}"))?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    let peek = &peek[..filled];
    let entry_text = String::from_utf8_lossy(peek).into_owned();
    let first_line = entry_text.lines().next().unwrap_or("").trim().to_owned();
    let base = rel.rsplit('/').next().unwrap_or(rel);
    let bin_entry = rel.starts_with("bin/") && !rel.contains("/applets/");
    let rewritten = repairs::rewritten_first_line(&first_line, deployed_prefix);
    let drop_entry = (bin_entry && repairs::is_unsupported_bridge(base))
        || repairs::is_wrapper_script(base, &first_line)
        || (bin_entry
            && first_line.starts_with(repairs::TERMUX_PREFIX_MARK)
            && rewritten.is_none());
    if drop_entry {
        // Drain the rest of the entry without writing
        // it: the file never lands.
        let _ = std::io::copy(entry, &mut std::io::sink());
        return Ok(());
    }
    let mode = entry.header().mode().unwrap_or(0o644);
    let mut out = std::fs::File::create(target)
        .map_err(|e| format!("Could not write a file in the environment: {e}"))?;
    use std::io::Write;
    if let Some(new_first) = &rewritten {
        if let Some(nl) = entry_text.find('\n') {
            // The newline index in the lossy text can
            // differ from the byte index when the peek
            // holds invalid UTF-8; shebang lines are
            // ASCII in every real package, and the
            // fallback below writes verbatim when the
            // byte newline does not line up.
            if peek.get(nl) == Some(&b'\n') {
                out.write_all(new_first.as_bytes())
                    .and_then(|_| out.write_all(&peek[nl..]))
                    .and_then(|_| std::io::copy(entry, &mut out).map(|_| ()))
                    .map_err(|e| format!("Could not write a file in the environment: {e}"))?;
                set_mode(target, mode);
                return Ok(());
            }
        }
    }
    out.write_all(peek)
        .and_then(|_| std::io::copy(entry, &mut out).map(|_| ()))
        .map_err(|e| format!("Could not write a file in the environment: {e}"))?;
    set_mode(target, mode);
    if repairs::shell_path_applies_to(rel) {
        repairs::patch_shell_path_file(target);
    }
    Ok(())
}

/// Apply an archive mode to an extracted file
/// (owner/group/other permission bits only).
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode & 0o7777));
}

/// Pick the decompressor for a data member name.
fn decompress(name: &str, raw: Cursor<Vec<u8>>) -> Result<Box<dyn Read>, String> {
    if name.ends_with(".xz") || name.ends_with(".lzma") {
        Ok(Box::new(lzma_rust2::XzReader::new(raw, false)))
    } else if name.ends_with(".gz") {
        Ok(Box::new(flate2::read::GzDecoder::new(raw)))
    } else if name.ends_with(".zst") {
        let decoder = ruzstd::decoding::StreamingDecoder::new(raw)
            .map_err(|e| format!("Could not start the zstd decompressor: {e:?}"))?;
        Ok(Box::new(decoder))
    } else if name.ends_with(".bz2") {
        Err("The package uses bzip2 compression, which this build cannot unpack".to_owned())
    } else {
        Ok(Box::new(raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_root_strips_to_the_prefix() {
        assert_eq!(
            strip_payload_root("./data/data/com.termux/files/usr/bin/bash"),
            Some("bin/bash".to_owned())
        );
        assert_eq!(
            strip_payload_root("data/data/com.termux/files/usr"),
            Some(String::new())
        );
        assert_eq!(strip_payload_root("bin/ls"), Some("bin/ls".to_owned()));
        assert_eq!(strip_payload_root("data/data/other.app/files/x"), None);
    }
}

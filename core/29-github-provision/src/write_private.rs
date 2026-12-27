//! Writing one file with its private mode from the first
//! byte, and removing one file.
//!
//! Writing first and chmodding after would leave the file
//! readable in the window between the two calls, and a
//! crash in between would leave it readable forever, so
//! the mode is set at creation time. The trailing chmod
//! repairs copies an older build created with a wider
//! mode. Port of the original's `writePrivate`.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;

/// Create or rewrite `path` with `mode` from the first
/// byte, creating parent folders first. Errors carry the
/// file role only, never any file content.
pub fn write_private(path: &Path, body: &str, mode: u32, role: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("{role}: its folder could not be created: {e}"))?;
    }
    write_with_mode(path, body, mode)
        .map_err(|e| format!("{role}: the file could not be written: {e}"))?;
    repair_mode(path, mode);
    Ok(())
}

#[cfg(unix)]
fn write_with_mode(path: &Path, body: &str, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(path)?;
    file.write_all(body.as_bytes())
}

#[cfg(not(unix))]
fn write_with_mode(path: &Path, body: &str, _mode: u32) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    file.write_all(body.as_bytes())
}

#[cfg(unix)]
fn repair_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn repair_mode(_path: &Path, _mode: u32) {}

/// Remove `path` when it exists. A missing file is already
/// the desired state, so it is not an error.
pub fn remove_file(path: &Path, role: &str) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{role}: the file could not be removed: {e}")),
    }
}

/// The permission bits of `path`, on unix. None when the
/// file is missing or the platform has no mode bits.
#[cfg(unix)]
pub fn file_mode_of(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path)
        .map(|meta| meta.permissions().mode() & 0o777)
        .ok()
}

/// The permission bits of `path`, on non-unix platforms.
#[cfg(not(unix))]
pub fn file_mode_of(_path: &Path) -> Option<u32> {
    None
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn written_file_carries_the_mode_from_the_first_byte() {
        let dir = std::env::temp_dir().join(format!("pa-gh-prov-writepriv-{}", std::process::id()));
        let path = dir.join("sub/file.txt");
        write_private(&path, "body\n", 0o600, "test file").expect("write");
        assert_eq!(file_mode_of(&path), Some(0o600));
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "body\n");
        // A wider pre-existing mode is repaired on rewrite.
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("widen");
        write_private(&path, "body2\n", 0o600, "test file").expect("rewrite");
        assert_eq!(file_mode_of(&path), Some(0o600));
        remove_file(&path, "test file").expect("remove");
        assert!(!path.exists());
        remove_file(&path, "test file").expect("remove of missing is fine");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

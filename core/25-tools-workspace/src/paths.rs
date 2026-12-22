//! Path safety for the family: every path a tool touches
//! is resolved inside the workspace root before any file
//! work happens.
//!
//! Resolution is two stage. First the path is normalized
//! lexically, resolving "." and ".." on paper only, and a
//! ".." that would climb above the root is an escape. Then
//! the nearest existing ancestor is canonicalized and
//! checked against the canonical root, which catches a
//! symlink inside the workspace that points outside it.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

fn escape_message(asked: &str) -> String {
    format!(
        "The path \"{asked}\" is outside the workspace folder; these tools only work inside the workspace folder."
    )
}

/// Split a path into its normal name parts, resolving "."
/// and ".." lexically. A ".." with nothing left to pop is
/// kept as a leading ".." part so the caller can see the
/// climb.
fn lexical_parts(path: &Path) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.last().is_some_and(|part| part != "..") {
                    parts.pop();
                } else {
                    parts.push("..".to_string());
                }
            }
            Component::RootDir | Component::Prefix(_) => {}
        }
    }
    parts
}

fn join_parts(base: &Path, parts: &[String]) -> PathBuf {
    let mut out = base.to_path_buf();
    for part in parts {
        out.push(part);
    }
    out
}

/// Resolve `arg` to a real path inside the workspace.
///
/// The root is created when it is missing. A relative arg
/// joins the root. An absolute arg is accepted only when,
/// after lexical normalization, it sits inside the root.
/// Any escape is an Err with a plain sentence naming the
/// asked path.
pub fn resolve_in_workspace(root: &Path, arg: &str) -> Result<PathBuf, String> {
    if arg.trim().is_empty() {
        return Err("No path was given.".to_string());
    }
    std::fs::create_dir_all(root)
        .map_err(|e| format!("The workspace folder could not be created: {e}"))?;
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let asked = Path::new(arg);
    let resolved = if asked.is_absolute() {
        // Normalize the absolute path on its own, then ask
        // whether it sits inside the root. Compare against
        // both the canonical root and the root as given, so
        // a root reached through a symlink still matches
        // itself.
        let parts = lexical_parts(asked);
        if parts.iter().any(|part| part == "..") {
            return Err(escape_message(arg));
        }
        let candidate = join_parts(Path::new("/"), &parts);
        let inside = [canonical_root.as_path(), root].iter().any(|base| {
            let base_parts = lexical_parts(base);
            parts.len() >= base_parts.len() && parts[..base_parts.len()] == base_parts[..]
        });
        if !inside {
            return Err(escape_message(arg));
        }
        candidate
    } else {
        let parts = lexical_parts(asked);
        if parts.first().is_some_and(|part| part == "..") {
            return Err(escape_message(arg));
        }
        join_parts(&canonical_root, &parts)
    };
    // Symlink check: canonicalize the nearest existing
    // ancestor, confirm it is still inside the canonical
    // root, then re-append the part that does not exist
    // yet.
    let mut ancestor = resolved.clone();
    let mut tail: Vec<String> = Vec::new();
    while !ancestor.exists() {
        match ancestor.file_name() {
            Some(name) => {
                tail.push(name.to_string_lossy().into_owned());
                ancestor.pop();
            }
            None => break,
        }
    }
    let canonical_ancestor = ancestor.canonicalize().unwrap_or_else(|_| ancestor.clone());
    if !canonical_ancestor.starts_with(&canonical_root) {
        return Err(escape_message(arg));
    }
    tail.reverse();
    Ok(join_parts(&canonical_ancestor, &tail))
}

/// The workspace relative form of `path`, with '/'
/// separators, for result text. The path is matched
/// against the root as given and against the canonical
/// root, because resolved paths are built on the
/// canonical root while the configured root may reach
/// the same folder through a symlink (on Android the
/// files folder is given as /data/data/<pkg>/... and
/// canonicalizes to /data/user/0/<pkg>/...). A path
/// under neither form prints as given, the full path
/// exactly as passed in, leading slash intact.
pub fn relative_display(root: &Path, path: &Path) -> String {
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    for base in [root, canonical_root.as_path()] {
        let Ok(relative) = path.strip_prefix(base) else {
            continue;
        };
        let parts: Vec<String> = relative
            .components()
            .filter_map(|component| match component {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        if parts.is_empty() {
            return ".".to_string();
        }
        return parts.join("/");
    }
    path.display().to_string()
}

/// The file path argument of a tool call: "file_path"
/// first, then its accepted alias "path".
pub(crate) fn file_path_arg(arguments: &Value) -> Option<&str> {
    arguments
        .get("file_path")
        .and_then(Value::as_str)
        .or_else(|| arguments.get("path").and_then(Value::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempWorkspace;

    #[test]
    fn plain_and_nested_files_resolve_inside() {
        let ws = TempWorkspace::new();
        let plain = resolve_in_workspace(&ws.root, "notes.txt").unwrap();
        assert_eq!(plain, ws.root.join("notes.txt"));
        let nested = resolve_in_workspace(&ws.root, "a/b/c.txt").unwrap();
        assert_eq!(nested, ws.root.join("a").join("b").join("c.txt"));
        assert_eq!(relative_display(&ws.root, &nested), "a/b/c.txt");
        let dotted = resolve_in_workspace(&ws.root, "a/./b.txt").unwrap();
        assert_eq!(dotted, ws.root.join("a").join("b.txt"));
    }

    #[test]
    fn blank_and_dotdot_escapes_are_refused() {
        let ws = TempWorkspace::new();
        assert_eq!(
            resolve_in_workspace(&ws.root, "  ").unwrap_err(),
            "No path was given."
        );
        for arg in ["../secret.txt", "a/../../secret.txt", ".."] {
            let err = resolve_in_workspace(&ws.root, arg).unwrap_err();
            assert!(err.contains(arg), "{arg}: {err}");
            assert!(
                err.contains("only work inside the workspace folder"),
                "{err}"
            );
        }
    }

    #[test]
    fn absolute_paths_must_sit_inside() {
        let ws = TempWorkspace::new();
        let inside = ws.root.join("in.txt");
        let resolved = resolve_in_workspace(&ws.root, inside.to_str().unwrap()).unwrap();
        assert_eq!(resolved, inside);
        let outside = resolve_in_workspace(&ws.root, "/etc/passwd").unwrap_err();
        assert!(outside.contains("/etc/passwd"), "{outside}");
        assert!(outside.contains("only work inside the workspace folder"));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_is_refused() {
        let ws = TempWorkspace::new();
        let outside = TempWorkspace::new();
        std::fs::write(outside.root.join("secret.txt"), "secret").unwrap();
        let link = ws.root.join("link");
        if std::os::unix::fs::symlink(&outside.root, &link).is_err() {
            // Symlink creation is not allowed here; this
            // one test skips gracefully.
            return;
        }
        let err = resolve_in_workspace(&ws.root, "link/secret.txt").unwrap_err();
        assert!(
            err.contains("only work inside the workspace folder"),
            "{err}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn relative_display_matches_path_under_canonical_root() {
        // The device shape: the tools build result paths
        // on the canonical root, while the configured root
        // is the same folder reached through a symlink.
        // The display must still come out workspace
        // relative, never a slash-less absolute path.
        let ws = TempWorkspace::new();
        std::fs::write(ws.root.join("alpha.txt"), "a").unwrap();
        std::fs::create_dir_all(ws.root.join("sub")).unwrap();
        std::fs::write(ws.root.join("sub").join("inner.txt"), "b").unwrap();
        let holder = TempWorkspace::new();
        let link_root = holder.root.join("link-root");
        if std::os::unix::fs::symlink(&ws.root, &link_root).is_err() {
            // Symlink creation is not allowed here; this
            // one test skips gracefully.
            return;
        }
        assert_eq!(
            relative_display(&link_root, &ws.root.join("alpha.txt")),
            "alpha.txt"
        );
        assert_eq!(
            relative_display(&link_root, &ws.root.join("sub").join("inner.txt")),
            "sub/inner.txt"
        );
        assert_eq!(relative_display(&link_root, &ws.root), ".");
    }

    #[test]
    fn relative_display_outside_path_prints_as_given() {
        let ws = TempWorkspace::new();
        assert_eq!(
            relative_display(&ws.root, Path::new("/etc/passwd")),
            "/etc/passwd"
        );
    }
}

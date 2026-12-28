//! Transfer path rules, ported from the original's
//! TransferPaths: relative paths are plain slash paths
//! with no absolute root, backslash, control character,
//! empty, dot, or dot-dot segment; the ftp resolver
//! folds a client path against the session folder and
//! refuses to climb above the root; the skip rule drops
//! generated and version control folders and the
//! transfer temporary prefixes.

pub const SKIP_SEGMENTS: &[&str] = &[".git", ".gradle", "node_modules", "build", ".idea"];
pub const TEMP_PREFIXES: &[&str] = &[".harness-transfer-", ".harness-sync-"];

pub fn relative(path: &str) -> Result<String, String> {
    if path.len() > 4096
        || path.starts_with('/')
        || path.contains('\\')
        || path.chars().any(|c| c.is_control())
    {
        return Err("Invalid transfer path.".to_owned());
    }
    if !path.is_empty()
        && !path
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != ".." && seg.len() <= 255)
    {
        return Err("Path is outside the shared folder.".to_owned());
    }
    Ok(path.to_owned())
}

pub fn ftp(cwd: &str, argument: &str) -> Result<String, String> {
    if argument.chars().any(|c| c.is_control()) || argument.contains('\\') {
        return Err("Invalid path.".to_owned());
    }
    let mut parts: Vec<String> = if argument.starts_with('/') {
        Vec::new()
    } else {
        cwd.split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    };
    for part in argument.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err("Path is outside the shared folder.".to_owned());
                }
            }
            other => parts.push(other.to_owned()),
        }
    }
    relative(&parts.join("/"))
}

pub fn skip(path: &str) -> bool {
    path.split('/')
        .any(|seg| SKIP_SEGMENTS.contains(&seg) || TEMP_PREFIXES.iter().any(|p| seg.starts_with(p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_rejects_escapes() {
        assert!(relative("a/b.txt").is_ok());
        assert!(relative("").is_ok());
        assert!(relative("/etc/passwd").is_err());
        assert!(relative("../x").is_err());
        assert!(relative("a/../x").is_err());
        assert!(relative("a\\b").is_err());
        assert!(relative("a//b").is_err());
    }
    #[test]
    fn ftp_folds_and_refuses_climb() {
        assert_eq!(ftp("docs", "a.txt").unwrap(), "docs/a.txt");
        assert_eq!(ftp("docs", "..").unwrap(), "");
        assert_eq!(ftp("", "/x/y").unwrap(), "x/y");
        assert!(ftp("", "..").is_err());
    }
    #[test]
    fn skip_covers_generated_folders() {
        assert!(skip(".git/config"));
        assert!(skip("app/node_modules/x.js"));
        assert!(skip("build/out.bin"));
        assert!(skip(".harness-transfer-123"));
        assert!(!skip("src/main.rs"));
    }
}

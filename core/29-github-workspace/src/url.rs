//! GitHub repository addresses.
//!
//! Ported from the original's `gitHubRepositoryUrl`:
//! accept only a GitHub repository address, without
//! embedded credentials or shell syntax, in `owner/repo`,
//! HTTPS, or SSH form, and normalize it. The clone address
//! additionally honors the configured clone base, so a
//! mirror or a local fixture root named in settings is
//! where clones actually come from; with the shipped base
//! the clone address is the canonical GitHub one, exactly
//! the original's result.

/// The plain-words refusal for an address that is not a
/// GitHub repository.
pub const BAD_ADDRESS_TEXT: &str =
    "Enter a GitHub repository as owner/repository or its GitHub URL.";

/// The `owner/repo` path inside an address, or the refusal
/// text. Accepts `owner/repo`, a full GitHub HTTPS URL
/// (with or without `.git`), and the SSH form.
pub fn repository_path(input: &str) -> Result<String, String> {
    let path = input
        .trim()
        .strip_prefix("https://github.com/")
        .or_else(|| input.trim().strip_prefix("git@github.com:"))
        .unwrap_or_else(|| input.trim());
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    let valid = {
        let parts: Vec<&str> = path.split('/').collect();
        parts.len() == 2
            && parts.iter().all(|part| {
                !part.is_empty()
                    && *part != "."
                    && *part != ".."
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
            })
    };
    if valid {
        Ok(path.to_string())
    } else {
        Err(BAD_ADDRESS_TEXT.to_string())
    }
}

/// The repository name alone (the part after the slash).
pub fn repository_name(input: &str) -> Result<String, String> {
    let path = repository_path(input)?;
    Ok(path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim_end_matches(".git")
        .to_string())
}

/// The canonical GitHub clone address for an address:
/// `https://github.com/owner/repo.git`.
pub fn canonical_url(input: &str) -> Result<String, String> {
    Ok(format!(
        "https://github.com/{}.git",
        repository_path(input)?
    ))
}

/// The `owner/repo` path a remote address names. A GitHub
/// address parses directly; any other address (a mirror or
/// a local fixture path written by the configured clone
/// base) names its repository by its last two path
/// segments, which is the shape the clone base writes.
pub fn repository_path_from_remote(remote: &str) -> Result<String, String> {
    if let Ok(path) = repository_path(remote) {
        return Ok(path);
    }
    let trimmed = remote.trim().trim_end_matches('/').trim_end_matches(".git");
    let segments: Vec<&str> = trimmed.rsplit('/').take(2).collect();
    if segments.len() == 2 {
        let candidate = format!("{}/{}", segments[1], segments[0]);
        if repository_path(&candidate).is_ok() {
            return Ok(candidate);
        }
    }
    Err(BAD_ADDRESS_TEXT.to_string())
}

/// The address to clone `input` from under `clone_base`:
/// the base plus `owner/repo.git`. A full GitHub URL or
/// SSH address in the input names itself and ignores the
/// base, like the original.
pub fn clone_url(input: &str, clone_base: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.starts_with("https://github.com/") || trimmed.starts_with("git@github.com:") {
        return canonical_url(trimmed);
    }
    let path = repository_path(trimmed)?;
    let base = clone_base.trim();
    if base.is_empty() || base == "https://github.com/" || base == "https://github.com" {
        return Ok(format!("https://github.com/{path}.git"));
    }
    if base.ends_with('/') || base.ends_with('\\') {
        Ok(format!("{base}{path}.git"))
    } else {
        Ok(format!("{base}/{path}.git"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_and_url_forms_normalize() {
        assert_eq!(repository_path("octocat/alpha").unwrap(), "octocat/alpha");
        assert_eq!(
            repository_path("https://github.com/octocat/alpha.git").unwrap(),
            "octocat/alpha"
        );
        assert_eq!(
            repository_path("git@github.com:octocat/alpha").unwrap(),
            "octocat/alpha"
        );
        assert_eq!(
            canonical_url("octocat/alpha").unwrap(),
            "https://github.com/octocat/alpha.git"
        );
        assert_eq!(repository_name("octocat/alpha").unwrap(), "alpha");
    }

    #[test]
    fn bad_addresses_are_refused() {
        for bad in [
            "",
            "alpha",
            "a/b/c",
            "../alpha",
            "octocat/../alpha",
            "https://example.com/octocat/alpha",
            "octocat/al pha",
            "octocat/alpha?x=1",
        ] {
            assert!(repository_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn clone_url_honors_the_base() {
        assert_eq!(
            clone_url("octocat/alpha", "https://github.com/").unwrap(),
            "https://github.com/octocat/alpha.git"
        );
        assert_eq!(
            clone_url("octocat/alpha", "/fixture/remotes/").unwrap(),
            "/fixture/remotes/octocat/alpha.git"
        );
        assert_eq!(
            clone_url("octocat/alpha", "/fixture/remotes").unwrap(),
            "/fixture/remotes/octocat/alpha.git"
        );
        assert_eq!(
            clone_url("https://github.com/octocat/alpha", "/fixture/remotes/").unwrap(),
            "https://github.com/octocat/alpha.git"
        );
    }

    #[test]
    fn remote_paths_resolve() {
        assert_eq!(
            repository_path_from_remote("https://github.com/octocat/alpha.git").unwrap(),
            "octocat/alpha"
        );
        assert_eq!(
            repository_path_from_remote("/fixture/remotes/octocat/alpha.git").unwrap(),
            "octocat/alpha"
        );
        assert!(repository_path_from_remote("alpha.git").is_err());
    }
}

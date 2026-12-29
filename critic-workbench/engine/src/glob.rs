//! Minimal slash-path glob matching for rule file_globs and
//! exclude_globs. Supported syntax: `**` (zero or more whole
//! segments), `*` (any run inside one segment), `?` (one char
//! inside one segment), everything else literal. A pattern
//! with no slash matches the file's base name only. Matching
//! is deterministic and allocation light; paths are expected
//! slash separated, as the snapshot builder emits them.

/// Reports whether `path` matches `pattern`.
pub fn glob_match(pattern: &str, path: &str) -> bool {
    let path = normalize(path);
    if !pattern.contains('/') {
        let base = path.rsplit('/').next().unwrap_or(path);
        return segment_match(pattern, base);
    }
    let pat: Vec<&str> = pattern.split('/').collect();
    let parts: Vec<&str> = path.split('/').collect();
    match_segments(&pat, &parts)
}

/// Reports whether any include glob matches and no exclude
/// glob does. An empty include list selects nothing.
pub fn file_selected(includes: &[String], excludes: &[String], path: &str) -> bool {
    if !includes.iter().any(|g| glob_match(g, path)) {
        return false;
    }
    !excludes.iter().any(|g| glob_match(g, path))
}

fn normalize(path: &str) -> &str {
    let p = path.strip_prefix("./").unwrap_or(path);
    p.strip_prefix('/').unwrap_or(p)
}

fn match_segments(pat: &[&str], parts: &[&str]) -> bool {
    if pat.is_empty() {
        return parts.is_empty();
    }
    if pat[0] == "**" {
        for skip in 0..=parts.len() {
            if match_segments(&pat[1..], &parts[skip..]) {
                return true;
            }
        }
        return false;
    }
    if parts.is_empty() {
        return false;
    }
    segment_match(pat[0], parts[0]) && match_segments(&pat[1..], &parts[1..])
}

/// Wildcard match within one path segment.
fn segment_match(pat: &str, s: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = s.chars().collect();
    // Classic two-pointer glob with star backtracking.
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_star_crosses_directories() {
        assert!(glob_match("**/*.go", "main.go"));
        assert!(glob_match("**/*.go", "cmd/workbench/main.go"));
        assert!(!glob_match("**/*.go", "cmd/workbench/main.rs"));
        assert!(glob_match("**/*.html", "a/b/c.html"));
        assert!(glob_match("src/**", "src/a/b.txt"));
        assert!(!glob_match("src/**", "lib/a.txt"));
    }

    #[test]
    fn bare_pattern_matches_basename() {
        assert!(glob_match("*.json", "a/b/package.json"));
        assert!(!glob_match("*.json", "a/b/package.json.bak"));
    }

    #[test]
    fn segment_stars_do_not_cross_slashes() {
        assert!(glob_match("cmd/*/main.go", "cmd/workbench/main.go"));
        assert!(!glob_match("cmd/*/main.go", "cmd/a/b/main.go"));
        assert!(glob_match("**/workflows/*.yml", ".github/workflows/ci.yml"));
    }

    #[test]
    fn selection_honors_excludes() {
        let inc = vec!["**/*.js".to_string()];
        let exc = vec!["**/vendor/**".to_string()];
        assert!(file_selected(&inc, &exc, "web/app.js"));
        assert!(!file_selected(&inc, &exc, "web/vendor/lib.js"));
        assert!(!file_selected(&inc, &exc, "web/app.ts"));
    }
}

//! The pure target and URL rules, ported from the
//! original's BrowserController companion and
//! LocalPortProbe: which element an action aims at, what
//! a navigate target means, and how a workspace path is
//! served. Pure, so the rules are testable without a
//! WebView; the shell host applies the same rules on its
//! side before it touches the page.

use crate::config::BrowserConfig;

/// Which element an action targets. Exactly one of the
/// two is set, chosen by `resolve_element_target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementTarget {
    /// The numeric id from a DOM indexing pass.
    pub element_id: Option<i64>,
    /// A CSS selector, re-resolved in the page.
    pub selector: Option<String>,
}

impl ElementTarget {
    /// How this target is named in an error message, the
    /// original's errorSubject.
    pub fn error_subject(&self) -> String {
        match &self.selector {
            Some(selector) => format!("Element matching '{selector}'"),
            None => format!("Element {}", self.element_id.unwrap_or(0)),
        }
    }
}

/// Picks the target for an element action when both an id
/// and a selector were supplied: the SELECTOR wins.
///
/// An id only means anything for the page state it was
/// indexed from, and ids are reassigned on every DOM read.
/// Passing a stale id together with a selector used to be
/// decided silently in favour of the id, which turned a
/// correct selector call into "Element with id 0 not
/// found" with no way to tell the selector had been
/// ignored (the original's on-device QA, 2026-09-17). A
/// selector is re-resolved in the page, so it is the one
/// to trust; the runners say the id was ignored. None
/// means neither was supplied and the caller must refuse
/// the call.
pub fn resolve_element_target(
    element_id: Option<i64>,
    selector: Option<&str>,
) -> Option<ElementTarget> {
    let selector = selector.filter(|value| !value.trim().is_empty());
    match (selector, element_id) {
        (Some(selector), _) => Some(ElementTarget {
            element_id: None,
            selector: Some(selector.to_owned()),
        }),
        (None, Some(id)) => Some(ElementTarget {
            element_id: Some(id),
            selector: None,
        }),
        (None, None) => None,
    }
}

/// True when the caller supplied both an id and a
/// selector, so the result should note the id was ignored.
pub fn selector_overrode_id(element_id: Option<i64>, selector: Option<&str>) -> bool {
    element_id.is_some() && selector.is_some_and(|value| !value.trim().is_empty())
}

/// Local-file targets: scheme-less paths, "./"-relative
/// forms, and file:// URIs. Everything else (http/https,
/// scheme-less localhost:PORT dev servers) is treated as
/// an external URL and never rewritten. The original's
/// isWorkspaceFileTarget.
pub fn is_workspace_file_target(target: &str) -> bool {
    if target.starts_with("localhost:") || target.starts_with("127.0.0.1:") {
        return false;
    }
    if target.contains("://") && !target.starts_with("file://") {
        return false;
    }
    true
}

/// Normalizes a scheme-less local target into a loadable
/// URL, the original's LocalPortProbe.normalizeLocalUrl:
/// a bare port becomes http://localhost:PORT, a
/// localhost:PORT or 127.0.0.1:PORT target gains http://,
/// and anything without a scheme gains http://.
pub fn normalize_local_url(input: &str) -> String {
    let trimmed = input.trim();
    if let Ok(port) = trimmed.parse::<u32>() {
        if (1..=65535).contains(&port) {
            return format!("http://localhost:{port}");
        }
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("localhost:") || lower.starts_with("127.0.0.1:") {
        return format!("http://{trimmed}");
    }
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return format!("http://{trimmed}");
    }
    trimmed.to_owned()
}

/// Splits a local target into its path part and its
/// query/fragment suffix, the original's splitLocalTarget.
pub fn split_local_target(target: &str) -> (String, String) {
    let trimmed = target.trim();
    let query = trimmed.find('?').unwrap_or(trimmed.len());
    let hash = trimmed.find('#').unwrap_or(trimmed.len());
    let split = query.min(hash);
    (trimmed[..split].to_owned(), trimmed[split..].to_owned())
}

/// Maps a browser_navigate target to a workspace-relative
/// HTML path, the original's normalizeWorkspacePath.
/// Accepts plain names ("index.html"), "./"-relative
/// forms, file:// URIs under the workspace root, and
/// absolute paths under the workspace root. Returns None
/// for anything it must not rewrite: paths outside the
/// workspace, traversal, and non-HTML files.
pub fn normalize_workspace_path(target: &str, root_path: Option<&str>) -> Option<String> {
    let (path_only, _) = split_local_target(target);
    let mut rel = path_only
        .strip_prefix("file://")
        .unwrap_or(&path_only)
        .to_owned();
    while let Some(rest) = rel.strip_prefix("./") {
        rel = rest.to_owned();
    }
    if rel.starts_with('/') {
        let root = root_path.map(|root| root.trim_end_matches('/'))?;
        if !rel.starts_with(&format!("{root}/")) {
            return None;
        }
        rel = rel[root.len()..].to_owned();
    }
    let rel = rel.trim().trim_start_matches('/').to_owned();
    if rel.is_empty() {
        return None;
    }
    let lower = rel.to_lowercase();
    if !lower.ends_with(".html") && !lower.ends_with(".htm") {
        return None;
    }
    for segment in rel.split('/') {
        if segment == ".." || segment == "\\" {
            return None;
        }
    }
    Some(rel)
}

/// Builds the stable URL for a workspace-relative HTML
/// file, the original's localFileUrl over this app's
/// configured workspace host and prefix. Each path
/// segment is percent-encoded so file names with spaces
/// or symbols still address one file.
pub fn local_file_url(config: &BrowserConfig, rel: &str) -> String {
    let served = rel
        .split('/')
        .map(percent_encode_segment)
        .collect::<Vec<String>>()
        .join("/");
    format!(
        "https://{}{}{}",
        config.workspace_host, config.workspace_path_prefix, served
    )
}

/// Percent-encodes one path segment: everything outside
/// the unreserved set and the sub-delims a file name
/// commonly carries becomes %XX of its UTF-8 bytes.
fn percent_encode_segment(segment: &str) -> String {
    let mut out = String::new();
    for byte in segment.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'.'
                    | b'_'
                    | b'~'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
                    | b'@'
            );
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Normalizes a request path on the workspace host to a
/// workspace-relative file path, the original's
/// WorkspacePathHandler.sanitizeRelPath: strips the
/// synthetic prefix, applies the index fallback for the
/// site root, and rejects traversal. None means reject.
/// The prefix segment is the first segment of the
/// configured path prefix ("ws" at the default "/ws/").
pub fn sanitize_rel_path(
    config: &BrowserConfig,
    path: &str,
    _root_doc: Option<&str>,
) -> Option<String> {
    let prefix = config
        .workspace_path_prefix
        .trim_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned();
    let mut rel = path.trim().trim_start_matches('/').to_owned();
    if !prefix.is_empty() && (rel == prefix || rel.starts_with(&format!("{prefix}/"))) {
        rel = rel[prefix.len()..].trim_start_matches('/').to_owned();
    }
    if rel.is_empty() {
        rel = "index.html".to_owned();
    }
    let mut segments: Vec<String> = Vec::new();
    for segment in rel.split('/') {
        match segment {
            "" | "." => {}
            ".." | "\\" => return None,
            other => segments.push(other.to_owned()),
        }
    }
    if segments.is_empty() {
        return None;
    }
    Some(segments.join("/"))
}

/// The mime type the workspace host serves for a path,
/// the original's WorkspacePathHandler.mimeFor.
pub fn mime_for(rel: &str) -> &'static str {
    let ext = rel.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "application/javascript",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" | "md" => "text/plain",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selector_wins_over_a_stale_id() {
        let target = resolve_element_target(Some(3), Some("#submit")).expect("target");
        assert_eq!(target.selector.as_deref(), Some("#submit"));
        assert_eq!(target.element_id, None);
        assert!(selector_overrode_id(Some(3), Some("#submit")));
    }

    #[test]
    fn an_id_alone_targets_by_id() {
        let target = resolve_element_target(Some(3), None).expect("target");
        assert_eq!(target.element_id, Some(3));
        assert_eq!(target.error_subject(), "Element 3");
    }

    #[test]
    fn neither_id_nor_selector_is_no_target() {
        assert!(resolve_element_target(None, None).is_none());
        assert!(resolve_element_target(None, Some("  ")).is_none());
    }

    #[test]
    fn local_url_normalization_matches_the_original() {
        assert_eq!(normalize_local_url("3000"), "http://localhost:3000");
        assert_eq!(
            normalize_local_url("localhost:5173"),
            "http://localhost:5173"
        );
        assert_eq!(
            normalize_local_url("127.0.0.1:8080"),
            "http://127.0.0.1:8080"
        );
        assert_eq!(normalize_local_url("example.com"), "http://example.com");
        assert_eq!(
            normalize_local_url("https://example.com"),
            "https://example.com"
        );
    }

    #[test]
    fn workspace_targets_are_the_local_shapes() {
        assert!(is_workspace_file_target("index.html"));
        assert!(is_workspace_file_target("./docs/about.html"));
        assert!(is_workspace_file_target("file:///x/index.html"));
        assert!(!is_workspace_file_target("https://example.com"));
        assert!(!is_workspace_file_target("localhost:3000"));
    }

    #[test]
    fn workspace_path_normalization_rejects_escapes() {
        assert_eq!(
            normalize_workspace_path("docs/about.html", None).as_deref(),
            Some("docs/about.html")
        );
        assert_eq!(
            normalize_workspace_path("./index.html", None).as_deref(),
            Some("index.html")
        );
        assert_eq!(normalize_workspace_path("../secret.html", None), None);
        assert_eq!(normalize_workspace_path("notes.txt", None), None);
        assert_eq!(
            normalize_workspace_path("/data/ws/index.html", Some("/data/ws")).as_deref(),
            Some("index.html")
        );
        assert_eq!(
            normalize_workspace_path("/etc/index.html", Some("/data/ws")),
            None
        );
    }

    #[test]
    fn local_file_url_uses_the_configured_host() {
        let config = BrowserConfig::default();
        assert_eq!(
            local_file_url(&config, "docs/about page.html"),
            "https://alpha83.workspace/ws/docs/about%20page.html"
        );
    }

    #[test]
    fn sanitize_rel_path_strips_prefix_and_rejects_traversal() {
        let config = BrowserConfig::default();
        assert_eq!(
            sanitize_rel_path(&config, "/ws/docs/a.css", None).as_deref(),
            Some("docs/a.css")
        );
        assert_eq!(
            sanitize_rel_path(&config, "/", None).as_deref(),
            Some("index.html")
        );
        assert_eq!(sanitize_rel_path(&config, "/ws/../secret", None), None);
        assert_eq!(mime_for("a/b.HTML"), "text/html");
        assert_eq!(mime_for("x.bin"), "application/octet-stream");
    }
}

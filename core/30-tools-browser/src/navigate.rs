//! browser_navigate: navigate the offscreen browser to a
//! URL, a localhost dev server, or a workspace HTML file.
//!
//! The target resolution is the pure rule set in
//! `targets`: a workspace file target is rewritten to its
//! served URL on the workspace host before the host is
//! asked, and everything else is normalized as a local or
//! external URL. The host then does the honest half: it
//! fails, rather than reporting the previous page, when
//! the target produces no page at all.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::format::format_browser_state;
use crate::host::BrowserHost;
use crate::targets::{is_workspace_file_target, local_file_url, normalize_local_url};
use crate::tools::{arg_str, BrowserToolOutcome};

/// Runs browser_navigate.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let Some(url) = arg_str(arguments, "url") else {
        return BrowserToolOutcome::refused("Missing required argument: url");
    };
    let target = url.trim();
    if target.is_empty() {
        return BrowserToolOutcome::refused("Missing required argument: url");
    }
    // A workspace file target rides the workspace host so
    // relative links, forms, assets, and history behave
    // like a real site. The host validates that the file
    // exists in the active workspace and refuses in plain
    // words when it does not.
    let resolved = if is_workspace_file_target(target) {
        let (path_part, suffix) = crate::targets::split_local_target(target);
        let rel = path_part
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned();
        format!("{}{suffix}", local_file_url(config, &rel))
    } else {
        normalize_local_url(target)
    };
    match host.navigate(&resolved, config) {
        Ok(state) => BrowserToolOutcome::ok(format_browser_state(config, &state)),
        Err(error) => {
            BrowserToolOutcome::error(format!("Failed to navigate to '{target}': {error}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeHost;
    use serde_json::json;

    #[test]
    fn a_missing_url_is_refused() {
        let host = FakeHost::default();
        let out = run(&BrowserConfig::default(), &host, &json!({}));
        assert_eq!(out.proof, "refused");
        assert!(host.calls.borrow().is_empty());
    }

    #[test]
    fn a_workspace_file_target_is_served_from_the_workspace_host() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "docs/about.html?x=1"}),
        );
        assert!(!out.is_error);
        assert_eq!(
            host.calls.borrow()[0],
            "navigate https://alpha83.workspace/ws/docs/about.html?x=1"
        );
    }

    #[test]
    fn a_localhost_target_gains_its_scheme() {
        let host = FakeHost::default();
        run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "localhost:5173"}),
        );
        assert_eq!(host.calls.borrow()[0], "navigate http://localhost:5173");
    }

    #[test]
    fn a_host_failure_names_the_target_and_the_reason() {
        let mut host = FakeHost::default();
        host.fail_with = Some("the response was a download".to_owned());
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "https://example.com/file.pdf"}),
        );
        assert!(out.is_error);
        assert!(out.text.contains("https://example.com/file.pdf"));
        assert!(out.text.contains("download"));
    }
}

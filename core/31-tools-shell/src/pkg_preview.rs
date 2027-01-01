//! The pkg_install approval card's detail lines
//! (0.36.143, environment series part C).
//!
//! The agent loop's ask-detail hook lands here for a
//! pkg_install call: the lines name the install
//! closure (the requested packages, the dependencies
//! coming with them, the download size from the
//! index, where the files land), computed by the
//! environment core's preview, which downloads and
//! writes nothing.
//!
//! Two roads, one card. With the real backend
//! configured, the preview is the environment core's.
//! On the template road (no environment config), the
//! card still names what it can: the requested
//! packages and the call's reason, with a line saying
//! the closure is not shown. The ask itself never
//! depends on the detail: this function returns what
//! it can and the ask proceeds either way.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::pkg_install::package_names;

/// The card detail lines for one pkg_install call.
pub fn install_ask_lines(config: &ShellToolsConfig, arguments: &Value) -> Vec<String> {
    let names = package_names(arguments);
    let reason = arguments
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("");
    match pkg::linux_env_manager(config) {
        Some(manager) => {
            let preview = manager.install_preview(&names);
            pa_linux_env::preview_lines(&preview, reason)
        }
        None => {
            let mut lines = Vec::new();
            if !names.is_empty() {
                lines.push(format!("Packages to install: {}", names.join(", ")));
            }
            lines.push(
                "The package backend is not the Linux environment, so the dependency list and download size are not shown."
                    .to_owned(),
            );
            let reason = reason.trim();
            if !reason.is_empty() {
                lines.push(format!("Reason: {reason}"));
            }
            lines
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bare_config() -> ShellToolsConfig {
        // The default config is the template road: no
        // Linux environment handed in, empty templates.
        ShellToolsConfig::default()
    }

    #[test]
    fn template_road_lines_name_the_packages_and_the_reason() {
        let lines = install_ask_lines(
            &bare_config(),
            &json!({ "packages": ["jq", "ripgrep"], "reason": "for the search step" }),
        );
        assert_eq!(lines[0], "Packages to install: jq, ripgrep");
        assert!(lines.iter().any(|l| l.contains("not shown")), "{lines:?}");
        assert!(lines.iter().any(|l| l == "Reason: for the search step"));
    }

    #[test]
    fn a_single_package_argument_reads_the_same() {
        let lines = install_ask_lines(&bare_config(), &json!({ "package": "jq" }));
        assert_eq!(lines[0], "Packages to install: jq");
    }
}

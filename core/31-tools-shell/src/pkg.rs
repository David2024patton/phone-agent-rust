//! The package backend seam: the three package tools
//! run through configured command templates (the shell
//! fills them from the named settings). An empty
//! template means no package backend is provisioned,
//! and the tools answer with the original's plain
//! environment-not-ready sentence, the same answer the
//! original gives before its Linux environment is
//! installed. The seam is what a real Linux environment
//! backend plugs into when one lands.

use crate::config::ShellToolsConfig;
use crate::diag;
use crate::runner::{shell_quote, CommandRunner};
use crate::tools::ShellToolOutcome;

/// The original's pkg_install sentence for a missing
/// environment.
pub const ENV_NOT_READY: &str =
    "Linux environment is not ready or not installed. The environment must be installed first.";

/// True when a package name is safe to hand a package
/// manager: the original's SSH side validation shape.
pub fn valid_package_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '.' | '-'))
}

/// The not-configured outcome, with its diag line.
pub fn backend_missing() -> ShellToolOutcome {
    let mut outcome = ShellToolOutcome::error(ENV_NOT_READY);
    outcome.notices.push(diag::pkg_backend_missing_line());
    outcome
}

/// Run one configured template through the runner and
/// shape the result: success carries the output text, a
/// failure carries it as an error with its exit line.
pub fn run_template(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    template: &str,
    failure_prefix: &str,
) -> ShellToolOutcome {
    let res = runner.run(
        template,
        &config.root,
        config.pkg_timeout_ms,
        config.pkg_max_output_chars,
    );
    let mut text = res.stdout.trim_end().to_owned();
    if !res.stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(res.stderr.trim_end());
    }
    if res.timed_out {
        return ShellToolOutcome::error(format!(
            "{failure_prefix}: killed after {} ms timeout",
            config.pkg_timeout_ms
        ));
    }
    if res.exit_code != 0 {
        if text.is_empty() {
            text = format!("exit code: {}", res.exit_code);
        } else {
            text.push_str(&format!("\nexit code: {}", res.exit_code));
        }
        return ShellToolOutcome::error(text);
    }
    ShellToolOutcome::ok(if text.is_empty() {
        "(no output)".to_owned()
    } else {
        text
    })
}

/// Substitute the {packages} placeholder with the
/// quoted, space joined package names.
pub fn fill_packages(template: &str, packages: &[String]) -> String {
    let joined = packages
        .iter()
        .map(|name| shell_quote(name))
        .collect::<Vec<String>>()
        .join(" ");
    template.replace("{packages}", &joined)
}

/// Substitute the {query} placeholder with the quoted
/// query.
pub fn fill_query(template: &str, query: &str) -> String {
    template.replace("{query}", &shell_quote(query))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_name_validation() {
        assert!(valid_package_name("ripgrep"));
        assert!(valid_package_name("openjdk-17"));
        assert!(valid_package_name("libstdc++"));
        assert!(!valid_package_name(""));
        assert!(!valid_package_name("-rf"));
        assert!(!valid_package_name("jq; rm"));
        assert!(!valid_package_name("a b"));
    }

    #[test]
    fn templates_fill_quoted_values() {
        assert_eq!(
            fill_packages(
                "pkg install -y {packages}",
                &["jq".to_owned(), "rip grep".to_owned()]
            ),
            "pkg install -y 'jq' 'rip grep'"
        );
        assert_eq!(fill_query("pkg search {query}", "jq"), "pkg search 'jq'");
    }
}

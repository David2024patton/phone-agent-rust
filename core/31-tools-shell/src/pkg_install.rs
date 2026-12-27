//! pkg_install: install one or more packages through
//! the package backend. With no backend configured the
//! tool answers with the environment-not-ready sentence,
//! exactly as the original does before its Linux
//! environment is installed.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::runner::CommandRunner;
use crate::tools::ShellToolOutcome;

/// The package names from the call: the packages array,
/// or the single package string the original also read.
pub fn package_names(arguments: &Value) -> Vec<String> {
    if let Some(rows) = arguments.get("packages").and_then(Value::as_array) {
        return rows
            .iter()
            .filter_map(|row| row.as_str().map(|name| name.trim().to_owned()))
            .filter(|name| !name.is_empty())
            .collect();
    }
    arguments
        .get("package")
        .and_then(Value::as_str)
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .into_iter()
        .collect()
}

/// Run pkg_install.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    if config.pkg_install_command.is_empty() {
        return pkg::backend_missing();
    }
    let packages = package_names(arguments);
    if packages.is_empty() {
        return ShellToolOutcome::error("Missing package name(s) to install.");
    }
    if let Some(bad) = packages.iter().find(|name| !pkg::valid_package_name(name)) {
        return ShellToolOutcome::refused(format!("Invalid package name: {bad}"));
    }
    let command = pkg::fill_packages(&config.pkg_install_command, &packages);
    let outcome = pkg::run_template(config, runner, &command, "Package installation failed");
    if outcome.is_error {
        if outcome.text.starts_with("exit code") || outcome.text.contains("exit code:") {
            return ShellToolOutcome::error(format!(
                "Package installation failed: {}",
                outcome.text
            ));
        }
        return outcome;
    }
    ShellToolOutcome::ok(format!("Successfully installed: {}.", packages.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn no_backend_answers_not_ready() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"packages": ["jq"]}));
        assert!(out.is_error);
        assert_eq!(out.text, pkg::ENV_NOT_READY);
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn backend_install_reports_the_names() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_install_command = "pkg install -y {packages}".to_owned();
        let runner = FakeRunner::new(vec![canned(0, "done", "")]);
        let out = run(&config, &runner, &json!({"packages": ["jq", "ripgrep"]}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Successfully installed: jq, ripgrep.");
        assert_eq!(runner.calls()[0], "pkg install -y 'jq' 'ripgrep'");
    }

    #[test]
    fn invalid_names_refuse_before_running() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_install_command = "pkg install -y {packages}".to_owned();
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"packages": ["jq; rm"]}));
        assert_eq!(out.proof, "refused");
        assert!(runner.calls().is_empty());
    }
}

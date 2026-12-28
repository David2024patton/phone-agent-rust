//! pkg_list: list the packages installed in the Linux
//! environment, through the package backend. With no
//! backend configured the tool answers with the
//! environment-not-ready sentence.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::runner::CommandRunner;
use crate::tools::ShellToolOutcome;

/// Run pkg_list.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    _arguments: &Value,
) -> ShellToolOutcome {
    if config.pkg_list_command.is_empty() {
        return pkg::backend_missing();
    }
    pkg::run_template(
        config,
        runner,
        &config.pkg_list_command.clone(),
        "Package list failed",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn list_runs_the_template() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_list_command = "pkg list-installed".to_owned();
        let runner = FakeRunner::new(vec![canned(0, "jq\nripgrep", "")]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error);
        assert!(out.text.contains("ripgrep"));
    }
}

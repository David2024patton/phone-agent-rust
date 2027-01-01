//! pkg_search: search the package repository through
//! the package backend. With no backend configured the
//! tool answers with the environment-not-ready sentence.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, ShellToolOutcome};

/// Run pkg_search.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let Some(query) = arg_string(arguments, "query").filter(|query| !query.trim().is_empty())
    else {
        return ShellToolOutcome::refused("Missing required argument: query");
    };
    if let Some(manager) = pkg::linux_env_manager(config) {
        // The real backend: search the repository
        // index, capped at the original's 25.
        let matches: Vec<pa_linux_env::PkgMeta> =
            manager.search(query.trim()).into_iter().take(25).collect();
        let installed = pa_linux_env::store::read_marker(&manager.prefix());
        return ShellToolOutcome::ok(pkg::search_output(query.trim(), &matches, &installed));
    }
    if config.pkg_search_command.is_empty() {
        return pkg::backend_missing();
    }
    let command = pkg::fill_query(&config.pkg_search_command, query.trim());
    pkg::run_template(config, runner, &command, "Package search failed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn search_runs_the_template() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_search_command = "pkg search {query}".to_owned();
        let runner = FakeRunner::new(vec![canned(0, "jq/1.7  JSON processor", "")]);
        let out = run(&config, &runner, &json!({"query": "jq"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("jq/1.7"));
        assert_eq!(runner.calls()[0], "pkg search 'jq'");
    }

    #[test]
    fn no_backend_answers_not_ready() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"query": "jq"}));
        assert_eq!(out.text, pkg::ENV_NOT_READY);
    }
}

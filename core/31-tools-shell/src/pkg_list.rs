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
    if let Some(manager) = pkg::linux_env_manager(config) {
        // The real backend: the marker's names, in
        // the original's shape.
        let installed: Vec<String> = pa_linux_env::store::read_marker(&manager.prefix())
            .into_iter()
            .collect();
        return ShellToolOutcome::ok(pkg::list_output(&installed));
    }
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

    #[test]
    fn list_reads_the_real_marker_when_the_env_is_configured() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        let files_root = temp.root.join("files");
        let mut env = pa_linux_env::LinuxEnvConfig::default();
        env.files_root = files_root.clone();
        let prefix = files_root.join("linux");
        std::fs::create_dir_all(&prefix).unwrap();
        let mut names = std::collections::BTreeSet::new();
        names.insert("git".to_owned());
        names.insert("bash".to_owned());
        pa_linux_env::store::write_marker(&prefix, &names);
        config.linux_env = Some(env);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Installed packages (2):\nbash, git");
        // The template road never ran.
        assert!(runner.calls().is_empty());
    }
}

//! env_status: report the on-device environment's
//! state, one line per fact: the workspace folder, the
//! shell, git, logcat, the package backend, the SDK
//! setup, and the background jobs. Probes run through
//! the runner road; facts that need no probe read from
//! the config and the store directly.

use serde_json::Value;

use crate::bgstore;
use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::runner::{shell_quote, CommandRunner};
use crate::tools::ShellToolOutcome;

/// Probe one program's presence and version line.
/// Returns "present (version)" or "not available".
pub fn probe_program(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    program: &str,
) -> String {
    let command = format!("command -v {0} && {0} --version", shell_quote(program));
    let res = runner.run(
        &command,
        &config.root,
        config.probe_timeout_ms,
        config.probe_max_output_chars,
    );
    if res.is_not_found() || res.exit_code != 0 {
        return "not available".to_owned();
    }
    let version = res
        .stdout
        .lines()
        .nth(1)
        .or_else(|| res.stdout.lines().next())
        .unwrap_or("")
        .trim()
        .to_owned();
    if version.is_empty() {
        "present".to_owned()
    } else {
        format!("present ({version})")
    }
}

/// Run env_status.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    _arguments: &Value,
) -> ShellToolOutcome {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "workspace: {}",
        if config.root.is_dir() {
            config.root.to_string_lossy().into_owned()
        } else {
            "not created yet".to_owned()
        }
    ));
    lines.push(format!("shell: {}", config.shell_path));
    lines.push(format!("git: {}", probe_program(config, runner, "git")));
    lines.push(format!(
        "logcat: {}",
        probe_program(config, runner, &config.logcat_path)
    ));
    lines.push(match pkg::linux_env_manager(config) {
        Some(manager) => {
            // The real backend: the prefix's honest
            // state, its package count, and its true
            // size on disk.
            let status = manager.status();
            let mut line = format!(
                "package backend: linux environment {} ({} package(s), {} bytes on disk)",
                status.state.as_str(),
                status.installed.len(),
                status.prefix_bytes
            );
            if !status.broken.is_empty() {
                line.push_str(&format!("; broken: {}", status.broken.join(", ")));
            }
            line
        }
        None => format!(
            "package backend: {}",
            if config.pkg_install_command.is_empty() {
                "not configured (the Linux environment is not installed yet)"
            } else {
                "configured"
            }
        ),
    });
    lines.push(format!(
        "android sdk: base packages {}, platforms {}-{} (default {})",
        config.sdk_base_packages.join(", "),
        config.sdk_api_min,
        config.sdk_api_max,
        config.sdk_api_default
    ));
    lines.push(format!("device owner route: {}", config.device_owner_route));
    let jobs = bgstore::list(config);
    let running = jobs
        .iter()
        .filter(|entry| bgstore::is_alive(config, entry))
        .count();
    lines.push(format!(
        "background jobs: {} tracked, {} running",
        jobs.len(),
        running
    ));
    ShellToolOutcome::ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn status_reports_every_fact() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![
            canned(0, "/usr/bin/git\ngit version 2.43.0", ""),
            canned(127, "", "logcat: not found"),
        ]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("git: present (git version 2.43.0)"),
            "{}",
            out.text
        );
        assert!(out.text.contains("logcat: not available"), "{}", out.text);
        assert!(
            out.text.contains("package backend: not configured"),
            "{}",
            out.text
        );
        assert!(
            out.text.contains("background jobs: 0 tracked, 0 running"),
            "{}",
            out.text
        );
    }

    #[test]
    fn status_reports_the_real_prefix_when_the_env_is_configured() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        let files_root = temp.root.join("files");
        let prefix = files_root.join("linux");
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/bash"), b"elf-bytes").unwrap();
        let mut names = std::collections::BTreeSet::new();
        names.insert("bash".to_owned());
        pa_linux_env::store::write_marker(&prefix, &names);
        let mut env = pa_linux_env::LinuxEnvConfig::default();
        env.files_root = files_root;
        config.linux_env = Some(env);
        let runner = FakeRunner::new(vec![
            canned(0, "/usr/bin/git\ngit version 2.43.0", ""),
            canned(127, "", "logcat: not found"),
        ]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text
                .contains("package backend: linux environment ready (1 package(s), "),
            "{}",
            out.text
        );
        assert!(out.text.contains("bytes on disk)"), "{}", out.text);
    }
}

//! doctor: the environment health checks, each reported
//! plainly with its own line. Checks: the workspace
//! folder is writable, the shell runs, git is present
//! (with the original's install sentence when it is
//! not), git has an identity (a note, not a failure:
//! git_commit configures one when it is missing), the
//! background store reads, and logcat is present (a
//! note, not a failure). The outcome is an error only
//! when a hard check fails.

use serde_json::Value;

use crate::bgstore;
use crate::config::ShellToolsConfig;
use crate::runner::CommandRunner;
use crate::tools::ShellToolOutcome;

/// One check line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The check's plain name.
    pub name: String,
    /// True when the check passed.
    pub ok: bool,
    /// True when a failure here fails the whole report.
    pub hard: bool,
    /// The plain detail after the name.
    pub detail: String,
}

/// Run every check and return the lines.
pub fn checks(config: &ShellToolsConfig, runner: &dyn CommandRunner) -> Vec<Check> {
    let mut out: Vec<Check> = Vec::new();
    // Workspace writable: write and remove a probe file
    // inside the state folder.
    let writable = (|| -> bool {
        let dir = config.root.join(&config.state_dir);
        if std::fs::create_dir_all(&dir).is_err() {
            return false;
        }
        let probe = dir.join("doctor-probe");
        if std::fs::write(&probe, b"ok").is_err() {
            return false;
        }
        std::fs::remove_file(&probe).is_ok()
    })();
    out.push(Check {
        name: "workspace writable".to_owned(),
        ok: writable,
        hard: true,
        detail: if writable {
            config.root.to_string_lossy().into_owned()
        } else {
            "the workspace folder could not be written".to_owned()
        },
    });
    // The shell runs.
    let shell = runner.run(
        "true",
        &config.root,
        config.probe_timeout_ms,
        config.probe_max_output_chars,
    );
    out.push(Check {
        name: "shell runs".to_owned(),
        ok: shell.exit_code == 0,
        hard: true,
        detail: config.shell_path.clone(),
    });
    // Git present.
    let git = crate::env_status::probe_program(config, runner, "git");
    let git_present = git != "not available";
    out.push(Check {
        name: "git".to_owned(),
        ok: git_present,
        hard: true,
        detail: if git_present {
            git
        } else {
            "not available here. Install the Linux environment (Settings -> Terminal -> Install) first.".to_owned()
        },
    });
    // Git identity: a note only, git_commit self-heals it.
    if git_present {
        let identity = runner.run(
            "git -c 'safe.directory=*' config user.email",
            &config.root,
            config.probe_timeout_ms,
            config.probe_max_output_chars,
        );
        let has_identity = identity.exit_code == 0 && !identity.stdout.trim().is_empty();
        out.push(Check {
            name: "git identity".to_owned(),
            ok: has_identity,
            hard: false,
            detail: if has_identity {
                "configured".to_owned()
            } else {
                "not configured; git_commit will configure the named identity on its first commit"
                    .to_owned()
            },
        });
    }
    // Background store reads.
    let jobs = bgstore::list(config);
    out.push(Check {
        name: "background store".to_owned(),
        ok: true,
        hard: true,
        detail: format!("{} job(s) tracked", jobs.len()),
    });
    // Logcat present: a note only.
    let logcat = crate::env_status::probe_program(config, runner, &config.logcat_path);
    out.push(Check {
        name: "logcat".to_owned(),
        ok: logcat != "not available",
        hard: false,
        detail: logcat,
    });
    out
}

/// Run doctor.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    _arguments: &Value,
) -> ShellToolOutcome {
    let checks = checks(config, runner);
    let mut text = String::from("Doctor report:");
    let mut hard_failed = false;
    for check in &checks {
        if check.hard && !check.ok {
            hard_failed = true;
        }
        let mark = if check.ok {
            "ok"
        } else if check.hard {
            "FAIL"
        } else {
            "note"
        };
        text.push_str(&format!("\n[{mark}] {}: {}", check.name, check.detail));
    }
    if hard_failed {
        ShellToolOutcome::error(text)
    } else {
        ShellToolOutcome::ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn healthy_host_passes_with_notes() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![
            canned(0, "", ""),                                 // shell true
            canned(0, "/usr/bin/git\ngit version 2.43.0", ""), // git probe
            canned(0, "harness@android.local", ""),            // identity
            canned(127, "", "logcat: not found"),              // logcat probe
        ]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("[ok] git: present"), "{}", out.text);
        assert!(
            out.text.contains("[note] logcat: not available"),
            "{}",
            out.text
        );
    }

    #[test]
    fn missing_git_fails_the_report() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![
            canned(0, "", ""),
            canned(127, "", "git: not found"),
            canned(127, "", "logcat: not found"),
        ]);
        let out = run(&config, &runner, &json!({}));
        assert!(out.is_error);
        assert!(
            out.text.contains("[FAIL] git: not available here"),
            "{}",
            out.text
        );
    }
}

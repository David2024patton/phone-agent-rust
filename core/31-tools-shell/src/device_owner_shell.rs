//! device_owner_shell: run a shell command through the
//! device owner route (the original's Dhizuku device
//! owner shell). This build has no device owner
//! enrollment, so the default route refuses plainly and
//! never runs the command anywhere else. The named
//! "shell" route exists for tests and a future wiring:
//! it runs the command through the ordinary runner road
//! and says so in the output, so it can never be
//! mistaken for a device owner execution.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::runner::CommandRunner;
use crate::tools::{arg_string, ShellToolOutcome};

/// The refusal for the no-route build.
pub const NO_ROUTE_TEXT: &str = "device_owner_shell needs a device owner route (the original uses Dhizuku's device owner shell). This build is not enrolled as a device owner and has no device owner route connected, so the command did not run anywhere.";

/// Run device_owner_shell.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let Some(command) =
        arg_string(arguments, "command").filter(|command| !command.trim().is_empty())
    else {
        return ShellToolOutcome::refused("Missing required argument: command");
    };
    match config.device_owner_route.as_str() {
        "none" => ShellToolOutcome::refused(NO_ROUTE_TEXT),
        "shell" => {
            let res = runner.run(
                &command,
                &config.root,
                config.probe_timeout_ms,
                config.probe_max_output_chars,
            );
            let mut text = String::from(
                "[note: ran through the ordinary shell road, not a device owner route]\n",
            );
            text.push_str(res.stdout.trim_end());
            if !res.stderr.trim().is_empty() {
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(res.stderr.trim_end());
            }
            if res.exit_code != 0 {
                return ShellToolOutcome::error(format!(
                    "{}\nexit code: {}",
                    text.trim_end(),
                    res.exit_code
                ));
            }
            ShellToolOutcome::ok(text.trim_end().to_owned())
        }
        other => ShellToolOutcome::refused(format!(
            "The device owner route '{other}' is not a route this build knows (use none or shell), so the command did not run."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn default_route_refuses_and_runs_nothing() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"command": "dpm list"}));
        assert_eq!(out.proof, "refused");
        assert_eq!(out.text, NO_ROUTE_TEXT);
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn shell_route_runs_and_labels_itself() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.device_owner_route = "shell".to_owned();
        let runner = FakeRunner::new(vec![canned(0, "ok", "")]);
        let out = run(&config, &runner, &json!({"command": "echo ok"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("not a device owner route"),
            "{}",
            out.text
        );
    }
}

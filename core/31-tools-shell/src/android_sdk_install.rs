//! android_sdk_install: install the Android build
//! toolchain into the Linux environment. The plan is
//! the original's AndroidSdkTools plan one for one: the
//! base packages from AndroidBuildToolsSetup, gradle
//! when asked, and one supported platform whose
//! android.jar the environment setup downloads. The
//! package half rides the package backend seam; the
//! android.jar download rides the environment setup
//! itself, which is not provisioned in this build yet,
//! and the tool says so plainly instead of claiming it.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::runner::CommandRunner;
use crate::tools::{arg_flag, ShellToolOutcome};

/// One install plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The Android platform (API level).
    pub api: u32,
    /// Whether gradle joins the package list.
    pub gradle: bool,
    /// The Linux packages to install.
    pub packages: Vec<String>,
}

/// Build the plan for one call. Err is the plain
/// refusal text for an unsupported platform.
pub fn plan(config: &ShellToolsConfig, arguments: &Value) -> Result<Plan, String> {
    let api = arguments
        .get("platform")
        .and_then(|value| {
            value
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .or_else(|| value.as_str().and_then(|s| s.trim().parse::<u32>().ok()))
        })
        .unwrap_or(config.sdk_api_default);
    if !(config.sdk_api_min..=config.sdk_api_max).contains(&api) {
        return Err(format!(
            "Android platform {api} is not supported. Use {}-{}.",
            config.sdk_api_min, config.sdk_api_max
        ));
    }
    let gradle = arg_flag(arguments, "gradle");
    let mut packages = config.sdk_base_packages.clone();
    if gradle {
        packages.push(config.sdk_gradle_package.clone());
    }
    Ok(Plan {
        api,
        gradle,
        packages,
    })
}

/// The plan as plain lines (the original's approval
/// preview shape, without the license paragraph, which
/// rides the environment setup's own download).
pub fn plan_text(plan: &Plan) -> String {
    let mut text = String::from("Linux packages to install:\n");
    for package in &plan.packages {
        text.push_str(&format!("  - {package}\n"));
    }
    text.push_str(&format!(
        "Plus android.jar for Android platform {} from Google's SDK repository, \
         downloaded by the Linux environment setup.",
        plan.api
    ));
    text
}

/// Run android_sdk_install.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let plan = match plan(config, arguments) {
        Ok(plan) => plan,
        Err(text) => return ShellToolOutcome::refused(text),
    };
    if config.pkg_install_command.is_empty() {
        let mut outcome =
            ShellToolOutcome::error(format!("{}\n{}", pkg::ENV_NOT_READY, plan_text(&plan)));
        outcome
            .notices
            .push(crate::diag::pkg_backend_missing_line());
        return outcome;
    }
    for name in &plan.packages {
        if !pkg::valid_package_name(name) {
            return ShellToolOutcome::refused(format!(
                "Invalid package name in the SDK plan: {name}"
            ));
        }
    }
    let command = pkg::fill_packages(&config.pkg_install_command, &plan.packages);
    let outcome = pkg::run_template(config, runner, &command, "Android SDK setup failed");
    if outcome.is_error {
        return outcome;
    }
    ShellToolOutcome::ok(format!(
        "Installed packages: {}.\nThe android.jar download for Android platform {} rides \
         the Linux environment setup and is not part of this run.",
        plan.packages.join(", "),
        plan.api
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn plan_matches_the_original() {
        let config = ShellToolsConfig::default();
        let plan = plan(&config, &json!({})).unwrap();
        assert_eq!(plan.api, 34);
        assert_eq!(plan.packages, ["openjdk-21", "d8", "apksigner", "aapt2"]);
        let plan2 = super::plan(&config, &json!({"platform": 33, "gradle": "true"})).unwrap();
        assert_eq!(plan2.api, 33);
        assert_eq!(plan2.packages.len(), 5);
        assert_eq!(plan2.packages[4], "gradle");
    }

    #[test]
    fn unsupported_platform_refuses() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"platform": 99}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("Use 26-35"), "{}", out.text);
    }

    #[test]
    fn no_backend_reports_the_plan_with_the_refusal() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({}));
        assert!(out.is_error);
        assert!(out.text.contains(pkg::ENV_NOT_READY), "{}", out.text);
        assert!(out.text.contains("openjdk-21"), "{}", out.text);
    }

    #[test]
    fn backend_install_reports_packages_and_the_jar_remainder() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_install_command = "pkg install -y {packages}".to_owned();
        let runner = FakeRunner::new(vec![canned(0, "done", "")]);
        let out = run(&config, &runner, &json!({}));
        assert!(!out.is_error, "{}", out.text);
        assert!(
            out.text.contains("Installed packages: openjdk-21"),
            "{}",
            out.text
        );
        assert!(out.text.contains("not part of this run"), "{}", out.text);
    }
}

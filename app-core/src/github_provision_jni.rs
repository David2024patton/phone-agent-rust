//! The GitHub provisioning `Core` JNI export: the native
//! method declared in
//! `app-android/src/net/itak/phoneagent/Core.java` that
//! materializes the signed-in GitHub token into the local
//! toolchain files (NG29).
//!
//! The export is a thin wire like the ones in
//! `crate::github_jni`: gather the token the shell read
//! from KeyVault, map the 01-config settings into module
//! 29-github-provision's config, call the module, and hand
//! the result back as JSON.
//!
//! Secret handling, stated once for the whole file: the
//! token argument never reaches a diagnostic line, a
//! pulse, or any string built for logging. The reply JSON
//! carries only a status, counts, and the telemetry event
//! name. Diagnostics carry the module's plain-words notes,
//! which are token free by the module's own law.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_config::Settings;
use pa_github_provision::ProvisionConfig;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Map the current settings into the provisioning crate's
/// own config shape. The crate never reads 01-config
/// itself; this is the one place the two meet.
pub(crate) fn provision_config(settings: &Settings) -> ProvisionConfig {
    ProvisionConfig {
        enabled: settings.github_provision_enabled,
        token_file_rel: PathBuf::from(&settings.github_provision_token_file_rel),
        gh_hosts_file_rel: PathBuf::from(&settings.github_provision_gh_hosts_file_rel),
        gitconfig_file_rel: PathBuf::from(&settings.github_provision_gitconfig_file_rel),
        gh_host: settings.github_provision_gh_host.clone(),
        git_user_name: settings.github_provision_git_user_name.clone(),
        git_user_email: settings.github_provision_git_user_email.clone(),
        file_mode: settings.github_provision_file_mode,
    }
}

/// The toolchain prefix the provisioning writes under:
/// the named settings folder under the app files dir.
pub(crate) fn toolchain_prefix(settings: &Settings) -> PathBuf {
    state::with_state(|state| state.files_dir.join(&settings.github_provision_prefix_rel))
        .unwrap_or_else(|| PathBuf::from(&settings.github_provision_prefix_rel))
}

/// `nativeGithubProvision(String token)`: provision the
/// toolchain files for the token the shell read from
/// KeyVault, or remove the auth files when the token is
/// empty (sign-out). Returns
/// `{"ok":bool,"provisioned":bool,"written":n,"removed":n,"event":..,"detail":..}`.
/// The token is never logged and never rides the reply.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubProvision<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &token);
    let settings = state::settings_or_default();
    let config = provision_config(&settings);
    let prefix = toolchain_prefix(&settings);
    let token_arg = if token_text.is_empty() {
        None
    } else {
        Some(token_text.as_str())
    };
    let json = match pa_github_provision::provision(&prefix, &config, token_arg) {
        Ok(report) => {
            for note in &report.diag_notes {
                state::diag_log(note);
            }
            // The strict check runs on the provisioned pass
            // only: it proves the files on disk match the
            // desired bodies before the shell reports success.
            let check = pa_github_provision::check_materialized(&prefix, &config, token_arg);
            match check {
                Ok(()) => serde_json::json!({
                    "ok": true,
                    "provisioned": report.provisioned,
                    "written": report.files_written,
                    "removed": report.files_removed,
                    "event": report.event,
                    "detail": if report.provisioned {
                        "Toolchain files provisioned for the signed-in GitHub account."
                    } else {
                        "Toolchain auth files removed."
                    },
                })
                .to_string(),
                Err(detail) => {
                    state::diag_log("github provision: materialized check failed");
                    serde_json::json!({
                        "ok": false,
                        "provisioned": report.provisioned,
                        "written": report.files_written,
                        "removed": report.files_removed,
                        "event": "github_provision_check_fail",
                        "detail": detail,
                    })
                    .to_string()
                }
            }
        }
        Err(detail) => {
            state::diag_log("github provision: provisioning failed");
            serde_json::json!({
                "ok": false,
                "provisioned": false,
                "written": 0,
                "removed": 0,
                "event": "github_provision_fail",
                "detail": detail,
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

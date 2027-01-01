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
/// Since 0.36.142 the named folder is the Linux
/// environment's prefix (the NG29 reconciliation); the
/// name of this helper predates that and stays.
pub(crate) fn toolchain_prefix(settings: &Settings) -> PathBuf {
    state::with_state(|state| state.files_dir.join(&settings.github_provision_prefix_rel))
        .unwrap_or_else(|| PathBuf::from(&settings.github_provision_prefix_rel))
}

/// The pre-0.36.142 default prefix folder name, when
/// the auth files lived beside the environment.
const STALE_PREFIX_REL: &str = "toolchain";

/// Sweep the stale auth copies a pre-0.36.142 build
/// left in the old toolchain folder (part B's NG29
/// reconciliation): once the reconciled default is in
/// force, the token file and the gh hosts file under
/// files/toolchain are inert duplicates of the live
/// ones in the environment prefix, and a stale token
/// copy must not linger. Files only, best effort,
/// counts on the diag channel; values never read.
/// A user-named prefix folder is never swept.
fn sweep_stale_toolchain_auth(settings: &Settings, config: &ProvisionConfig) {
    if settings.github_provision_prefix_rel
        != pa_config::Settings::default().github_provision_prefix_rel
    {
        return;
    }
    let Some(files_dir) = state::with_state(|state| state.files_dir.clone()) else {
        return;
    };
    let stale = files_dir.join(STALE_PREFIX_REL);
    if stale == toolchain_prefix(settings) {
        return;
    }
    let mut removed = 0usize;
    for rel in [&config.token_file_rel, &config.gh_hosts_file_rel] {
        if std::fs::remove_file(stale.join(rel)).is_ok() {
            removed += 1;
        }
    }
    if removed > 0 {
        state::diag_log(&format!(
            "github provision: swept {removed} stale auth file(s) from the pre-0.36.142 toolchain folder"
        ));
    }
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
            sweep_stale_toolchain_auth(&settings, &config);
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

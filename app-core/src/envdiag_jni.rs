//! The envdiag `Core` JNI exports and the per-run
//! registry for the CodeGraph, LSP, plugins, doctor,
//! and env_status family (module 30-tools-envdiag,
//! parity KG25).
//!
//! Secret handling: the GitHub token, when a begin
//! carries one, is held in the registry config only and
//! passed to the doctor's API probe as a header value
//! inside pa-tools-envdiag. It never reaches a diag
//! line, a pulse, or a tool result.

use std::collections::HashMap;
use std::sync::Mutex;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;

use crate::json_help::string_to_jstring;
use crate::state;

/// Map the current settings into the envdiag config.
/// The workspace root is the app workspace folder; the
/// plugins and catalog folders sit under the files dir.
pub(crate) fn envdiag_config(
    settings: &Settings,
    token: Option<String>,
) -> pa_tools_envdiag::EnvDiagConfig {
    let mut enabled: HashMap<String, bool> = HashMap::new();
    let toggles: HashMap<&str, bool> = HashMap::from([
        (
            "codegraph_explore",
            settings.tool_envdiag_codegraph_explore_enabled,
        ),
        (
            "codegraph_node",
            settings.tool_envdiag_codegraph_node_enabled,
        ),
        (
            "codegraph_impact",
            settings.tool_envdiag_codegraph_impact_enabled,
        ),
        (
            "codegraph_affected",
            settings.tool_envdiag_codegraph_affected_enabled,
        ),
        (
            "codegraph_sync",
            settings.tool_envdiag_codegraph_sync_enabled,
        ),
        ("lsp", settings.tool_envdiag_lsp_enabled),
        ("app_plugins", settings.tool_envdiag_app_plugins_enabled),
        ("doctor", settings.tool_envdiag_doctor_enabled),
        ("env_status", settings.tool_envdiag_env_status_enabled),
    ]);
    for spec in pa_tools_envdiag::TOOL_SPECS {
        let key = spec.name.strip_prefix("").unwrap_or(spec.name);
        let toggle = toggles.get(key).copied().unwrap_or(false);
        enabled.insert(spec.name.to_owned(), toggle);
    }
    let files_dir = state::with_state(|state| state.files_dir.clone())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    pa_tools_envdiag::EnvDiagConfig {
        master_enabled: settings.tools_envdiag_enabled,
        enabled,
        root: crate::workspace_jni::workspace_root(),
        plugins_dir: files_dir.join(&settings.envdiag_plugins_dir_name),
        catalog_dir: files_dir.join(&settings.envdiag_catalog_dir_name),
        index_dir_name: settings.envdiag_index_dir_name.clone(),
        max_files: settings.envdiag_max_files,
        max_file_bytes: settings.envdiag_max_file_bytes,
        max_results: settings.envdiag_max_results,
        default_impact_depth: settings.envdiag_default_impact_depth,
        default_affected_depth: settings.envdiag_default_affected_depth,
        max_depth: settings.envdiag_max_depth,
        github_api_base: settings.envdiag_github_api_base.clone(),
        github_token: token,
        github_token_file: None,
        agent_settings_access: settings.agent_settings_access.clone(),
        headline_tools: settings.envdiag_headline_tools.clone(),
    }
}

fn class_from_word(word: &str) -> ToolClass {
    match word {
        "network_read" => ToolClass::NetworkRead,
        "draft_intent" => ToolClass::DraftIntent,
        "phone_read" => ToolClass::PhoneRead,
        "world_acting" => ToolClass::WorldActing,
        "sensitive" => ToolClass::Sensitive,
        _ => ToolClass::ReadOnly,
    }
}

/// The envdiag registry installed on an agent run that
/// asked for this family.
pub struct EnvDiagRegistry {
    config: pa_tools_envdiag::EnvDiagConfig,
    inner: Mutex<pa_tools_envdiag::EnvDiagState>,
}

impl EnvDiagRegistry {
    pub(crate) fn new(config: pa_tools_envdiag::EnvDiagConfig) -> Self {
        Self {
            config,
            inner: Mutex::new(pa_tools_envdiag::EnvDiagState::default()),
        }
    }
}

impl ToolRegistry for EnvDiagRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_tools_envdiag::is_envdiag_tool(name) {
            return pa_agent_loop::EmptyRegistry.lookup(name, arguments);
        }
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let outcome = pa_tools_envdiag::run_tool(name, arguments, &self.config, &mut guard);
        for line in &outcome.diag {
            state::diag_log(line);
        }
        let base = if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        };
        base.with_proof(outcome.proof)
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_tools_envdiag::tool_definitions(&self.config)
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        pa_tools_envdiag::spec_for(name).map(|spec| ToolInfo {
            family: pa_tools_envdiag::TOOL_FAMILY.to_owned(),
            class: class_from_word(spec.class),
        })
    }
}

/// `nativeEnvDiagToolsJson()`: the toggle-filtered tool
/// definitions array from the current settings.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeEnvDiagToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.tools_envdiag_enabled {
        return string_to_jstring(&mut env, "[]");
    }
    let json = pa_tools_envdiag::tool_definitions(&envdiag_config(&settings, None)).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeEnvDiagStatus()`: the env_status report for
/// the Tools screen, as plain text.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeEnvDiagStatus<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = envdiag_config(&settings, None);
    let (text, _n) = pa_tools_envdiag::env_status::run_env_status(&config);
    string_to_jstring(&mut env, &text)
}

/// `nativeEnvDiagDoctor()`: the doctor report for the
/// Tools screen, as plain text. No token is available
/// on this surface, so the token check reports the
/// plain no-token line rather than guessing.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeEnvDiagDoctor<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let config = envdiag_config(&settings, None);
    let api = pa_tools_envdiag::github::HttpGithubApi;
    let (text, _err, _n) = pa_tools_envdiag::doctor::run_doctor(&config, &api, true);
    string_to_jstring(&mut env, &text)
}

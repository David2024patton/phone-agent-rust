//! The Azure DevOps connector `Core` JNI exports: the
//! native Azure DevOps methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_jni`: gather the arguments, call
//! pa-connector-azuredevops (module
//! 23-connector-azuredevops, which owns the behavior),
//! and hand the result back as JSON. The only logic here
//! is the production `Http` transport on ureq, which this
//! crate owns because the connector crate does no network
//! work itself, and the tool registry the agent loop
//! installs per run.
//!
//! Azure DevOps sign-in is a personal access token door
//! only: the token travels as HTTP Basic with an empty
//! user name and the token as the password. There is no
//! device flow here, by the crate's design.
//!
//! Secret handling, stated once for the whole file: the
//! personal access token and the Basic header value built
//! from it never reach a diagnostic line, a pulse, or any
//! string built for logging. Diagnostics here carry only
//! a status word or a plain-words sentence with no
//! credential in it.

use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_connector_azuredevops::Http;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every Azure DevOps request carries.
/// The value names the app making the request.
const AZURE_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the Azure DevOps
/// connector, built on ureq. The timeout comes from
/// settings (`azuredevops_request_timeout_ms`), never a
/// literal here. The value sets only the connect, read,
/// and write timeouts: there is no global deadline on a
/// request that keeps making progress (David's ruling,
/// 2026-12-22). A zero timeout in settings means no
/// timeout is set, matching ureq's own default.
pub(crate) struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// Build a transport with the Azure DevOps request
    /// timeout from `settings`.
    pub(crate) fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.azuredevops_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.azuredevops_request_timeout_ms);
            builder = builder
                .timeout_connect(timeout)
                .timeout_read(timeout)
                .timeout_write(timeout);
        }
        Self {
            agent: builder.build(),
        }
    }

    /// Read a reply body out of a ureq result. An HTTP
    /// error status still carries a body the connector
    /// parsers know how to read, so a status result yields
    /// its body the same as a success. Only a transport
    /// failure, or a body that cannot be read, is an
    /// `Err`, and its text names no reply content and no
    /// credential.
    fn body_from(result: Result<ureq::Response, ureq::Error>) -> Result<String, String> {
        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(_, response)) => response,
            Err(ureq::Error::Transport(transport)) => {
                return Err(format!(
                    "the request to Azure DevOps did not go through: {transport}"
                ));
            }
        };
        response
            .into_string()
            .map_err(|_| "the reply from Azure DevOps could not be read".to_owned())
    }
}

impl Http for UreqHttp {
    fn get_basic(&self, url: &str, user: &str, pass: &str) -> Result<String, String> {
        // The header value is a credential: it goes
        // straight onto the request and nowhere else.
        let header = pa_connector_azuredevops::basic_authorization_header(user, pass);
        let request = self
            .agent
            .get(url)
            .set("User-Agent", AZURE_USER_AGENT)
            .set("Accept", "application/json")
            .set("Authorization", &header);
        Self::body_from(request.call())
    }

    fn post_json(&self, url: &str, user: &str, pass: &str, body: &str) -> Result<String, String> {
        // The header value is a credential: it goes
        // straight onto the request and nowhere else.
        let header = pa_connector_azuredevops::basic_authorization_header(user, pass);
        let request = self
            .agent
            .post(url)
            .set("User-Agent", AZURE_USER_AGENT)
            .set("Accept", "application/json")
            .set("Content-Type", "application/json")
            .set("Authorization", &header);
        Self::body_from(request.send_string(body))
    }
}

/// The tool registry installed on an agent run that asked
/// for the Azure DevOps tools: names the connector owns
/// go to the connector's read tools, and every other name
/// falls through to the empty registry's answer.
///
/// The token lives only in this struct's memory for the
/// life of the run. It is never logged, never put in an
/// action JSON or a trail line, and dropped with the
/// registry when the session ends. With no token (absent
/// or empty at begin), Azure DevOps names answer with the
/// connector's not-connected text as an error, honestly,
/// instead of attempting a call.
pub(crate) struct AzureToolRegistry {
    http: UreqHttp,
    api_base: String,
    api_version: String,
    token: Option<String>,
}

impl AzureToolRegistry {
    /// Build the registry from settings, the token the
    /// begin JSON carried, if any, and the organization
    /// the begin JSON carried, if any. An empty token
    /// counts as no token, and an empty organization falls
    /// back to the `azuredevops_org` setting. The API base
    /// is the effective base the crate builds from the
    /// `azuredevops_base_url` setting and the organization.
    pub(crate) fn new(settings: &Settings, token: Option<String>, org: Option<String>) -> Self {
        let org = org
            .filter(|org| !org.trim().is_empty())
            .unwrap_or_else(|| settings.azuredevops_org.clone());
        Self {
            http: UreqHttp::new(settings),
            api_base: pa_connector_azuredevops::effective_base(
                &settings.azuredevops_base_url,
                &org,
            ),
            api_version: settings.azuredevops_api_version.clone(),
            token: token.filter(|token| !token.is_empty()),
        }
    }
}

impl ToolRegistry for AzureToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_connector_azuredevops::is_azure_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        let Some(token) = self.token.as_deref() else {
            return ToolOutcome::error(pa_connector_azuredevops::NOT_CONNECTED_TEXT);
        };
        let outcome = pa_connector_azuredevops::run_read_tool(
            &self.http,
            &self.api_base,
            token,
            &self.api_version,
            name,
            arguments,
        );
        if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        }
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_connector_azuredevops::tool_definitions()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_azuredevops::is_azure_tool(name) {
            Some(ToolInfo {
                family: pa_connector_azuredevops::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }
}

/// `nativeAzureHealth(String token, String org)`: check
/// that a personal access token still works, through the
/// connector's health check against
/// `GET /_apis/connectionData`, and return
/// `{"ok":bool,"login":..,"detail":..}`. The login is
/// the token owner's display name, read from the
/// connection data reply here because the health report
/// itself carries only the plain-words detail. An empty
/// `org` falls back to the `azuredevops_org` setting;
/// when neither names an organization, the answer is a
/// plain error JSON saying an organization name is
/// needed. The token is never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAzureHealth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
    org: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &token);
    let org_text = jstring_to_string(&mut env, &org);
    let settings = state::settings_or_default();
    if !settings.azuredevops_enabled {
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "Azure DevOps is switched off in settings (azuredevops_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let org = if org_text.trim().is_empty() {
        settings.azuredevops_org.clone()
    } else {
        org_text
    };
    if org.trim().is_empty() {
        state::diag_log("azure: health check refused, no organization name is set");
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "An Azure DevOps organization name is needed before this check can run. Type your organization name on the Azure DevOps screen in Settings, then try again.",
            "error": "An Azure DevOps organization name is needed before this check can run. Type your organization name on the Azure DevOps screen in Settings, then try again.",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let api_base = pa_connector_azuredevops::effective_base(&settings.azuredevops_base_url, &org);
    let http = UreqHttp::new(&settings);
    let report = pa_connector_azuredevops::check_health(
        &http,
        &api_base,
        &token_text,
        &settings.azuredevops_api_version,
    );
    let login = if report.ok {
        let url = format!(
            "{}/_apis/connectionData?api-version={}",
            api_base.trim_end_matches('/'),
            settings.azuredevops_api_version
        );
        http.get_basic(&url, pa_connector_azuredevops::BASIC_USER, &token_text)
            .ok()
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .and_then(|value| {
                value
                    .get("authenticatedUser")
                    .and_then(|user| user.get("providerDisplayName"))
                    .and_then(|login| login.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    state::diag_log(&format!("azure: health check finished, ok {}", report.ok));
    let json = serde_json::json!({
        "ok": report.ok,
        "login": login,
        "detail": report.detail,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeAzureToolsJson()`: the Azure DevOps tool
/// family definitions as a JSON string, for the shell to
/// offer the family to models.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeAzureToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = pa_connector_azuredevops::tool_definitions().to_string();
    string_to_jstring(&mut env, &json)
}

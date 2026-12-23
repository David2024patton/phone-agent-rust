//! The SourceHut connector `Core` JNI exports: the
//! native SourceHut methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_jni`: gather the arguments, call
//! pa-connector-sourcehut (module 24-connector-sourcehut,
//! which owns the behavior), and hand the result back as
//! JSON. The only logic here is the production `Http`
//! transport on ureq, which this crate owns because the
//! connector crate does no network work itself, and the
//! tool registry the agent loop installs per run.
//!
//! SourceHut sign-in is a personal access token door
//! only, and SourceHut speaks GraphQL, so the transport's
//! main call is a JSON POST with the token as a bearer.
//!
//! Secret handling, stated once for the whole file: the
//! personal access token and any reply body never reach
//! a diagnostic line, a pulse, or any string built for
//! logging. Diagnostics here carry only a status word or
//! a plain-words sentence with no values from a reply in
//! it.

use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_connector_sourcehut::Http;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every SourceHut request carries. The
/// value names the app making the request.
const SOURCEHUT_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the SourceHut
/// connector, built on ureq. The timeout comes from
/// settings (`sourcehut_request_timeout_ms`), never a
/// literal here. The value sets only the connect, read,
/// and write timeouts: there is no global deadline on a
/// request that keeps making progress (David's ruling,
/// 2026-12-22). A zero timeout in settings means no
/// timeout is set, matching ureq's own default.
pub(crate) struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// Build a transport with the SourceHut request
    /// timeout from `settings`.
    pub(crate) fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.sourcehut_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.sourcehut_request_timeout_ms);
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
    /// `Err`, and its text names no reply content.
    fn body_from(result: Result<ureq::Response, ureq::Error>) -> Result<String, String> {
        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(_, response)) => response,
            Err(ureq::Error::Transport(transport)) => {
                return Err(format!(
                    "the request to SourceHut did not go through: {transport}"
                ));
            }
        };
        response
            .into_string()
            .map_err(|_| "the reply from SourceHut could not be read".to_owned())
    }
}

impl Http for UreqHttp {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String> {
        let mut request = self
            .agent
            .get(url)
            .set("User-Agent", SOURCEHUT_USER_AGENT)
            .set("Accept", "application/json");
        if let Some(token) = bearer.filter(|token| !token.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Self::body_from(request.call())
    }

    fn post_json(&self, url: &str, bearer: Option<&str>, body: &str) -> Result<String, String> {
        let mut request = self
            .agent
            .post(url)
            .set("User-Agent", SOURCEHUT_USER_AGENT)
            .set("Accept", "application/json")
            .set("Content-Type", "application/json");
        if let Some(token) = bearer.filter(|token| !token.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Self::body_from(request.send_string(body))
    }
}

/// The tool registry installed on an agent run that asked
/// for the SourceHut tools: names the connector owns go
/// to the connector's read tools, and every other name
/// falls through to the empty registry's answer.
///
/// The token lives only in this struct's memory for the
/// life of the run. It is never logged, never put in an
/// action JSON or a trail line, and dropped with the
/// registry when the session ends. With no token (absent
/// or empty at begin), SourceHut names answer with the
/// connector's not-connected text as an error, honestly,
/// instead of attempting a call.
pub(crate) struct SourcehutToolRegistry {
    http: UreqHttp,
    meta_url: String,
    git_url: String,
    token: Option<String>,
}

impl SourcehutToolRegistry {
    /// Build the registry from settings and the token the
    /// begin JSON carried, if any. An empty token counts
    /// as no token. The service addresses come from the
    /// `sourcehut_meta_url` and `sourcehut_git_url`
    /// settings.
    pub(crate) fn new(settings: &Settings, token: Option<String>) -> Self {
        Self {
            http: UreqHttp::new(settings),
            meta_url: settings.sourcehut_meta_url.clone(),
            git_url: settings.sourcehut_git_url.clone(),
            token: token.filter(|token| !token.is_empty()),
        }
    }
}

impl ToolRegistry for SourcehutToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_connector_sourcehut::is_sourcehut_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        let Some(token) = self.token.as_deref() else {
            return ToolOutcome::error(pa_connector_sourcehut::NOT_CONNECTED_TEXT);
        };
        let outcome = pa_connector_sourcehut::run_read_tool(
            &self.http,
            &self.meta_url,
            &self.git_url,
            token,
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
        pa_connector_sourcehut::tool_definitions()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_sourcehut::is_sourcehut_tool(name) {
            Some(ToolInfo {
                family: pa_connector_sourcehut::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }
}

/// `nativeSourcehutHealth(String token)`: check that a
/// personal access token still works, through the
/// connector's health check (the profile query against
/// the meta service), and return
/// `{"ok":bool,"login":..,"detail":..}`. The login is
/// the account canonical name, read through the
/// connector's identity call here because the health
/// report itself carries only the plain-words detail.
/// The token is never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSourcehutHealth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &token);
    let settings = state::settings_or_default();
    if !settings.sourcehut_enabled {
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "SourceHut is switched off in settings (sourcehut_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let report =
        pa_connector_sourcehut::check_health(&http, &settings.sourcehut_meta_url, &token_text);
    let login = if report.ok {
        pa_connector_sourcehut::fetch_identity(&http, &settings.sourcehut_meta_url, &token_text)
            .map(|identity| identity.canonical_name)
            .unwrap_or_default()
    } else {
        String::new()
    };
    state::diag_log(&format!(
        "sourcehut: health check finished, ok {}",
        report.ok
    ));
    let json = serde_json::json!({
        "ok": report.ok,
        "login": login,
        "detail": report.detail,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeSourcehutToolsJson()`: the SourceHut tool
/// family definitions as a JSON string, for the shell to
/// offer the family to models.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeSourcehutToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = pa_connector_sourcehut::tool_definitions().to_string();
    string_to_jstring(&mut env, &json)
}

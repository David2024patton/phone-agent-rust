//! The GitLab connector `Core` JNI exports: the native
//! GitLab methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_jni`: gather the arguments, call
//! pa-connector-gitlab (module 20-connector-gitlab, which
//! owns the behavior), and hand the result back as JSON.
//! The only logic here is the production `Http` transport
//! on ureq, which this crate owns because the connector
//! crate does no network work itself, and the tool
//! registry the agent loop installs per run.
//!
//! Secret handling, stated once for the whole file: an
//! access token, a refresh token, and a poll reply body
//! never reach a diagnostic line, a pulse, or any string
//! built for logging. Diagnostics here carry only a
//! status word or a plain-words sentence with no values
//! from a reply in it. The device code is a polling
//! handle, not a user secret, but it is still never
//! written to diagnostics; it leaves this file only in
//! the request-code JSON the shell polls with.

use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_connector_gitlab::Http;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every GitLab request carries. The value
/// names the app making the request.
const GITLAB_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the GitLab
/// connector, built on ureq. The timeout comes from
/// settings (`gitlab_request_timeout_ms`), never a
/// literal here. A zero timeout in settings means no
/// timeout is set, matching ureq's own default.
pub(crate) struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// Build a transport with the GitLab request timeout
    /// from `settings`.
    pub(crate) fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.gitlab_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.gitlab_request_timeout_ms);
            builder = builder
                .timeout(timeout)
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
    /// parsers know how to read (the device flow answers
    /// its pending and error states that way), so a status
    /// result yields its body the same as a success. Only
    /// a transport failure, or a body that cannot be read,
    /// is an `Err`, and its text names no reply content.
    fn body_from(result: Result<ureq::Response, ureq::Error>) -> Result<String, String> {
        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(_, response)) => response,
            Err(ureq::Error::Transport(transport)) => {
                return Err(format!(
                    "the request to GitLab did not go through: {transport}"
                ));
            }
        };
        response
            .into_string()
            .map_err(|_| "the reply from GitLab could not be read".to_owned())
    }
}

impl Http for UreqHttp {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String> {
        let mut request = self
            .agent
            .get(url)
            .set("User-Agent", GITLAB_USER_AGENT)
            .set("Accept", "application/json");
        if let Some(token) = bearer.filter(|token| !token.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Self::body_from(request.call())
    }

    fn post_form(&self, url: &str, fields: &[(String, String)]) -> Result<String, String> {
        let pairs: Vec<(&str, &str)> = fields
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let request = self
            .agent
            .post(url)
            .set("User-Agent", GITLAB_USER_AGENT)
            .set("Accept", "application/json");
        Self::body_from(request.send_form(&pairs))
    }
}

/// The base address a call runs against: the value the
/// shell passed when it is not blank (trimmed, trailing
/// slash dropped, matching the shell preference's own
/// normalization), else the `gitlab_base_url` setting.
fn base_or_setting(settings: &Settings, base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        settings.gitlab_base_url.clone()
    } else {
        trimmed.to_owned()
    }
}

/// The tool registry installed on an agent run that asked
/// for the GitLab tools: names the connector owns go to
/// the connector's read tools, and every other name falls
/// through to the empty registry's answer.
///
/// The token lives only in this struct's memory for the
/// life of the run. It is never logged, never put in an
/// action JSON or a trail line, and dropped with the
/// registry when the session ends. With no token (absent
/// or empty at begin), GitLab names answer with the
/// connector's not-connected text as an error, honestly,
/// instead of attempting a call.
pub(crate) struct GitlabToolRegistry {
    http: UreqHttp,
    base_url: String,
    token: Option<String>,
}

impl GitlabToolRegistry {
    /// Build the registry from settings, the token the
    /// begin JSON carried, if any, and the instance base
    /// URL the begin JSON carried, if any. An empty token
    /// counts as no token, and an empty base URL falls
    /// back to the `gitlab_base_url` setting.
    pub(crate) fn new(
        settings: &Settings,
        token: Option<String>,
        base_url: Option<String>,
    ) -> Self {
        Self {
            http: UreqHttp::new(settings),
            base_url: base_url
                .filter(|base| !base.trim().is_empty())
                .unwrap_or_else(|| settings.gitlab_base_url.clone()),
            token: token.filter(|token| !token.is_empty()),
        }
    }
}

impl ToolRegistry for GitlabToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_connector_gitlab::is_gitlab_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        let Some(token) = self.token.as_deref() else {
            return ToolOutcome::error(pa_connector_gitlab::NOT_CONNECTED_TEXT);
        };
        let outcome =
            pa_connector_gitlab::run_read_tool(&self.http, &self.base_url, token, name, arguments);
        if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        }
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_connector_gitlab::tool_definitions()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_gitlab::is_gitlab_tool(name) {
            Some(ToolInfo {
                family: pa_connector_gitlab::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }
}

/// The plain fail JSON for the sign-in calls when the
/// GitLab connector is switched off in settings.
fn switched_off_json() -> String {
    serde_json::json!({
        "ok": false,
        "error": "GitLab is switched off in settings (gitlab_enabled is false), so this cannot run.",
    })
    .to_string()
}

/// `nativeGitlabRequestCode(String baseUrl)`: start the
/// OAuth device flow. POSTs the client id and the scope
/// string from settings to the device code URL the crate
/// builds from the base address the shell passes (its
/// editable preference, seeded from the `gitlab_base_url`
/// setting; an empty value falls back to that setting)
/// and returns
/// `{"ok":true,"user_code":..,"verification_uri":..,
/// "device_code":..,"expires_in":..,"interval":..}` on
/// success, or `{"ok":false,"error":"plain words"}` on
/// failure. When no client id is set yet, the answer
/// carries `no_client_id` and says plainly that the app
/// registration at GitLab is not finished. The device
/// code is returned only in this JSON, so the shell can
/// poll with it; it is never written to diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGitlabRequestCode<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    base_url: JString<'local>,
) -> JString<'local> {
    let base_text = jstring_to_string(&mut env, &base_url);
    let settings = state::settings_or_default();
    let base = base_or_setting(&settings, &base_text);
    if !settings.gitlab_enabled {
        state::diag_log("gitlab: device code request refused, gitlab_enabled is false");
        return string_to_jstring(&mut env, &switched_off_json());
    }
    if settings.gitlab_client_id.trim().is_empty() {
        state::diag_log("gitlab: device code request refused, no client id is set");
        let json = serde_json::json!({
            "ok": false,
            "no_client_id": true,
            "error": "GitLab sign-in is still being set up: the AlphaAide app registration at GitLab is not finished yet, so there is no client ID to sign in with.",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let fields = pa_connector_gitlab::build_device_code_request(
        &settings.gitlab_client_id,
        &settings.gitlab_scopes,
    );
    let device_code_url = pa_connector_gitlab::device_code_url(&base);
    let json = match http.post_form(&device_code_url, &fields) {
        Err(_) => {
            state::diag_log("gitlab: device code request failed, GitLab could not be reached");
            serde_json::json!({
                "ok": false,
                "error": "GitLab could not be reached, so sign-in cannot start. Check the connection and try again.",
            })
            .to_string()
        }
        Ok(body) => match pa_connector_gitlab::parse_device_code_response(&body) {
            Ok(grant) => {
                state::diag_log("gitlab: device code ready, waiting for it to be entered");
                serde_json::json!({
                    "ok": true,
                    "user_code": grant.user_code,
                    "verification_uri": grant.verification_uri,
                    "device_code": grant.device_code,
                    "expires_in": grant.expires_in,
                    "interval": grant.interval,
                })
                .to_string()
            }
            Err(_) => {
                state::diag_log("gitlab: device code reply could not be read");
                serde_json::json!({
                    "ok": false,
                    "error": "GitLab sent back a sign-in reply this app could not read, so sign-in cannot start.",
                })
                .to_string()
            }
        },
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeGitlabPoll(String deviceCode, String
/// baseUrl)`: poll the token URL (built from the same
/// base address the code request used) once for the
/// device code and return
/// `{"status":"pending"|"slow_down"|"done"|"expired"|
/// "denied"|"error", ...}`. A done answer also carries
/// `access_token`, `scope`, and `refresh_token` when
/// GitLab sent one.
///
/// The reply body and the token itself never reach any
/// diagnostic line, log, or pulse: the only diagnostic
/// this call writes is the status word.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGitlabPoll<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    device_code: JString<'local>,
    base_url: JString<'local>,
) -> JString<'local> {
    let device_code_text = jstring_to_string(&mut env, &device_code);
    let base_text = jstring_to_string(&mut env, &base_url);
    let settings = state::settings_or_default();
    let base = base_or_setting(&settings, &base_text);
    if !settings.gitlab_enabled {
        state::diag_log("gitlab: poll status error");
        let json = serde_json::json!({
            "status": "error",
            "error": "GitLab is switched off in settings (gitlab_enabled is false), so this cannot run.",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let fields =
        pa_connector_gitlab::build_poll_request(&settings.gitlab_client_id, &device_code_text);
    let token_url = pa_connector_gitlab::token_url(&base);
    let outcome = match http.post_form(&token_url, &fields) {
        Ok(body) => Some(pa_connector_gitlab::parse_poll_response(&body)),
        Err(_) => None,
    };
    let (status, json) = match outcome {
        Some(pa_connector_gitlab::PollOutcome::Pending) => {
            ("pending", serde_json::json!({ "status": "pending" }))
        }
        Some(pa_connector_gitlab::PollOutcome::SlowDown) => {
            ("slow_down", serde_json::json!({ "status": "slow_down" }))
        }
        Some(pa_connector_gitlab::PollOutcome::Done {
            access_token,
            refresh_token,
            scope,
        }) => {
            let mut object = serde_json::json!({
                "status": "done",
                "access_token": access_token,
                "scope": scope,
            });
            if let Some(refresh) = refresh_token {
                object["refresh_token"] = serde_json::Value::String(refresh);
            }
            ("done", object)
        }
        Some(pa_connector_gitlab::PollOutcome::Expired) => {
            ("expired", serde_json::json!({ "status": "expired" }))
        }
        Some(pa_connector_gitlab::PollOutcome::Denied) => {
            ("denied", serde_json::json!({ "status": "denied" }))
        }
        Some(pa_connector_gitlab::PollOutcome::Error(_)) | None => (
            "error",
            serde_json::json!({
                "status": "error",
                "error": "GitLab could not finish the sign-in. Try the sign-in again.",
            }),
        ),
    };
    // Only the status word is ever logged for a poll.
    state::diag_log(&format!("gitlab: poll status {status}"));
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeGitlabHealth(String token, String baseUrl)`:
/// check that a token still works, through the
/// connector's health check against `GET /user`, and
/// return `{"ok":bool,"login":..,"detail":..}`. An empty
/// `baseUrl` falls back to the `gitlab_base_url`
/// setting. The login is read from the `/user` reply
/// here (GitLab names that field `username`) because the
/// health report itself carries only the plain-words
/// detail. The token is never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGitlabHealth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
    base_url: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &token);
    let base_text = jstring_to_string(&mut env, &base_url);
    let settings = state::settings_or_default();
    if !settings.gitlab_enabled {
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "GitLab is switched off in settings (gitlab_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let base_url = if base_text.trim().is_empty() {
        settings.gitlab_base_url.clone()
    } else {
        base_text
    };
    let http = UreqHttp::new(&settings);
    let report = pa_connector_gitlab::check_health(&http, &base_url, &token_text);
    let login = if report.ok {
        let user_url = format!("{}/user", pa_connector_gitlab::api_base(&base_url));
        http.get(&user_url, Some(&token_text))
            .ok()
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .and_then(|value| {
                value
                    .get("username")
                    .and_then(|login| login.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    state::diag_log(&format!("gitlab: health check finished, ok {}", report.ok));
    let json = serde_json::json!({
        "ok": report.ok,
        "login": login,
        "detail": report.detail,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeGitlabToolsJson()`: the GitLab tool family
/// definitions as a JSON string, for the shell to offer
/// the family to models.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGitlabToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = pa_connector_gitlab::tool_definitions().to_string();
    string_to_jstring(&mut env, &json)
}

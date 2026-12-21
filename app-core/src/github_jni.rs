//! The GitHub connector `Core` JNI exports: the native
//! GitHub methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::provider_jni`: gather the arguments, call
//! pa-connector-github (module 19-connector-github, which
//! owns the behavior), and hand the result back as JSON.
//! The only logic here is the production `Http` transport
//! on ureq, which this crate owns because the connector
//! crate does no network work itself, and the composite
//! tool registry the agent loop installs per run.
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
use pa_connector_github::Http;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every GitHub request carries. GitHub
/// refuses requests without one, and the value names the
/// app making the request.
const GITHUB_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the GitHub
/// connector, built on ureq. The timeout comes from
/// settings (`github_request_timeout_ms`), never a
/// literal here. A zero timeout in settings means no
/// timeout is set, matching ureq's own default.
pub(crate) struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// Build a transport with the GitHub request timeout
    /// from `settings`.
    pub(crate) fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.github_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.github_request_timeout_ms);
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
                    "the request to GitHub did not go through: {transport}"
                ));
            }
        };
        response
            .into_string()
            .map_err(|_| "the reply from GitHub could not be read".to_owned())
    }
}

impl Http for UreqHttp {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String> {
        let mut request = self
            .agent
            .get(url)
            .set("User-Agent", GITHUB_USER_AGENT)
            .set("Accept", "application/vnd.github+json");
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
            .set("User-Agent", GITHUB_USER_AGENT)
            .set("Accept", "application/json");
        Self::body_from(request.send_form(&pairs))
    }
}

/// The composite tool registry installed on an agent run
/// that asked for the GitHub tools: names the connector
/// owns go to the connector's read tools, and every other
/// name falls through to the empty registry's answer.
///
/// The token lives only in this struct's memory for the
/// life of the run. It is never logged, never put in an
/// action JSON or a trail line, and dropped with the
/// registry when the session ends. With no token (absent
/// or empty at begin), GitHub names answer with the
/// connector's not-connected text as an error, honestly,
/// instead of attempting a call.
pub(crate) struct GithubToolRegistry {
    http: UreqHttp,
    api_base: String,
    token: Option<String>,
}

impl GithubToolRegistry {
    /// Build the registry from settings and the token the
    /// begin JSON carried, if any. An empty token counts
    /// as no token.
    pub(crate) fn new(settings: &Settings, token: Option<String>) -> Self {
        Self {
            http: UreqHttp::new(settings),
            api_base: settings.github_api_base.clone(),
            token: token.filter(|token| !token.is_empty()),
        }
    }
}

impl ToolRegistry for GithubToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_connector_github::is_github_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        let Some(token) = self.token.as_deref() else {
            return ToolOutcome::error(pa_connector_github::NOT_CONNECTED_TEXT);
        };
        let outcome =
            pa_connector_github::run_read_tool(&self.http, &self.api_base, token, name, arguments);
        if outcome.is_error {
            ToolOutcome::error(outcome.text)
        } else {
            ToolOutcome::ok(outcome.text)
        }
    }

    fn tool_schemas(&self) -> serde_json::Value {
        pa_connector_github::tool_definitions()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_github::is_github_tool(name) {
            Some(ToolInfo {
                family: pa_connector_github::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }
}

/// The plain fail JSON for the sign-in calls when the
/// GitHub connector is switched off in settings.
fn switched_off_json() -> String {
    serde_json::json!({
        "ok": false,
        "error": "GitHub is switched off in settings (github_enabled is false), so this cannot run.",
    })
    .to_string()
}

/// `nativeGithubRequestCode()`: start the OAuth device
/// flow. POSTs the client id and the scope string from
/// settings to the device code URL and returns
/// `{"ok":true,"user_code":..,"verification_uri":..,
/// "device_code":..,"expires_in":..,"interval":..}` on
/// success, or `{"ok":false,"error":"plain words"}` on
/// failure. The device code is returned only in this
/// JSON, so the shell can poll with it; it is never
/// written to diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubRequestCode<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.github_enabled {
        state::diag_log("github: device code request refused, github_enabled is false");
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let http = UreqHttp::new(&settings);
    let fields = pa_connector_github::build_device_code_request(
        &settings.github_client_id,
        &settings.github_scopes,
    );
    let json = match http.post_form(&settings.github_device_code_url, &fields) {
        Err(_) => {
            state::diag_log("github: device code request failed, GitHub could not be reached");
            serde_json::json!({
                "ok": false,
                "error": "GitHub could not be reached, so sign-in cannot start. Check the connection and try again.",
            })
            .to_string()
        }
        Ok(body) => match pa_connector_github::parse_device_code_response(&body) {
            Ok(grant) => {
                state::diag_log("github: device code ready, waiting for it to be entered");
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
                state::diag_log("github: device code reply could not be read");
                serde_json::json!({
                    "ok": false,
                    "error": "GitHub sent back a sign-in reply this app could not read, so sign-in cannot start.",
                })
                .to_string()
            }
        },
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeGithubPoll(String deviceCode)`: poll the token
/// URL once for the device code and return
/// `{"status":"pending"|"slow_down"|"done"|"expired"|
/// "denied"|"error", ...}`. A done answer also carries
/// `access_token`, `scope`, and `refresh_token` when
/// GitHub sent one.
///
/// The reply body and the token itself never reach any
/// diagnostic line, log, or pulse: the only diagnostic
/// this call writes is the status word.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubPoll<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    device_code: JString<'local>,
) -> JString<'local> {
    let device_code_text = jstring_to_string(&mut env, &device_code);
    let settings = state::settings_or_default();
    if !settings.github_enabled {
        state::diag_log("github: poll status error");
        let json = serde_json::json!({
            "status": "error",
            "error": "GitHub is switched off in settings (github_enabled is false), so this cannot run.",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let fields =
        pa_connector_github::build_poll_request(&settings.github_client_id, &device_code_text);
    let outcome = match http.post_form(&settings.github_token_url, &fields) {
        Ok(body) => Some(pa_connector_github::parse_poll_response(&body)),
        Err(_) => None,
    };
    let (status, json) = match outcome {
        Some(pa_connector_github::PollOutcome::Pending) => {
            ("pending", serde_json::json!({ "status": "pending" }))
        }
        Some(pa_connector_github::PollOutcome::SlowDown) => {
            ("slow_down", serde_json::json!({ "status": "slow_down" }))
        }
        Some(pa_connector_github::PollOutcome::Done {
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
        Some(pa_connector_github::PollOutcome::Expired) => {
            ("expired", serde_json::json!({ "status": "expired" }))
        }
        Some(pa_connector_github::PollOutcome::Denied) => {
            ("denied", serde_json::json!({ "status": "denied" }))
        }
        Some(pa_connector_github::PollOutcome::Error(_)) | None => (
            "error",
            serde_json::json!({
                "status": "error",
                "error": "GitHub could not finish the sign-in. Try the sign-in again.",
            }),
        ),
    };
    // Only the status word is ever logged for a poll.
    state::diag_log(&format!("github: poll status {status}"));
    string_to_jstring(&mut env, &json.to_string())
}

/// `nativeGithubHealth(String token)`: check that a
/// token still works, through the connector's health
/// check against `GET /user`, and return
/// `{"ok":bool,"login":..,"detail":..}`. The login is
/// read from the `/user` reply here because the health
/// report itself carries only the plain-words detail.
/// The token is never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubHealth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &token);
    let settings = state::settings_or_default();
    if !settings.github_enabled {
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "GitHub is switched off in settings (github_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let report = pa_connector_github::check_health(&http, &settings.github_api_base, &token_text);
    let login = if report.ok {
        let user_url = format!("{}/user", settings.github_api_base.trim_end_matches('/'));
        http.get(&user_url, Some(&token_text))
            .ok()
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .and_then(|value| {
                value
                    .get("login")
                    .and_then(|login| login.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    state::diag_log(&format!("github: health check finished, ok {}", report.ok));
    let json = serde_json::json!({
        "ok": report.ok,
        "login": login,
        "detail": report.detail,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeGithubToolsJson()`: the GitHub tool family
/// definitions as a JSON string, for the shell to offer
/// the family to models.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = pa_connector_github::tool_definitions().to_string();
    string_to_jstring(&mut env, &json)
}

//! The Bitbucket connector `Core` JNI exports: the
//! native Bitbucket methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_jni`: gather the arguments, call
//! pa-connector-bitbucket (module 22-connector-bitbucket,
//! which owns the behavior), and hand the result back as
//! JSON. The only logic here is the production `Http`
//! transport on ureq, which this crate owns because the
//! connector crate does no network work itself, and the
//! tool registry the agent loop installs per run.
//!
//! Bitbucket sign-in is a token door only: the account
//! email plus an Atlassian API token, sent as HTTP Basic.
//! There is no OAuth flow here, by the crate's design.
//!
//! Secret handling, stated once for the whole file: the
//! API token, the email and token pair, and the Basic
//! header value built from them never reach a diagnostic
//! line, a pulse, or any string built for logging.
//! Diagnostics here carry only a status word or a
//! plain-words sentence with no credential in it.

use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_connector_bitbucket::Http;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every Bitbucket request carries. The
/// value names the app making the request.
const BITBUCKET_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the Bitbucket
/// connector, built on ureq. The timeout comes from
/// settings (`bitbucket_request_timeout_ms`), never a
/// literal here. The value sets only the connect, read,
/// and write timeouts: there is no global deadline on a
/// request that keeps making progress (David's ruling,
/// 2026-12-22). A zero timeout in settings means no
/// timeout is set, matching ureq's own default.
pub(crate) struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// Build a transport with the Bitbucket request
    /// timeout from `settings`.
    pub(crate) fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.bitbucket_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.bitbucket_request_timeout_ms);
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
                    "the request to Bitbucket did not go through: {transport}"
                ));
            }
        };
        response
            .into_string()
            .map_err(|_| "the reply from Bitbucket could not be read".to_owned())
    }
}

impl Http for UreqHttp {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String> {
        let mut request = self
            .agent
            .get(url)
            .set("User-Agent", BITBUCKET_USER_AGENT)
            .set("Accept", "application/json");
        if let Some(token) = bearer.filter(|token| !token.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Self::body_from(request.call())
    }

    fn get_basic(&self, url: &str, user: &str, pass: &str) -> Result<String, String> {
        // The header value is a credential: it goes
        // straight onto the request and nowhere else.
        let header = pa_connector_bitbucket::basic_authorization(user, pass);
        let request = self
            .agent
            .get(url)
            .set("User-Agent", BITBUCKET_USER_AGENT)
            .set("Accept", "application/json")
            .set("Authorization", &header);
        Self::body_from(request.call())
    }
}

/// The tool registry installed on an agent run that asked
/// for the Bitbucket tools: names the connector owns go
/// to the connector's read tools, and every other name
/// falls through to the empty registry's answer.
///
/// The email and token live only in this struct's memory
/// for the life of the run. They are never logged, never
/// put in an action JSON or a trail line, and dropped
/// with the registry when the session ends. With no
/// token or no email (absent or empty at begin),
/// Bitbucket names answer with the connector's
/// not-connected text as an error, honestly, instead of
/// attempting a call.
pub(crate) struct BitbucketToolRegistry {
    http: UreqHttp,
    api_base: String,
    email: Option<String>,
    token: Option<String>,
}

impl BitbucketToolRegistry {
    /// Build the registry from settings and the email and
    /// token the begin JSON carried, if any. An empty
    /// email or token counts as not carried.
    pub(crate) fn new(settings: &Settings, email: Option<String>, token: Option<String>) -> Self {
        Self {
            http: UreqHttp::new(settings),
            api_base: settings.bitbucket_api_base.clone(),
            email: email.filter(|email| !email.trim().is_empty()),
            token: token.filter(|token| !token.is_empty()),
        }
    }
}

impl ToolRegistry for BitbucketToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_connector_bitbucket::is_bitbucket_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        let (Some(email), Some(token)) = (self.email.as_deref(), self.token.as_deref()) else {
            return ToolOutcome::error(pa_connector_bitbucket::NOT_CONNECTED_TEXT);
        };
        let outcome = pa_connector_bitbucket::run_read_tool(
            &self.http,
            &self.api_base,
            email,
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
        pa_connector_bitbucket::tool_definitions()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_bitbucket::is_bitbucket_tool(name) {
            Some(ToolInfo {
                family: pa_connector_bitbucket::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }
}

/// `nativeBitbucketHealth(String email, String token)`:
/// check that an email and API token pair still works,
/// through the connector's health check against
/// `GET /user`, and return
/// `{"ok":bool,"login":..,"detail":..}`. The login is
/// the account display name, read from the `/user` reply
/// here because the health report itself carries only
/// the plain-words detail. The email, the token, and the
/// pair together are never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBitbucketHealth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    email: JString<'local>,
    token: JString<'local>,
) -> JString<'local> {
    let email_text = jstring_to_string(&mut env, &email);
    let token_text = jstring_to_string(&mut env, &token);
    let settings = state::settings_or_default();
    if !settings.bitbucket_enabled {
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "Bitbucket is switched off in settings (bitbucket_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let report = pa_connector_bitbucket::check_health(
        &http,
        &settings.bitbucket_api_base,
        &email_text,
        &token_text,
    );
    let login = if report.ok {
        let user_url = format!("{}/user", settings.bitbucket_api_base.trim_end_matches('/'));
        http.get_basic(&user_url, &email_text, &token_text)
            .ok()
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .and_then(|value| {
                value
                    .get("display_name")
                    .and_then(|login| login.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    state::diag_log(&format!(
        "bitbucket: health check finished, ok {}",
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

/// `nativeBitbucketToolsJson()`: the Bitbucket tool
/// family definitions as a JSON string, for the shell to
/// offer the family to models.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeBitbucketToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = pa_connector_bitbucket::tool_definitions().to_string();
    string_to_jstring(&mut env, &json)
}

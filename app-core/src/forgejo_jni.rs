//! The Forgejo connector `Core` JNI exports: the native
//! Forgejo, Gitea, and Codeberg methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::github_jni`: gather the arguments, call
//! pa-connector-forgejo (module 21-connector-forgejo,
//! which owns the behavior), and hand the result back as
//! JSON. The only logic here is the production `Http`
//! transport on ureq, which this crate owns because the
//! connector crate does no network work itself, and the
//! tool registry the agent loop installs per run.
//!
//! Secret handling, stated once for the whole file: an
//! access token, a refresh token, a PKCE verifier, and a
//! token reply body never reach a diagnostic line, a
//! pulse, or any string built for logging. Diagnostics
//! here carry only a status word or a plain-words
//! sentence with no values from a reply in it.

use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_config::Settings;
use pa_connector_forgejo::Http;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every Forgejo family request carries.
/// The value names the app making the request.
const FORGEJO_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the Forgejo
/// connector, built on ureq. The timeout comes from
/// settings (`forgejo_request_timeout_ms`), never a
/// literal here. The value sets only the connect, read,
/// and write timeouts: there is no global deadline on a
/// request that keeps making progress (David's ruling,
/// 2026-12-22). A zero timeout in settings means no
/// timeout is set, matching ureq's own default.
pub(crate) struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// Build a transport with the Forgejo request timeout
    /// from `settings`.
    pub(crate) fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.forgejo_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.forgejo_request_timeout_ms);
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
                    "the request to the instance did not go through: {transport}"
                ));
            }
        };
        response
            .into_string()
            .map_err(|_| "the reply from the instance could not be read".to_owned())
    }
}

impl Http for UreqHttp {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<String, String> {
        let mut request = self
            .agent
            .get(url)
            .set("User-Agent", FORGEJO_USER_AGENT)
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
            .set("User-Agent", FORGEJO_USER_AGENT)
            .set("Accept", "application/json");
        Self::body_from(request.send_form(&pairs))
    }
}

/// The tool registry installed on an agent run that asked
/// for the Forgejo tools: names the connector owns go to
/// the connector's read tools, and every other name falls
/// through to the empty registry's answer.
///
/// The token lives only in this struct's memory for the
/// life of the run. It is never logged, never put in an
/// action JSON or a trail line, and dropped with the
/// registry when the session ends. With no token (absent
/// or empty at begin), Forgejo names answer with the
/// connector's not-connected text as an error, honestly,
/// instead of attempting a call.
pub(crate) struct ForgejoToolRegistry {
    http: UreqHttp,
    instance_url: String,
    token: Option<String>,
}

impl ForgejoToolRegistry {
    /// Build the registry from settings, the token the
    /// begin JSON carried, if any, and the instance
    /// address the begin JSON carried, if any. An empty
    /// token counts as no token, and an empty instance
    /// address falls back to the `forgejo_instance_url`
    /// setting.
    pub(crate) fn new(
        settings: &Settings,
        token: Option<String>,
        instance_url: Option<String>,
    ) -> Self {
        Self {
            http: UreqHttp::new(settings),
            instance_url: instance_url
                .filter(|instance| !instance.trim().is_empty())
                .unwrap_or_else(|| settings.forgejo_instance_url.clone()),
            token: token.filter(|token| !token.is_empty()),
        }
    }
}

impl ToolRegistry for ForgejoToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if !pa_connector_forgejo::is_forgejo_tool(name) {
            return EmptyRegistry.lookup(name, arguments);
        }
        let Some(token) = self.token.as_deref() else {
            return ToolOutcome::error(pa_connector_forgejo::NOT_CONNECTED_TEXT);
        };
        let outcome = pa_connector_forgejo::run_read_tool(
            &self.http,
            &self.instance_url,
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
        pa_connector_forgejo::tool_definitions()
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_forgejo::is_forgejo_tool(name) {
            Some(ToolInfo {
                family: pa_connector_forgejo::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }
}

/// The plain fail JSON for the sign-in calls when the
/// Forgejo connector is switched off in settings.
fn switched_off_json() -> String {
    serde_json::json!({
        "ok": false,
        "error": "Forgejo is switched off in settings (forgejo_enabled is false), so this cannot run.",
    })
    .to_string()
}

/// The instance address to use for one call: the
/// argument when it is not empty, else the
/// `forgejo_instance_url` setting.
fn instance_or_setting(settings: &Settings, instance_url: &str) -> String {
    if instance_url.trim().is_empty() {
        settings.forgejo_instance_url.clone()
    } else {
        instance_url.to_owned()
    }
}

/// The client id to use for one call: the argument
/// (the shell's editable preference, seeded from the
/// setting) when it is not empty, else the
/// `forgejo_client_id` setting. The returned value is
/// trimmed, so an all-blank pair of sources reads as
/// empty and the caller refuses plainly.
fn client_or_setting(settings: &Settings, client_id: &str) -> String {
    let trimmed = client_id.trim();
    if trimmed.is_empty() {
        settings.forgejo_client_id.trim().to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// The fail JSON for the OAuth calls when no client id
/// is set for the instance.
fn no_client_id_json() -> String {
    serde_json::json!({
        "ok": false,
        "error": "No OAuth app ID is set for this instance, so the browser sign-in cannot start. The token door is the way in: paste a personal access token from the instance instead.",
    })
    .to_string()
}

/// Turn a token grant into the success JSON the OAuth
/// exports share. The token values leave this file only
/// in this JSON, for the shell to store; they are never
/// written to diagnostics.
fn grant_json(grant: &pa_connector_forgejo::TokenGrant) -> String {
    serde_json::json!({
        "ok": true,
        "token": grant.access_token,
        "refresh": grant.refresh_token,
        "expires_in": grant.expires_in,
    })
    .to_string()
}

/// `nativeForgejoSetup(String instanceUrl, String
/// clientId)`: the OAuth setup check for the connect
/// screen, returning `{"ok":bool,"state":..,"detail":..,
/// "steps":[..]}`. The check is pure: no network call is
/// made. Diagnostics carry only the state word, never
/// the instance address or the client id.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForgejoSetup<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    instance_url: JString<'local>,
    client_id: JString<'local>,
) -> JString<'local> {
    let instance_text = jstring_to_string(&mut env, &instance_url);
    let client_text = jstring_to_string(&mut env, &client_id);
    let settings = state::settings_or_default();
    if !settings.forgejo_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let instance = instance_or_setting(&settings, &instance_text);
    let client_id = client_or_setting(&settings, &client_text);
    let setup = pa_connector_forgejo::oauth_setup::assess(
        &instance,
        &client_id,
        settings.forgejo_instance_url_max_chars,
    );
    state::diag_log(&format!(
        "forgejo: oauth setup checked, state {}",
        setup.state_word()
    ));
    let json = serde_json::json!({
        "ok": setup.is_ready(),
        "state": setup.state_word(),
        "detail": setup.sentence(),
        "steps": pa_connector_forgejo::oauth_setup::registration_steps(
            &settings.forgejo_redirect_uri,
        ),
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// The fail JSON for the OAuth calls when the setup
/// check refuses the instance or the client id, with
/// the check's plain sentence as the error.
fn setup_refusal_json(settings: &Settings, instance: &str, client_id: &str) -> Option<String> {
    let setup = pa_connector_forgejo::oauth_setup::assess(
        instance,
        client_id,
        settings.forgejo_instance_url_max_chars,
    );
    if setup.is_ready() {
        None
    } else {
        state::diag_log(&format!(
            "forgejo: oauth call refused, state {}",
            setup.state_word()
        ));
        Some(
            serde_json::json!({
                "ok": false,
                "error": setup.sentence(),
            })
            .to_string(),
        )
    }
}

/// `nativeForgejoChallenge(String verifier)`: build the
/// PKCE S256 challenge for a verifier the shell made,
/// returning `{"ok":true,"challenge":..}`. A verifier
/// that does not fit RFC 7636 gets an error JSON saying
/// so in plain words. The verifier itself is never
/// logged or echoed back.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForgejoChallenge<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    verifier: JString<'local>,
) -> JString<'local> {
    let verifier_text = jstring_to_string(&mut env, &verifier);
    let settings = state::settings_or_default();
    if !settings.forgejo_enabled {
        state::diag_log("forgejo: challenge refused, forgejo_enabled is false");
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let json = if pa_connector_forgejo::pkce::is_valid_verifier(&verifier_text) {
        state::diag_log("forgejo: PKCE challenge built");
        serde_json::json!({
            "ok": true,
            "challenge": pa_connector_forgejo::pkce::generate_challenge(&verifier_text),
        })
        .to_string()
    } else {
        state::diag_log("forgejo: challenge refused, the verifier is not valid");
        serde_json::json!({
            "ok": false,
            "error": "That sign-in verifier is not valid: a PKCE verifier must be 43 to 128 characters of letters, digits, dashes, dots, underscores, or tildes. Make a fresh verifier and try again.",
        })
        .to_string()
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeForgejoExchange(String instanceUrl, String
/// code, String verifier, String clientId)`: trade the
/// code the browser came back with, plus the PKCE
/// verifier, for a token, returning
/// `{"ok":true,"token":..,"refresh":..,"expires_in":..}`
/// or `{"ok":false,"error":..}`. An empty instance
/// address falls back to the `forgejo_instance_url`
/// setting, and an empty client id falls back to the
/// `forgejo_client_id` setting, so the shell's editable
/// preferences are the values that actually run. When
/// no client id is set in either place, the error says
/// plainly that no OAuth app ID is set for this
/// instance and the token door is the way in. The
/// code, the verifier, and the token never reach
/// diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForgejoExchange<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    instance_url: JString<'local>,
    code: JString<'local>,
    verifier: JString<'local>,
    client_id: JString<'local>,
) -> JString<'local> {
    let instance_text = jstring_to_string(&mut env, &instance_url);
    let code_text = jstring_to_string(&mut env, &code);
    let verifier_text = jstring_to_string(&mut env, &verifier);
    let client_text = jstring_to_string(&mut env, &client_id);
    let settings = state::settings_or_default();
    if !settings.forgejo_enabled {
        state::diag_log("forgejo: exchange refused, forgejo_enabled is false");
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let client_id = client_or_setting(&settings, &client_text);
    if client_id.is_empty() {
        state::diag_log("forgejo: exchange refused, no OAuth app ID is set");
        return string_to_jstring(&mut env, &no_client_id_json());
    }
    let instance = instance_or_setting(&settings, &instance_text);
    if let Some(refusal) = setup_refusal_json(&settings, &instance, &client_id) {
        return string_to_jstring(&mut env, &refusal);
    }
    let http = UreqHttp::new(&settings);
    let json = match pa_connector_forgejo::exchange_code(
        &http,
        &instance,
        &client_id,
        &code_text,
        &settings.forgejo_redirect_uri,
        &verifier_text,
    ) {
        Ok(grant) => {
            state::diag_log("forgejo: sign-in code exchanged for a token");
            grant_json(&grant)
        }
        Err(_) => {
            state::diag_log("forgejo: sign-in code exchange failed");
            serde_json::json!({
                "ok": false,
                "error": "The instance could not finish the sign-in. The code may have expired. Start the sign-in again.",
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeForgejoRefresh(String instanceUrl, String
/// refreshToken, String clientId)`: trade a refresh
/// token for a fresh access token, with the same reply
/// shape as the exchange and the same client id
/// fallback to the `forgejo_client_id` setting. The
/// refresh token never reaches diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForgejoRefresh<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    instance_url: JString<'local>,
    refresh_token: JString<'local>,
    client_id: JString<'local>,
) -> JString<'local> {
    let instance_text = jstring_to_string(&mut env, &instance_url);
    let refresh_text = jstring_to_string(&mut env, &refresh_token);
    let client_text = jstring_to_string(&mut env, &client_id);
    let settings = state::settings_or_default();
    if !settings.forgejo_enabled {
        state::diag_log("forgejo: refresh refused, forgejo_enabled is false");
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let client_id = client_or_setting(&settings, &client_text);
    if client_id.is_empty() {
        state::diag_log("forgejo: refresh refused, no OAuth app ID is set");
        return string_to_jstring(&mut env, &no_client_id_json());
    }
    let instance = instance_or_setting(&settings, &instance_text);
    if let Some(refusal) = setup_refusal_json(&settings, &instance, &client_id) {
        return string_to_jstring(&mut env, &refusal);
    }
    let http = UreqHttp::new(&settings);
    let json =
        match pa_connector_forgejo::refresh_tokens(&http, &instance, &client_id, &refresh_text) {
            Ok(grant) => {
                state::diag_log("forgejo: token refreshed");
                grant_json(&grant)
            }
            Err(_) => {
                state::diag_log("forgejo: token refresh failed");
                serde_json::json!({
                    "ok": false,
                    "error": "The instance could not refresh the sign-in. Sign in again.",
                })
                .to_string()
            }
        };
    string_to_jstring(&mut env, &json)
}

/// `nativeForgejoHealth(String token, String
/// instanceUrl)`: check that a token still works,
/// through the connector's health check against
/// `GET /user`, and return
/// `{"ok":bool,"login":..,"detail":..}`. An empty
/// instance address falls back to the
/// `forgejo_instance_url` setting. The login is read
/// from the `/user` reply here because the health report
/// itself carries only the plain-words detail. The token
/// is never logged.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForgejoHealth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    token: JString<'local>,
    instance_url: JString<'local>,
) -> JString<'local> {
    let token_text = jstring_to_string(&mut env, &token);
    let instance_text = jstring_to_string(&mut env, &instance_url);
    let settings = state::settings_or_default();
    if !settings.forgejo_enabled {
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "Forgejo is switched off in settings (forgejo_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let instance = instance_or_setting(&settings, &instance_text);
    if let Err(reason) = pa_connector_forgejo::oauth_setup::check_instance(
        &instance,
        settings.forgejo_instance_url_max_chars,
    ) {
        state::diag_log("forgejo: health check refused, instance not usable");
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": reason,
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let report = pa_connector_forgejo::check_health(&http, &instance, &token_text);
    let login = if report.ok {
        let user_url = format!("{}/user", pa_connector_forgejo::api_base(&instance));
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
    state::diag_log(&format!("forgejo: health check finished, ok {}", report.ok));
    let json = serde_json::json!({
        "ok": report.ok,
        "login": login,
        "detail": report.detail,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeForgejoToolsJson()`: the Forgejo tool family
/// definitions as a JSON string, for the shell to offer
/// the family to models.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeForgejoToolsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let json = pa_connector_forgejo::tool_definitions().to_string();
    string_to_jstring(&mut env, &json)
}

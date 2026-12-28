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

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_agent_loop::{EmptyRegistry, ToolClass, ToolInfo, ToolOutcome, ToolRegistry};
use pa_approvals::{ApprovalRecord, Decision};
use pa_config::Settings;
use pa_connector_github::{GithubWriteTools, Http, WriteToolClass};

use crate::approvals_jni;
use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The User-Agent every GitHub request carries. GitHub
/// refuses requests without one, and the value names the
/// app making the request.
const GITHUB_USER_AGENT: &str = "AlphaAide";

/// The production `Http` transport for the GitHub
/// connector, built on ureq. The timeout comes from
/// settings (`github_request_timeout_ms`), never a
/// literal here. The value sets only the connect, read,
/// and write timeouts: there is no global deadline on a
/// request that keeps making progress (David's ruling,
/// 2026-12-22). A zero timeout in settings means no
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

    fn post_json(
        &self,
        url: &str,
        bearer: Option<&str>,
        body: &serde_json::Value,
    ) -> Result<String, String> {
        self.send_json("POST", url, bearer, body)
    }

    fn put_json(
        &self,
        url: &str,
        bearer: Option<&str>,
        body: &serde_json::Value,
    ) -> Result<String, String> {
        self.send_json("PUT", url, bearer, body)
    }

    fn delete_json(
        &self,
        url: &str,
        bearer: Option<&str>,
        body: &serde_json::Value,
    ) -> Result<String, String> {
        self.send_json("DELETE", url, bearer, body)
    }

    /// The generic door's explicit-method verb (0.36.95,
    /// KG38): GET rides the read verb, every other method
    /// rides `send_json`, so PATCH works beside POST and
    /// PUT. The door refuses DELETE before this is ever
    /// called with it.
    fn request_json(
        &self,
        method: &str,
        url: &str,
        bearer: Option<&str>,
        body: Option<&serde_json::Value>,
    ) -> Result<String, String> {
        if method == "GET" {
            return self.get(url, bearer);
        }
        let empty = serde_json::json!({});
        self.send_json(method, url, bearer, body.unwrap_or(&empty))
    }
}

impl UreqHttp {
    /// Send one JSON-bodied request for the write verbs:
    /// the same User-Agent, Accept, and bearer handling as
    /// the read verbs, the body serialized as JSON, and the
    /// same reply mapping (`body_from`), so an HTTP error
    /// status still yields its body for the connector's
    /// parsers and only a transport failure is an `Err`.
    fn send_json(
        &self,
        method: &str,
        url: &str,
        bearer: Option<&str>,
        body: &serde_json::Value,
    ) -> Result<String, String> {
        let mut request = self
            .agent
            .request(method, url)
            .set("User-Agent", GITHUB_USER_AGENT)
            .set("Accept", "application/vnd.github+json")
            .set("Content-Type", "application/json");
        if let Some(token) = bearer.filter(|token| !token.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Self::body_from(request.send_string(&body.to_string()))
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
    /// The GitHub write tools runner, present only when
    /// `github_write_tools_enabled` was on when this
    /// registry was built. It takes `&mut self` (prepared
    /// changes and approval grants are run state), so it
    /// sits behind a mutex: the registry trait is `&self`.
    writes: Option<Mutex<GithubWriteTools>>,
    /// The generic API door and search runner (0.36.95,
    /// KG38), present only when `github_api_door_enabled`
    /// was on when this registry was built. It takes
    /// `&mut self` (approval grants are run state), so it
    /// sits behind a mutex like the write tools runner.
    api_door: Option<Mutex<pa_connector_github::GithubApiDoor>>,
}

/// The counter that makes approval record ids unique
/// within a run of the app: the id is the approval time
/// plus this counter, so two approvals in the same second
/// still get different ids.
static APPROVAL_COUNTER: AtomicU64 = AtomicU64::new(1);

/// The approval stage for one GitHub write tool, from the
/// connector crate's stage table: the comment tool's single
/// stage, the push stage, and the open stage.
/// `github_prepare_pull_request` never looks a grant up
/// (preparing sends nothing), so it shares the comment
/// tool's stage number 0; a record noted for it is inert.
fn write_stage(name: &str) -> u8 {
    match name {
        "github_push_prepared" => pa_connector_github::PUSH_STAGE,
        "github_open_pull_request" => pa_connector_github::OPEN_STAGE,
        _ => pa_connector_github::COMMENT_STAGE,
    }
}

impl GithubToolRegistry {
    /// Build the registry from settings and the token the
    /// begin JSON carried, if any. An empty token counts
    /// as no token. The write tools runner is built only
    /// when the write tools switch is on in settings at
    /// build time.
    pub(crate) fn new(settings: &Settings, token: Option<String>) -> Self {
        Self {
            http: UreqHttp::new(settings),
            api_base: settings.github_api_base.clone(),
            token: token.filter(|token| !token.is_empty()),
            writes: settings
                .github_write_tools_enabled
                .then(|| Mutex::new(GithubWriteTools::new(true))),
            api_door: settings.github_api_door_enabled.then(|| {
                Mutex::new(pa_connector_github::GithubApiDoor::new(
                    pa_connector_github::ApiDoorConfig {
                        allowed_methods: settings.github_api_allowed_methods.clone(),
                        max_output_chars: settings.github_api_max_output_chars as usize,
                        max_body_chars: settings.github_api_max_body_chars as usize,
                        search_default_results: settings.github_search_default_results,
                        search_max_results: settings.github_search_max_results,
                        search_kinds: settings.github_search_kinds.clone(),
                    },
                    true,
                    settings.github_write_tools_enabled,
                ))
            }),
        }
    }
}

impl ToolRegistry for GithubToolRegistry {
    fn lookup(&self, name: &str, arguments: &serde_json::Value) -> ToolOutcome {
        if pa_connector_github::is_github_api_tool(name) {
            let Some(door) = &self.api_door else {
                // The door is switched off for this run, so
                // the name is not this family's to run; the
                // empty registry answers honestly.
                return EmptyRegistry.lookup(name, arguments);
            };
            let Some(token) = self.token.as_deref() else {
                return ToolOutcome::error(pa_connector_github::NOT_CONNECTED_TEXT);
            };
            let mut door = door.lock().unwrap_or_else(|e| e.into_inner());
            let outcome = door.run(&self.http, &self.api_base, token, name, arguments);
            // Event name and outcome word only: never the
            // path, the query, the body, or the token.
            state::diag_log(&format!(
                "github: door tool {name} finished, proof {}",
                outcome.proof
            ));
            let base = if outcome.is_error {
                ToolOutcome::error(outcome.text)
            } else {
                ToolOutcome::ok(outcome.text)
            };
            return base.with_proof(outcome.proof);
        }
        if pa_connector_github::is_github_write_tool(name) {
            let Some(writes) = &self.writes else {
                // The write tools are switched off for this
                // run, so the name is not this family's to
                // run; the empty registry answers honestly.
                return EmptyRegistry.lookup(name, arguments);
            };
            let Some(token) = self.token.as_deref() else {
                return ToolOutcome::error(pa_connector_github::NOT_CONNECTED_TEXT);
            };
            let mut writes = writes.lock().unwrap_or_else(|e| e.into_inner());
            let outcome = writes.run(&self.http, &self.api_base, token, name, arguments);
            let base = if outcome.is_error {
                ToolOutcome::error(outcome.text)
            } else {
                ToolOutcome::ok(outcome.text)
            };
            return base.with_proof(outcome.proof);
        }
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
        let mut defs = if self.writes.is_some() {
            pa_connector_github::tool_definitions_with_writes(true)
        } else {
            pa_connector_github::tool_definitions()
        };
        if self.api_door.is_some() {
            if let (Some(all), Some(door_defs)) = (
                defs.as_array_mut(),
                pa_connector_github::api_tool_definitions().as_array(),
            ) {
                all.extend(door_defs.iter().cloned());
            }
        }
        defs
    }

    fn tool_info(&self, name: &str) -> Option<ToolInfo> {
        if pa_connector_github::is_github_api_tool(name) {
            // github_search only reads. github_api can
            // write, so the ask ladder treats it as
            // world-acting; the door's own grant check is
            // the second fence behind the ladder.
            return Some(ToolInfo {
                family: pa_connector_github::TOOL_FAMILY.to_owned(),
                class: if name == "github_search" {
                    ToolClass::ReadOnly
                } else {
                    ToolClass::WorldActing
                },
            });
        }
        if let Some(info) = pa_connector_github::write_tool_info(name) {
            return Some(ToolInfo {
                family: info.family.to_owned(),
                class: match info.class {
                    WriteToolClass::DraftIntent => ToolClass::DraftIntent,
                    WriteToolClass::WorldActing => ToolClass::WorldActing,
                },
            });
        }
        if pa_connector_github::is_github_tool(name) {
            Some(ToolInfo {
                family: pa_connector_github::TOOL_FAMILY.to_owned(),
                class: ToolClass::ReadOnly,
            })
        } else {
            None
        }
    }

    /// The agent loop's approval hook: when the user allows
    /// a GitHub write call, build the approval record (id
    /// from the approval time plus a counter, the crate's
    /// stage for the tool, and the payload fingerprint's
    /// hash and recipient), note it on the write tools
    /// runner so the matching executor call may run, and
    /// append it to the persisted approval log. Any other
    /// tool name, and any run with the write tools off,
    /// ignores the hook.
    fn note_tool_approval(
        &self,
        name: &str,
        arguments: &serde_json::Value,
        rung: u32,
        at_unix: i64,
    ) {
        if name == "github_api" {
            // The door's write grant (0.36.95, KG38): the
            // same record shape as a write tool grant, at
            // the door's single stage, noted on the door
            // runner and in the persisted approval log.
            let Some(door) = &self.api_door else {
                return;
            };
            let (payload_hash, recipient) = pa_approvals::payload_fingerprint(name, arguments);
            let record = ApprovalRecord {
                id: format!(
                    "gh-{at_unix}-{}",
                    APPROVAL_COUNTER.fetch_add(1, Ordering::Relaxed)
                ),
                tool: name.to_owned(),
                stage: pa_connector_github::API_WRITE_STAGE,
                payload_hash,
                recipient,
                decision: Decision::Allow,
                rung,
                at_unix,
            };
            door.lock()
                .unwrap_or_else(|e| e.into_inner())
                .note_approval(record.clone());
            approvals_jni::record_approval(&record);
            state::diag_log("github: approval noted for the github_api door at stage 0");
            return;
        }
        if !pa_connector_github::is_github_write_tool(name) {
            return;
        }
        let Some(writes) = &self.writes else {
            return;
        };
        let (payload_hash, recipient) = pa_approvals::payload_fingerprint(name, arguments);
        let record = ApprovalRecord {
            id: format!(
                "gh-{at_unix}-{}",
                APPROVAL_COUNTER.fetch_add(1, Ordering::Relaxed)
            ),
            tool: name.to_owned(),
            stage: write_stage(name),
            payload_hash,
            recipient,
            decision: Decision::Allow,
            rung,
            at_unix,
        };
        writes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .note_approval(record.clone());
        approvals_jni::record_approval(&record);
        state::diag_log(&format!(
            "github: approval noted for the write tool {name} at stage {}",
            record.stage
        ));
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
    let result = http.post_form(&settings.github_device_code_url, &fields);
    let json =
        match pa_connector_github::device_code_from(result.as_deref().map_err(|e| e.as_str())) {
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
            Err(reply_error) => {
                // The failure kind only (kind word, byte
                // length, first-byte class), never body
                // content: a form-encoded body can begin
                // with a token.
                state::diag_log(&format!(
                    "github: device code request failed, {}",
                    reply_error.diagnostic()
                ));
                serde_json::json!({
                    "ok": false,
                    "error": reply_error.message,
                })
                .to_string()
            }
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
/// diagnostic line, log, or pulse: the diagnostics this
/// call writes are the status word and, on a failure,
/// the failure kind (kind word, byte length, first-byte
/// class, or the forge's own error word), never content.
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
    let result = http.post_form(&settings.github_token_url, &fields);
    let outcome = pa_connector_github::poll_outcome_from(result.as_deref().map_err(|e| e.as_str()));
    let (status, mut json) = match outcome {
        pa_connector_github::PollOutcome::Pending => {
            ("pending", serde_json::json!({ "status": "pending" }))
        }
        pa_connector_github::PollOutcome::SlowDown => {
            ("slow_down", serde_json::json!({ "status": "slow_down" }))
        }
        pa_connector_github::PollOutcome::Done {
            access_token,
            refresh_token,
            scope,
            expires_in,
            refresh_token_expires_in,
        } => {
            let mut object = serde_json::json!({
                "status": "done",
                "access_token": access_token,
                "scope": scope,
            });
            if let Some(refresh) = refresh_token {
                object["refresh_token"] = serde_json::Value::String(refresh);
            }
            if let Some(expires) = expires_in {
                object["expires_in"] = serde_json::json!(expires);
            }
            if let Some(refresh_expires) = refresh_token_expires_in {
                object["refresh_token_expires_in"] = serde_json::json!(refresh_expires);
            }
            ("done", object)
        }
        pa_connector_github::PollOutcome::Expired => {
            ("expired", serde_json::json!({ "status": "expired" }))
        }
        pa_connector_github::PollOutcome::Denied => {
            ("denied", serde_json::json!({ "status": "denied" }))
        }
        pa_connector_github::PollOutcome::Failed { kind, message } => {
            // The failure kind only (kind word, byte
            // length, first-byte class, or the forge's
            // error word), never body content, so a
            // failed poll says how it failed and the
            // sheet can tell a transient failure (keep
            // polling) from a final one.
            state::diag_log(&format!("github: poll failed, {}", kind.diagnostic()));
            let mut object = serde_json::json!({
                "status": "error",
                "kind": kind.name(),
                "error": message,
            });
            if let Some(word) = kind.error_word() {
                object["error_word"] = serde_json::json!(word);
            }
            ("error", object)
        }
    };
    // The sheet's consecutive-failure cap rides every
    // poll reply, so the named setting takes effect
    // without the sheet reading settings itself.
    json["poll_max_consecutive_errors"] =
        serde_json::json!(settings.github_poll_max_consecutive_errors);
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

/// `nativeGithubConnectPat(String token)`: the personal
/// access token fallback road (0.36.46, NG30). Validates
/// the pasted token against `GET /user` through the
/// connector's PAT module and returns
/// `{"ok":bool,"login":..,"detail":..}`. Nothing is
/// stored here: the shell stores a validated token in
/// KeyVault only, after an `ok` answer. The token never
/// reaches a diagnostic line, a pulse, or the reply's
/// detail text.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubConnectPat<'local>(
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
    if !settings.github_pat_enabled {
        state::diag_log("github: PAT connect refused, github_pat_enabled is false");
        let json = serde_json::json!({
            "ok": false,
            "login": "",
            "detail": "The personal access token road is switched off in settings (github_pat_enabled is false).",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let (ok, login, detail) =
        match pa_connector_github::validate_pat(&http, &settings.github_api_base, &token_text) {
            Ok(identity) => (
                true,
                identity.login.clone(),
                format!("Signed in to GitHub as {}.", identity.login),
            ),
            Err(message) => (false, String::new(), message),
        };
    state::diag_log(&format!("github: PAT validation finished, ok {ok}"));
    let json = serde_json::json!({
        "ok": ok,
        "login": login,
        "detail": detail,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeGithubRefresh(String refreshToken)`: redeem a
/// stored refresh token at the token endpoint, with
/// rotation (0.36.46, NG30). Returns
/// `{"status":"done","access_token":..,...}` carrying
/// the fresh access token and, when GitHub sent one, the
/// fresh refresh token that replaces the spent one, plus
/// the granted scope and both lifetimes; or
/// `{"status":"error","kind":..,"error":"plain words"}`.
/// The shell writes a done answer's tokens to KeyVault,
/// replacing the spent pair. Neither token ever reaches
/// a diagnostic line or a pulse.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGithubRefresh<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    refresh_token: JString<'local>,
) -> JString<'local> {
    let refresh_text = jstring_to_string(&mut env, &refresh_token);
    let settings = state::settings_or_default();
    if !settings.github_enabled {
        let json = serde_json::json!({
            "status": "error",
            "kind": "incomplete",
            "error": "GitHub is switched off in settings (github_enabled is false), so this cannot run.",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    if refresh_text.trim().is_empty() {
        let json = serde_json::json!({
            "status": "error",
            "kind": "incomplete",
            "error": "No refresh token is stored, so there is nothing to redeem.",
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    let http = UreqHttp::new(&settings);
    let outcome = pa_connector_github::redeem_refresh(
        &http,
        &settings.github_token_url,
        &settings.github_client_id,
        &refresh_text,
    );
    let json = match outcome {
        pa_connector_github::RefreshOutcome::Done { grant } => {
            state::diag_log("github: refresh redeemed, tokens rotated");
            let mut object = serde_json::json!({
                "status": "done",
                "access_token": grant.access_token,
                "scope": grant.scope,
            });
            if let Some(refresh) = grant.refresh_token {
                object["refresh_token"] = serde_json::Value::String(refresh);
            }
            if let Some(expires) = grant.expires_in {
                object["expires_in"] = serde_json::json!(expires);
            }
            if let Some(refresh_expires) = grant.refresh_token_expires_in {
                object["refresh_token_expires_in"] = serde_json::json!(refresh_expires);
            }
            object.to_string()
        }
        pa_connector_github::RefreshOutcome::Failed { kind, message } => {
            state::diag_log(&format!("github: refresh failed, {}", kind.diagnostic()));
            let mut object = serde_json::json!({
                "status": "error",
                "kind": kind.name(),
                "error": message,
            });
            if let Some(word) = kind.error_word() {
                object["error_word"] = serde_json::json!(word);
            }
            object.to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

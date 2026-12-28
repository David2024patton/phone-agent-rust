//! The ChatGPT subscription provider `Core` JNI exports
//! (module 30-provider-chatgpt, parity KG7).
//!
//! Every export is a thin wire: the shell hands in the
//! account store JSON (which it keeps only in the
//! KeyVault under chatgpt_accounts), this seam runs the
//! network calls the crate's pure rules govern, and the
//! updated store JSON goes back for the shell to store.
//! The store JSON contains the rotating credentials, so
//! it is never logged, never put in a diagnostic line,
//! and never echoed anywhere but back to the shell that
//! owns the vault. Diagnostics here carry only event
//! names, counts, and ok flags.
//!
//! The transport is ureq with the timeout from the
//! chatgpt_request_timeout_ms setting. Randomness for
//! state, nonce, and the PKCE verifier comes from
//! /dev/urandom through the crate's random_token rule
//! (32 bytes, base64url).

use std::time::Duration;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_config::Settings;
use pa_provider_chatgpt as cg;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Build the crate config from the named settings.
fn config(settings: &Settings) -> cg::Config {
    cg::Config {
        issuer: settings.chatgpt_issuer.clone(),
        resource: settings.chatgpt_resource.clone(),
        scopes: settings.chatgpt_scopes.clone(),
        plan_scope: settings.chatgpt_plan_scope.clone(),
        usage_url: settings.chatgpt_usage_url.clone(),
        agent_name_hint: settings.chatgpt_agent_name_hint.clone(),
        tool_namespace: settings.chatgpt_tool_namespace.clone(),
        tool_namespace_description: settings.chatgpt_tool_namespace_description.clone(),
        model_note: settings.chatgpt_model_note.clone(),
        verified_model_note: settings.chatgpt_verified_model_note.clone(),
        refresh_skew_secs: settings.chatgpt_refresh_skew_secs,
        token_lifetime_max_secs: settings.chatgpt_token_lifetime_max_secs,
        id_token_nbf_leeway_secs: settings.chatgpt_id_token_nbf_leeway_secs,
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn parse_store(text: &str) -> Result<cg::Store, String> {
    if text.trim().is_empty() {
        return Ok(cg::Store::default());
    }
    serde_json::from_str(text)
        .map_err(|_| "The stored ChatGPT accounts could not be read.".to_owned())
}

fn store_to_json(store: &cg::Store) -> String {
    serde_json::to_string(store).unwrap_or_else(|_| "{}".to_owned())
}

fn err_json(error: &str) -> String {
    serde_json::json!({"ok": false, "error": error}).to_string()
}

fn switched_off_json() -> String {
    err_json("ChatGPT accounts are switched off in settings (chatgpt_enabled is false).")
}

/// One HTTP reply: status and body. An HTTP error status
/// still carries a body the crate parsers read, so the
/// status travels with it instead of becoming an Err.
struct Reply {
    status: u16,
    body: String,
}

struct Http {
    agent: ureq::Agent,
}

impl Http {
    fn new(settings: &Settings) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if settings.chatgpt_request_timeout_ms > 0 {
            let timeout = Duration::from_millis(settings.chatgpt_request_timeout_ms);
            builder = builder
                .timeout_connect(timeout)
                .timeout_read(timeout)
                .timeout_write(timeout);
        }
        Self {
            agent: builder.build(),
        }
    }

    fn send(&self, request: ureq::Request) -> Result<Reply, String> {
        match request.call() {
            Ok(response) => {
                let status = response.status();
                let body = response
                    .into_string()
                    .map_err(|_| "The reply from ChatGPT could not be read.".to_owned())?;
                Ok(Reply { status, body })
            }
            Err(ureq::Error::Status(status, response)) => {
                let body = response.into_string().unwrap_or_default();
                Ok(Reply { status, body })
            }
            Err(ureq::Error::Transport(_)) => {
                Err("Could not reach ChatGPT. Check your connection and try again.".to_owned())
            }
        }
    }

    fn get(&self, url: &str, bearer: Option<&str>) -> Result<Reply, String> {
        let mut request = self
            .agent
            .get(url)
            .set("User-Agent", "Alpha83")
            .set("Accept", "application/json");
        if let Some(token) = bearer.filter(|t| !t.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        self.send(request)
    }

    fn post_form(&self, url: &str, fields: &[(String, String)]) -> Result<Reply, String> {
        let pairs: Vec<(&str, &str)> = fields
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .collect();
        let request = self
            .agent
            .post(url)
            .set("User-Agent", "Alpha83")
            .set("Accept", "application/json");
        match request.send_form(&pairs) {
            Ok(response) => {
                let status = response.status();
                let body = response
                    .into_string()
                    .map_err(|_| "The reply from ChatGPT could not be read.".to_owned())?;
                Ok(Reply { status, body })
            }
            Err(ureq::Error::Status(status, response)) => Ok(Reply {
                status,
                body: response.into_string().unwrap_or_default(),
            }),
            Err(ureq::Error::Transport(_)) => {
                Err("Could not reach ChatGPT. Check your connection and try again.".to_owned())
            }
        }
    }
}

/// Fetch and check the discovery document: its issuer
/// must be the configured issuer. Returns the document.
fn discovery(http: &Http, cfg: &cg::Config) -> Result<serde_json::Value, String> {
    let url = cfg.discovery_endpoint();
    cg::trusted_auth_url(cfg, &url)?;
    let reply = http.get(&url, None)?;
    if reply.status != 200 {
        return Err("Could not verify ChatGPT sign-in. Please try again.".to_owned());
    }
    let doc: serde_json::Value = serde_json::from_str(&reply.body)
        .map_err(|_| "Could not verify ChatGPT sign-in. Please try again.".to_owned())?;
    if doc.get("issuer").and_then(|v| v.as_str()) != Some(cfg.issuer.as_str()) {
        return Err("Unexpected ChatGPT authentication server.".to_owned());
    }
    Ok(doc)
}

/// The JWKS source the ID token validator reads through:
/// discovery, then the jwks_uri it names, both checked
/// by the trusted URL rule.
struct DiscoveryJwks<'a> {
    http: &'a Http,
    cfg: &'a cg::Config,
}

impl cg::JwksSource for DiscoveryJwks<'_> {
    fn jwks(&self) -> Result<serde_json::Value, String> {
        let doc = discovery(self.http, self.cfg)?;
        let url = doc
            .get("jwks_uri")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Missing identity signing keys.".to_owned())?;
        cg::trusted_auth_url(self.cfg, url)?;
        let reply = self.http.get(url, None)?;
        if reply.status != 200 {
            return Err("Could not verify ChatGPT sign-in. Please try again.".to_owned());
        }
        serde_json::from_str(&reply.body)
            .map_err(|_| "Could not verify ChatGPT sign-in. Please try again.".to_owned())
    }
}

/// Post one token request and merge the reply into the
/// registration. Handles the ID token branch: a reply
/// with an ID token validates it; a reply without one
/// may only refresh an already verified identity.
fn token_exchange(
    http: &Http,
    cfg: &cg::Config,
    previous: &cg::Registration,
    fields: &[(String, String)],
    nonce: Option<&str>,
    is_sign_in: bool,
) -> Result<cg::Registration, String> {
    let reply = http.post_form(&cfg.token_endpoint(), fields)?;
    if reply.status != 200 {
        let code = cg::error_code(&reply.body);
        if is_sign_in && cg::wipes_tokens(code.as_deref()) {
            // The caller wipes on its side when it holds
            // an existing registration; here the refusal
            // text is the whole answer.
        }
        return Err(cg::oauth_error_text(code.as_deref(), reply.status));
    }
    let token: serde_json::Value = serde_json::from_str(&reply.body)
        .map_err(|_| "ChatGPT could not finish sign-in. Please try again.".to_owned())?;
    let identity = match token.get("id_token").and_then(|v| v.as_str()) {
        Some(id_token) => {
            let source = DiscoveryJwks { http, cfg };
            cg::validate_id_token(
                cfg,
                id_token,
                &source,
                &previous.client_id,
                nonce,
                now_secs(),
            )?
        }
        None => cg::inherited_identity(previous, nonce)?,
    };
    cg::merge_credentials(cfg, previous, &token, &identity, is_sign_in, now_secs())
}

/// Run the refresh exchange for one registration whose
/// decision said Refresh, and apply the wipe rule on an
/// invalid grant. On success the store is updated in
/// place and the fresh registration is returned.
fn do_refresh(
    http: &Http,
    cfg: &cg::Config,
    store: &mut cg::Store,
    provider_id: &str,
) -> Result<cg::Registration, String> {
    let account = store
        .registration(provider_id)
        .cloned()
        .ok_or_else(|| "Connect ChatGPT in Settings > Connected accounts.".to_owned())?;
    let refresh = account
        .refresh_token
        .clone()
        .ok_or_else(|| "Reconnect ChatGPT in Settings > Connected accounts.".to_owned())?;
    let fields = vec![
        ("grant_type".to_owned(), "refresh_token".to_owned()),
        ("client_id".to_owned(), account.client_id.clone()),
        ("refresh_token".to_owned(), refresh),
        ("resource".to_owned(), cfg.resource.clone()),
    ];
    match token_exchange(http, cfg, &account, &fields, None, false) {
        Ok(updated) => {
            store.replace(updated.clone());
            Ok(updated)
        }
        Err(text) => {
            // token_exchange mapped the OAuth code into
            // the expired wording for the two wipe codes;
            // that wording is the signal to wipe here.
            if text.starts_with("ChatGPT sign-in expired.") {
                let wiped = account.without_tokens();
                store.replace(wiped);
            }
            Err(text)
        }
    }
}

/// Ensure a usable access token for one provider,
/// refreshing when the decision says so. Returns the
/// token (handed only to the caller that will use it on
/// the wire or store it in the KeyVault) and whether
/// the store changed.
fn ensure_token(
    http: &Http,
    cfg: &cg::Config,
    store: &mut cg::Store,
    provider_id: &str,
    force: bool,
) -> Result<(String, bool), String> {
    let account = store
        .registration(provider_id)
        .cloned()
        .ok_or_else(|| "Connect ChatGPT in Settings > Connected accounts.".to_owned())?;
    match cg::access_decision(cfg, &account, force, now_secs()) {
        cg::AccessDecision::UseCurrent => {
            Ok((account.access_token.clone().unwrap_or_default(), false))
        }
        cg::AccessDecision::Refuse(text) => Err(text),
        cg::AccessDecision::Refresh => {
            let updated = do_refresh(http, cfg, store, provider_id)?;
            Ok((updated.access_token.clone().unwrap_or_default(), true))
        }
    }
}

/// `nativeChatgptBeginSignIn(String storeJson, String
/// redirectUri, String reconnectProviderId)`: mint the
/// state, nonce, and verifier, and build the authorize
/// URL. Returns {ok, storeJson, state, nonce, verifier,
/// url}. The verifier and hints never reach diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptBeginSignIn<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    redirect_uri: JString<'local>,
    reconnect: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let redirect = jstring_to_string(&mut env, &redirect_uri);
    let reconnect_id = jstring_to_string(&mut env, &reconnect);
    let settings = state::settings_or_default();
    if !settings.chatgpt_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    if store.host_id.is_empty() {
        // The host id is a urn:uuid the shell normally
        // mints; an empty one here gets a random token
        // shaped id so the store is never left hostless.
        store.host_id = format!("urn:uuid:{}", random_value());
    }
    let account = if reconnect_id.is_empty() {
        None
    } else {
        store.registration(&reconnect_id).cloned()
    };
    let state_value = random_value();
    let nonce = random_value();
    let verifier = random_value();
    let id_hint = account.as_ref().and_then(|a| a.id_token.clone());
    let login_hint = account.as_ref().and_then(|a| a.email.clone());
    let url = cg::authorize_url(
        &cfg,
        &redirect,
        &state_value,
        &nonce,
        &verifier,
        &store.host_id.clone(),
        account.as_ref(),
        id_hint.as_deref(),
        login_hint.as_deref(),
    );
    state::diag_log("chatgpt.event begin_sign_in");
    let json = serde_json::json!({
        "ok": true,
        "storeJson": store_to_json(&store),
        "state": state_value,
        "nonce": nonce,
        "verifier": verifier,
        "url": url,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// 32 random bytes from the OS, base64url, the crate's
/// random_token shape.
fn random_value() -> String {
    let mut bytes = [0u8; 32];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut bytes);
    }
    cg::random_token(&bytes)
}

/// `nativeChatgptValidateCallback(String callbackUrl,
/// String state, String reconnectClientId)`: the pure
/// callback validation on its own, for the shell's
/// loopback receiver: an invalid callback gets a 400
/// page and does not consume the attempt, while a
/// denied callback (an error parameter with a matching
/// state) ends the attempt with the refusal wording.
/// Returns {accepted, denied, code, clientId, error}.
/// The code never reaches diagnostics.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptValidateCallback<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    callback_url: JString<'local>,
    state_value: JString<'local>,
    reconnect_client: JString<'local>,
) -> JString<'local> {
    let callback = jstring_to_string(&mut env, &callback_url);
    let state_text = jstring_to_string(&mut env, &state_value);
    let reconnect_text = jstring_to_string(&mut env, &reconnect_client);
    let returning = if reconnect_text.is_empty() {
        None
    } else {
        Some(reconnect_text.as_str())
    };
    let json = match cg::callback(&callback, &state_text, returning) {
        Ok((code, client_id)) => serde_json::json!({
            "accepted": true, "denied": false,
            "code": code, "clientId": client_id, "error": "",
        })
        .to_string(),
        Err(e) => {
            // A denied attempt is the one refusal that
            // still ends the wait: its wording is the
            // cancelled wording, and the state matched
            // (the crate checks state before the error).
            let denied = e.starts_with("ChatGPT sign-in was cancelled")
                || e.starts_with("ChatGPT sign-in failed.");
            serde_json::json!({
                "accepted": denied, "denied": denied,
                "code": "", "clientId": "", "error": e,
            })
            .to_string()
        }
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptFinishSignIn(String storeJson, String
/// redirectUri, String callbackUrl, String state, String
/// nonce, String verifier, String reconnectProviderId)`:
/// validate the callback, keep the issued registration
/// before the exchange (the original's rule), exchange
/// the code, verify the identity, refresh the model
/// catalog, and return {ok, storeJson, providerId,
/// config, welcome} or {ok:false, error, storeJson}.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptFinishSignIn<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    redirect_uri: JString<'local>,
    callback_url: JString<'local>,
    state_value: JString<'local>,
    nonce: JString<'local>,
    verifier: JString<'local>,
    reconnect: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let redirect = jstring_to_string(&mut env, &redirect_uri);
    let callback = jstring_to_string(&mut env, &callback_url);
    let state_text = jstring_to_string(&mut env, &state_value);
    let nonce_text = jstring_to_string(&mut env, &nonce);
    let verifier_text = jstring_to_string(&mut env, &verifier);
    let reconnect_id = jstring_to_string(&mut env, &reconnect);
    let settings = state::settings_or_default();
    if !settings.chatgpt_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let returning = if reconnect_id.is_empty() {
        None
    } else {
        store
            .registration(&reconnect_id)
            .map(|a| a.client_id.clone())
    };
    let (code, client_id) = match cg::callback(&callback, &state_text, returning.as_deref()) {
        Ok(pair) => pair,
        Err(e) => {
            state::diag_log("chatgpt.event sign_in_callback_refused");
            return string_to_jstring(&mut env, &err_json(&e));
        }
    };
    // Keep the issued registration even if the code
    // expires before the exchange.
    if store.accounts.iter().all(|a| a.client_id != client_id) {
        store.replace(cg::Registration::new(&client_id));
    }
    let previous = store
        .accounts
        .iter()
        .find(|a| a.client_id == client_id)
        .cloned()
        .unwrap_or_else(|| cg::Registration::new(&client_id));
    let http = Http::new(&settings);
    let fields = vec![
        ("grant_type".to_owned(), "authorization_code".to_owned()),
        ("client_id".to_owned(), client_id.clone()),
        ("code".to_owned(), code),
        ("code_verifier".to_owned(), verifier_text),
        ("redirect_uri".to_owned(), redirect),
        ("resource".to_owned(), cfg.resource.clone()),
    ];
    let account = match token_exchange(&http, &cfg, &previous, &fields, Some(&nonce_text), true) {
        Ok(account) => account,
        Err(e) => {
            state::diag_log("chatgpt.event sign_in_exchange_failed");
            let json = serde_json::json!({
                "ok": false, "error": e, "storeJson": store_to_json(&store),
            })
            .to_string();
            return string_to_jstring(&mut env, &json);
        }
    };
    store.replace(account);
    let provider = cg::provider_id(&client_id);
    if !store
        .registration(&provider)
        .map(|a| a.connected(&cfg))
        .unwrap_or(false)
    {
        state::diag_log("chatgpt.event sign_in_no_plan_access");
        let json = serde_json::json!({
            "ok": false,
            "error": "Signed in, but ChatGPT plan access was not enabled. Reconnect and allow plan usage.",
            "storeJson": store_to_json(&store),
        })
        .to_string();
        return string_to_jstring(&mut env, &json);
    }
    // The catalog must come back non-empty.
    let models_result = fetch_models(&http, &cfg, &mut store, &provider);
    let (config_value, welcome) = match models_result {
        Ok(models) if !models.is_empty() => {
            let view = store.accounts(&cfg);
            let account_view = view.iter().find(|a| a.provider_id == provider);
            let config_value = account_view.and_then(|a| a.config(&cfg));
            let welcome = !store.welcome_seen;
            state::diag_log("chatgpt.event sign_in_connected");
            (config_value, welcome)
        }
        Ok(_) => {
            let json = serde_json::json!({
                "ok": false,
                "error": "ChatGPT did not offer any models for this account. Check plan access, then refresh models.",
                "storeJson": store_to_json(&store),
            })
            .to_string();
            return string_to_jstring(&mut env, &json);
        }
        Err(e) => {
            let json = serde_json::json!({
                "ok": false, "error": e, "storeJson": store_to_json(&store),
            })
            .to_string();
            return string_to_jstring(&mut env, &json);
        }
    };
    let json = serde_json::json!({
        "ok": true,
        "storeJson": store_to_json(&store),
        "providerId": provider,
        "config": config_value,
        "welcome": welcome,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// Fetch the model catalog for one account and publish
/// it, rechecking that the registration is still
/// connected with the same token before writing (the
/// original's race rule). Returns the published models.
fn fetch_models(
    http: &Http,
    cfg: &cg::Config,
    store: &mut cg::Store,
    provider: &str,
) -> Result<Vec<cg::ModelEntry>, String> {
    let (token, _) = ensure_token(http, cfg, store, provider, false)?;
    let reply = http.get(&cfg.models_endpoint(), Some(&token))?;
    if reply.status != 200 {
        let code = cg::error_code(&reply.body);
        return Err(cg::request_error(cfg, code.as_deref(), Some(reply.status)));
    }
    let models = cg::parse_models(cfg, &reply.body)?;
    let latest = store
        .registration(provider)
        .cloned()
        .ok_or_else(|| "Connect ChatGPT in Settings > Connected accounts.".to_owned())?;
    if !latest.connected(cfg) || latest.access_token.as_deref() != Some(token.as_str()) {
        return Err("ChatGPT connection changed. Please refresh models again.".to_owned());
    }
    let merged = cg::merge_catalog(models, &latest.verified_models);
    let mut updated = latest;
    updated.models = merged.clone();
    store.replace(updated);
    state::diag_log(&format!(
        "chatgpt.event models_refreshed count={}",
        merged.len()
    ));
    Ok(store
        .registration(provider)
        .map(|a| a.models.clone())
        .unwrap_or_default())
}

/// `nativeChatgptAccountsJson(String storeJson)`: the
/// account views, {ok, accounts:[{providerId, label,
/// connected, models:[{id, displayName, note,
/// reasoning, reasoningEfforts, defaultReasoningEffort}]}],
/// welcomeSeen}. No token value is in this shape.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptAccountsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let settings = state::settings_or_default();
    let cfg = config(&settings);
    let store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let accounts: Vec<serde_json::Value> = store
        .accounts(&cfg)
        .iter()
        .map(|a| {
            serde_json::json!({
                "providerId": a.provider_id,
                "label": a.label,
                "connected": a.connected,
                "models": a.models.iter().map(|m| serde_json::json!({
                    "id": m.id,
                    "displayName": m.display_name,
                    "note": m.note,
                    "reasoning": m.reasoning,
                    "reasoningEfforts": m.reasoning_efforts,
                    "defaultReasoningEffort": m.default_reasoning_effort,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let json = serde_json::json!({
        "ok": true,
        "accounts": accounts,
        "welcomeSeen": store.welcome_seen,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptDismissWelcome(String storeJson)`:
/// mark the welcome seen and return the store.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptDismissWelcome<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    store.welcome_seen = true;
    let json = serde_json::json!({"ok": true, "storeJson": store_to_json(&store)}).to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptRefreshModels(String storeJson, String
/// providerId)`: refresh one account's catalog. Returns
/// {ok, storeJson, models:[ids]} or {ok:false, error,
/// storeJson}.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptRefreshModels<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    provider: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let provider_id = jstring_to_string(&mut env, &provider);
    let settings = state::settings_or_default();
    if !settings.chatgpt_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let http = Http::new(&settings);
    let json = match fetch_models(&http, &cfg, &mut store, &provider_id) {
        Ok(models) => serde_json::json!({
            "ok": true,
            "storeJson": store_to_json(&store),
            "models": models.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
        })
        .to_string(),
        Err(e) => serde_json::json!({
            "ok": false, "error": e, "storeJson": store_to_json(&store),
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptSelectAccount(String storeJson, String
/// providerId, String currentModel)`: refresh the
/// catalog without verified entries, then build the
/// config keeping the current model when offered.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptSelectAccount<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    provider: JString<'local>,
    current_model: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let provider_id = jstring_to_string(&mut env, &provider);
    let current = jstring_to_string(&mut env, &current_model);
    let settings = state::settings_or_default();
    if !settings.chatgpt_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let http = Http::new(&settings);
    let json = match fetch_models(&http, &cfg, &mut store, &provider_id) {
        Ok(_) => {
            let connected = store
                .registration(&provider_id)
                .map(|a| a.connected(&cfg))
                .unwrap_or(false);
            if !connected {
                serde_json::json!({
                    "ok": false,
                    "error": "Reconnect ChatGPT to use this account.",
                    "storeJson": store_to_json(&store),
                })
                .to_string()
            } else {
                let view = store.accounts(&cfg);
                let config_value = view
                    .iter()
                    .find(|a| a.provider_id == provider_id)
                    .and_then(|a| a.config_with_model(&cfg, &current));
                match config_value {
                    Some(value) => {
                        state::diag_log("chatgpt.event account_selected");
                        serde_json::json!({
                            "ok": true,
                            "storeJson": store_to_json(&store),
                            "config": value,
                        })
                        .to_string()
                    }
                    None => err_json("This account did not offer any models."),
                }
            }
        }
        Err(e) => serde_json::json!({
            "ok": false, "error": e, "storeJson": store_to_json(&store),
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptAccessToken(String storeJson, String
/// providerId, boolean force)`: a current access token
/// for the wire, refreshing when due. The token is in
/// the reply only; it is never logged. The shell stores
/// it in the KeyVault under the provider id and the
/// provider reads it from there at call time.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptAccessToken<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    provider: JString<'local>,
    force: jni::sys::jboolean,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let provider_id = jstring_to_string(&mut env, &provider);
    let settings = state::settings_or_default();
    if !settings.chatgpt_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let http = Http::new(&settings);
    let json = match ensure_token(&http, &cfg, &mut store, &provider_id, force != 0) {
        Ok((token, changed)) => {
            state::diag_log(&format!("chatgpt.event access_token refreshed={changed}"));
            serde_json::json!({
                "ok": true,
                "storeJson": store_to_json(&store),
                "token": token,
            })
            .to_string()
        }
        Err(e) => serde_json::json!({
            "ok": false, "error": e, "storeJson": store_to_json(&store),
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptSignOut(String storeJson, String
/// providerId)`: wipe the tokens locally first, report
/// the disconnect, then attempt revocation through the
/// discovery document's revocation_endpoint (trusted
/// URL checked), with the named attempts and delay.
/// Returns {ok, storeJson, revoked}.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptSignOut<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    provider: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let provider_id = jstring_to_string(&mut env, &provider);
    let settings = state::settings_or_default();
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let Some(account) = store.registration(&provider_id).cloned() else {
        return string_to_jstring(
            &mut env,
            &err_json("Connect ChatGPT in Settings > Connected accounts."),
        );
    };
    let refresh = account.refresh_token.clone();
    let client_id = account.client_id.clone();
    store.replace(account.without_tokens());
    state::diag_log("chatgpt.event sign_out_local");
    let mut revoked = refresh.is_none();
    if let Some(refresh_token) = refresh {
        let http = Http::new(&settings);
        if let Ok(doc) = discovery(&http, &cfg) {
            if let Some(endpoint) = doc.get("revocation_endpoint").and_then(|v| v.as_str()) {
                if cg::trusted_auth_url(&cfg, endpoint).is_ok() {
                    let fields = vec![
                        ("token".to_owned(), refresh_token),
                        ("token_type_hint".to_owned(), "refresh_token".to_owned()),
                        ("client_id".to_owned(), client_id),
                    ];
                    let attempts = settings.chatgpt_revoke_attempts.max(1);
                    for attempt in 0..attempts {
                        if let Ok(reply) = http.post_form(endpoint, &fields) {
                            if reply.status == 200 {
                                revoked = true;
                                break;
                            }
                        }
                        if attempt + 1 < attempts && settings.chatgpt_revoke_retry_delay_ms > 0 {
                            std::thread::sleep(Duration::from_millis(
                                settings.chatgpt_revoke_retry_delay_ms,
                            ));
                        }
                    }
                }
            }
        }
    }
    state::diag_log(&format!("chatgpt.event sign_out revoked={revoked}"));
    let json = serde_json::json!({
        "ok": true,
        "storeJson": store_to_json(&store),
        "revoked": revoked,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeChatgptShapeBody(String baseBodyJson, String
/// effort, String replayJson, boolean hasNativeState)`:
/// the plan body shaping from module 30 over a Responses
/// body the core already built. Returns the shaped body
/// JSON. No token is involved in this call.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptShapeBody<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    base_body: JString<'local>,
    effort: JString<'local>,
    replay: JString<'local>,
    has_native_state: jni::sys::jboolean,
) -> JString<'local> {
    let body_text = jstring_to_string(&mut env, &base_body);
    let effort_text = jstring_to_string(&mut env, &effort);
    let replay_text = jstring_to_string(&mut env, &replay);
    let settings = state::settings_or_default();
    let cfg = config(&settings);
    let body: serde_json::Value =
        serde_json::from_str(&body_text).unwrap_or(serde_json::Value::Null);
    let replay_pairs: Vec<(String, Vec<serde_json::Value>)> =
        serde_json::from_str::<Vec<serde_json::Value>>(&replay_text)
            .unwrap_or_default()
            .iter()
            .filter_map(|row| {
                let call_id = row.get("callId").and_then(|v| v.as_str())?.to_owned();
                let items = row
                    .get("reasoning")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                Some((call_id, items))
            })
            .collect();
    let inputs = cg::BodyInputs {
        effort: if effort_text.is_empty() {
            None
        } else {
            Some(effort_text)
        },
        replay_reasoning: replay_pairs,
        has_native_state: has_native_state != 0,
    };
    let shaped = cg::shape_body(&cfg, body, &inputs);
    string_to_jstring(&mut env, &shaped.to_string())
}

/// One candidate verification: a tiny inference request
/// ("Reply exactly OK.", thinking low) against the
/// responses endpoint. Verified only when the stream
/// completes, carries no failure, and yields at least
/// one non-blank text delta, the original's rule. The
/// access token rides only in the Authorization header.
fn verify_candidate(
    http: &Http,
    cfg: &cg::Config,
    token: &str,
    provider: &str,
    candidate: &cg::ModelEntry,
) -> bool {
    let base = serde_json::json!({
        "model": candidate.id,
        "input": [{
            "type": "message",
            "role": "user",
            "content": [{"type": "input_text", "text": cg::CHECK_PROMPT}],
        }],
        "tools": [],
        "stream": true,
    });
    let effort = cg::effort_for(candidate, 2);
    let inputs = cg::BodyInputs {
        effort,
        replay_reasoning: Vec::new(),
        has_native_state: true,
    };
    let body = cg::shape_body(cfg, base, &inputs);
    let request = http
        .agent
        .post(&cfg.responses_endpoint())
        .set("User-Agent", "Alpha83")
        .set("Accept", "text/event-stream")
        .set("Authorization", &format!("Bearer {token}"));
    let _ = provider;
    let reply = match request.send_string(&body.to_string()) {
        Ok(response) => response.into_string().unwrap_or_default(),
        Err(ureq::Error::Status(_, response)) => response.into_string().unwrap_or_default(),
        Err(ureq::Error::Transport(_)) => return false,
    };
    let mut completed = false;
    let mut failed = false;
    let mut text_seen = false;
    for line in reply.lines() {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let Ok(event) = serde_json::from_str::<serde_json::Value>(data.trim()) else {
            continue;
        };
        match event.get("type").and_then(|v| v.as_str()) {
            Some("response.completed") => completed = true,
            Some("response.failed") | Some("response.incomplete") | Some("error") => failed = true,
            Some("response.output_text.delta") => {
                if event
                    .get("delta")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.trim().is_empty())
                {
                    text_seen = true;
                }
            }
            _ => {}
        }
    }
    completed && !failed && text_seen
}

/// `nativeChatgptCheckNewerModels(String storeJson,
/// String providerId)`: refresh the catalog, then verify
/// each documented candidate absent from it with a tiny
/// inference request, remembering only the ones that
/// answer. Returns {ok, storeJson, result} with the
/// crate's result wording, or {ok:false, error,
/// storeJson}.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeChatgptCheckNewerModels<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    store_json: JString<'local>,
    provider: JString<'local>,
) -> JString<'local> {
    let store_text = jstring_to_string(&mut env, &store_json);
    let provider_id = jstring_to_string(&mut env, &provider);
    let settings = state::settings_or_default();
    if !settings.chatgpt_enabled {
        return string_to_jstring(&mut env, &switched_off_json());
    }
    let cfg = config(&settings);
    let mut store = match parse_store(&store_text) {
        Ok(s) => s,
        Err(e) => return string_to_jstring(&mut env, &err_json(&e)),
    };
    let http = Http::new(&settings);
    let json = match fetch_models(&http, &cfg, &mut store, &provider_id) {
        Ok(_) => {
            let before = store.registration(&provider_id).cloned();
            match before {
                None => err_json("Connect ChatGPT in Settings > Connected accounts."),
                Some(before_account) => {
                    if !before_account.connected(&cfg) {
                        serde_json::json!({
                            "ok": false,
                            "error": "Reconnect ChatGPT to check models.",
                            "storeJson": store_to_json(&store),
                        })
                        .to_string()
                    } else {
                        let catalog = before_account.models.clone();
                        let list = cg::candidates(&catalog);
                        let candidate_count = list.len();
                        let mut added = 0usize;
                        for candidate in &list {
                            let token_result =
                                ensure_token(&http, &cfg, &mut store, &provider_id, false);
                            let Ok((token, _)) = token_result else {
                                continue;
                            };
                            if !verify_candidate(&http, &cfg, &token, &provider_id, candidate) {
                                continue;
                            }
                            if let Some(latest) = store.registration(&provider_id).cloned() {
                                if latest.connected(&cfg)
                                    && latest.subject == before_account.subject
                                {
                                    let stamped = cg::verified(&cfg, candidate);
                                    let mut verified_models = latest.verified_models.clone();
                                    if !verified_models.iter().any(|m| m.id == stamped.id) {
                                        verified_models.push(stamped.clone());
                                    }
                                    let merged =
                                        cg::merge_catalog(latest.models.clone(), &verified_models);
                                    let mut updated = latest;
                                    updated.verified_models = verified_models;
                                    updated.models = merged;
                                    store.replace(updated);
                                    added += 1;
                                }
                            }
                        }
                        state::diag_log(&format!("chatgpt.event models_checked added={added}"));
                        serde_json::json!({
                            "ok": true,
                            "storeJson": store_to_json(&store),
                            "result": cg::result_text(added, candidate_count),
                        })
                        .to_string()
                    }
                }
            }
        }
        Err(e) => serde_json::json!({
            "ok": false, "error": e, "storeJson": store_to_json(&store),
        })
        .to_string(),
    };
    string_to_jstring(&mut env, &json)
}

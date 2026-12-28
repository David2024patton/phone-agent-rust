//! The ChatGPT account store: one record holding a
//! host id, one registration per OpenAI client id, and
//! the welcome flag, serialized as one JSON value. In
//! the app the record lives only in the KeyVault under
//! chatgpt_accounts; this crate only owns its shape.
//!
//! A registration's Debug is hand-written to print the
//! client id and the connected flag only. Token values
//! never appear in Debug, in any error, or in the
//! account view the UI reads.

use serde::{Deserialize, Serialize};

use crate::models::ModelEntry;
use crate::protocol::{provider_id, Config, PROVIDER_TYPE};

/// One ChatGPT account registration. The token fields
/// are the rotating credentials; they move together on
/// every save, exactly as the original writes the whole
/// store atomically.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registration {
    /// The OpenAI client id this registration was
    /// issued under (dynamic registration at sign-in).
    pub client_id: String,
    /// The verified issuer, once an ID token validated.
    pub issuer: Option<String>,
    /// The verified subject, once an ID token validated.
    pub subject: Option<String>,
    /// The account email from the verified identity.
    pub email: Option<String>,
    /// The current access token. KeyVault only.
    pub access_token: Option<String>,
    /// The current refresh token. KeyVault only.
    pub refresh_token: Option<String>,
    /// The latest ID token, kept as the reconnect hint.
    /// KeyVault only.
    pub id_token: Option<String>,
    /// Access token expiry, seconds since the epoch.
    pub expires_at: u64,
    /// The earliest time a refresh may run, seconds
    /// since the epoch, as the token response named it.
    pub earliest_refresh_at: u64,
    /// The granted scopes.
    pub scopes: Vec<String>,
    /// The catalog models for this account.
    pub models: Vec<ModelEntry>,
    /// Models verified by a newer-model inference check.
    pub verified_models: Vec<ModelEntry>,
}

impl Default for Registration {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            issuer: None,
            subject: None,
            email: None,
            access_token: None,
            refresh_token: None,
            id_token: None,
            expires_at: 0,
            earliest_refresh_at: 0,
            scopes: Vec::new(),
            models: Vec::new(),
            verified_models: Vec::new(),
        }
    }
}

impl std::fmt::Debug for Registration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The original's toString rule: client id and
        // connected state only, never a token.
        let connected = self.access_token.is_some()
            && self.scopes.iter().any(|s| s == crate::protocol::PLAN_SCOPE);
        write!(
            f,
            "Registration(client_id={}, connected={})",
            self.client_id, connected
        )
    }
}

impl Registration {
    /// A fresh registration for one issued client id,
    /// before any token exchange.
    pub fn new(client_id: &str) -> Self {
        Self {
            client_id: client_id.to_owned(),
            ..Self::default()
        }
    }

    /// Connected means an access token is present and
    /// the plan scope was granted, the original's rule.
    pub fn connected(&self, config: &Config) -> bool {
        self.access_token.is_some() && self.scopes.iter().any(|s| s == &config.plan_scope)
    }

    /// The sign-out shape: every token wiped, the
    /// catalog cleared, the registration itself kept so
    /// a later reconnect reuses the same client id.
    pub fn without_tokens(mut self) -> Self {
        self.access_token = None;
        self.refresh_token = None;
        self.id_token = None;
        self.expires_at = 0;
        self.earliest_refresh_at = 0;
        self.scopes = Vec::new();
        self.models = Vec::new();
        self.verified_models = Vec::new();
        self
    }
}

/// The whole store, one JSON record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// The stable host id sent as ext_agent_host_id.
    pub host_id: String,
    /// One registration per client id.
    pub accounts: Vec<Registration>,
    /// Whether the first-connect welcome was seen.
    pub welcome_seen: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            host_id: String::new(),
            accounts: Vec::new(),
            welcome_seen: false,
        }
    }
}

impl Store {
    /// A store for a fresh host id (a urn:uuid value the
    /// shell mints on first use).
    pub fn new(host_id: &str) -> Self {
        Self {
            host_id: host_id.to_owned(),
            ..Self::default()
        }
    }

    /// Find one registration by its managed provider id.
    pub fn registration(&self, provider: &str) -> Option<&Registration> {
        self.accounts
            .iter()
            .find(|a| provider_id(&a.client_id) == provider)
    }

    /// Find one registration mutably by provider id.
    pub fn registration_mut(&mut self, provider: &str) -> Option<&mut Registration> {
        self.accounts
            .iter_mut()
            .find(|a| provider_id(&a.client_id) == provider)
    }

    /// Insert or replace one registration, keyed by
    /// client id, the original's replace rule.
    pub fn replace(&mut self, account: Registration) {
        if let Some(slot) = self
            .accounts
            .iter_mut()
            .find(|a| a.client_id == account.client_id)
        {
            *slot = account;
        } else {
            self.accounts.push(account);
        }
    }

    /// The account views the UI lists, in store order.
    pub fn accounts(&self, config: &Config) -> Vec<Account> {
        self.accounts
            .iter()
            .enumerate()
            .map(|(index, entry)| Account {
                provider_id: provider_id(&entry.client_id),
                label: format!(
                    "{} \u{00b7} {}",
                    entry.email.as_deref().unwrap_or("Account"),
                    index + 1
                ),
                connected: entry.connected(config),
                models: entry.models.clone(),
            })
            .collect()
    }
}

/// One account as the UI and the provider catalog see
/// it. Carries no token value, ever.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// The managed provider id, chatgpt:<clientId>.
    pub provider_id: String,
    /// "<email or Account> \u{00b7} <index + 1>".
    pub label: String,
    /// Whether the account is connected.
    pub connected: bool,
    /// The account's models.
    pub models: Vec<ModelEntry>,
}

impl Account {
    /// The managed provider config for this account:
    /// id chatgpt:<clientId>, name "ChatGPT \u{00b7}
    /// <label>", type OPENAI_RESPONSES, base the
    /// resource address, model the first offered model.
    /// None when the account offers no model.
    pub fn config(&self, config: &Config) -> Option<serde_json::Value> {
        let first = self.models.first()?;
        Some(serde_json::json!({
            "id": self.provider_id,
            "name": format!("ChatGPT \u{00b7} {}", self.label),
            "type": PROVIDER_TYPE,
            "base_url": config.resource,
            "model": first.id,
        }))
    }

    /// The same config with a chosen model, the
    /// selectAccount rule: keep the current model when
    /// this account offers it, otherwise its first.
    pub fn config_with_model(
        &self,
        config: &Config,
        current_model: &str,
    ) -> Option<serde_json::Value> {
        let mut value = self.config(config)?;
        let model = self
            .models
            .iter()
            .find(|m| m.id == current_model)
            .or_else(|| self.models.first())?;
        value["model"] = serde_json::Value::String(model.id.clone());
        Some(value)
    }
}

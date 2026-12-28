//! Setup and pairing: the connection record and the
//! pairing flow, ported from the original's
//! TelegramSetupRepository.
//!
//! The connection record is the vault payload: the shell
//! stores the serialized form as ONE encrypted KeyVault
//! record and nowhere else. Its Debug form prints the bot
//! id alone, so a stray log line can never carry the token.

use serde::{Deserialize, Serialize};

use crate::client::{BotApi, BotError, Problem, Update};
use crate::token::{valid_bot_username, valid_token};

/// The encrypted connection record. The token field is a
/// secret: never log this struct's serialized form, never
/// put it in a settings document or a backup.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    /// The bot token (secret, KeyVault only).
    pub token: String,
    /// The bot's numeric id.
    pub bot_id: i64,
    /// The bot's username.
    pub bot_username: String,
    /// The paired owner's user id, when paired.
    pub owner_id: Option<i64>,
    /// The paired owner's chat id, when paired. Must equal
    /// the owner id for the record to be usable.
    pub owner_chat_id: Option<i64>,
    /// The owner's display name, when paired.
    pub owner_name: Option<String>,
    /// The selected project id.
    pub project_id: Option<String>,
    /// The selected chat (session) id.
    pub session_id: Option<String>,
    /// The gateway offset carried with the setup.
    pub offset: i64,
    /// Whether the runtime is enabled.
    pub enabled: bool,
    /// The mode word: ACT or PLAN.
    pub mode: String,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Connection(bot_id={})", self.bot_id)
    }
}

/// The non secret snapshot the settings screen renders.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetupState {
    /// The bot username, when connected.
    pub bot_username: Option<String>,
    /// The owner id, when paired.
    pub owner_id: Option<i64>,
    /// The owner display name, when paired.
    pub owner_name: Option<String>,
    /// The selected project id.
    pub project_id: Option<String>,
    /// The selected session id.
    pub session_id: Option<String>,
    /// Whether the runtime is enabled.
    pub enabled: bool,
    /// The mode word.
    pub mode: String,
}

impl Connection {
    /// The settings snapshot (never the token).
    pub fn snapshot(&self) -> SetupState {
        SetupState {
            bot_username: if self.bot_username.is_empty() {
                None
            } else {
                Some(self.bot_username.clone())
            },
            owner_id: self.owner_id,
            owner_name: self.owner_name.clone(),
            project_id: self.project_id.clone(),
            session_id: self.session_id.clone(),
            enabled: self.enabled,
            mode: self.mode.clone(),
        }
    }

    /// True when a stored record is well formed: either a
    /// valid token with a positive bot id, or a fully empty
    /// record; and an owner, when present, owns its chat.
    /// The original's load check, ported.
    pub fn well_formed(&self) -> bool {
        let token_side = (valid_token(&self.token) && self.bot_id > 0)
            || (self.token.is_empty() && self.bot_id == 0 && self.owner_id.is_none());
        let owner_side = match self.owner_id {
            None => true,
            Some(owner) => owner > 0 && self.owner_chat_id == Some(owner),
        };
        token_side && owner_side
    }

    /// True when this connection may run the gateway: a bot
    /// and a paired owner whose chat is its own.
    pub fn gateway_ready(&self) -> bool {
        self.bot_id > 0
            && self.owner_id.is_some()
            && self.owner_chat_id == self.owner_id
            && valid_token(&self.token)
    }
}

/// One live pairing challenge. The code is built from
/// random bytes the caller supplies (the shell's secure
/// random on device, fixed bytes in tests).
#[derive(Clone, PartialEq)]
pub struct Pairing {
    /// The 16 hex character code.
    pub code: String,
    /// The bot this challenge belongs to.
    pub bot_id: i64,
    /// When the challenge expires, milliseconds.
    pub expires_at: i64,
    /// The token the challenge was made under (secret).
    pub token: String,
}

impl std::fmt::Debug for Pairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pairing(bot_id={})", self.bot_id)
    }
}

/// Build a pairing challenge from 8 random bytes.
pub fn begin_pairing(
    connection: &Connection,
    random_bytes: [u8; 8],
    now_ms: i64,
    validity_ms: i64,
) -> Result<Pairing, BotError> {
    if connection.bot_id <= 0 || !valid_token(&connection.token) {
        return Err(BotError {
            problem: Problem::NotPaired,
            retry_after_seconds: None,
            delivery_uncertain: false,
        });
    }
    let code: String = random_bytes.iter().map(|b| format!("{b:02X}")).collect();
    Ok(Pairing {
        code,
        bot_id: connection.bot_id,
        expires_at: now_ms + validity_ms,
        token: connection.token.clone(),
    })
}

/// Check a challenge is still the live one for this
/// connection and unexpired.
pub fn check_challenge(
    active: Option<&Pairing>,
    challenge: &Pairing,
    connection: &Connection,
    now_ms: i64,
) -> Result<(), BotError> {
    let changed = BotError {
        problem: Problem::PairChanged,
        retry_after_seconds: None,
        delivery_uncertain: false,
    };
    match active {
        Some(live) if std::ptr::eq(live, challenge) || live.code == challenge.code => {}
        _ => return Err(changed),
    }
    if connection.token != challenge.token || connection.bot_id != challenge.bot_id {
        return Err(changed);
    }
    if now_ms >= challenge.expires_at {
        return Err(BotError {
            problem: Problem::PairExpired,
            retry_after_seconds: None,
            delivery_uncertain: false,
        });
    }
    Ok(())
}

/// Find the pairing candidate in one batch of updates: a
/// private `/pair <code>` or `/start pair_<code>` from an
/// account that owns its chat.
pub fn find_pairing_candidate(
    updates: &[Update],
    challenge: &Pairing,
    min_offset: i64,
) -> Option<crate::client::Account> {
    updates
        .iter()
        .filter(|u| u.id >= min_offset)
        .filter_map(|u| u.account.as_ref().map(|a| (u, a)))
        .find(|(u, a)| {
            a.chat_id == a.user_id
                && a.user_id > 0
                && matches!(
                    u.text.as_deref().map(str::trim),
                    Some(text) if text == format!("/pair {}", challenge.code)
                        || text == format!("/start pair_{}", challenge.code)
                )
        })
        .map(|(_, a)| a.clone())
}

/// Confirm a pairing candidate onto the connection: the
/// account must own its chat, and confirming leaves the
/// runtime disabled until it is switched on deliberately.
pub fn confirm_pairing(
    connection: &Connection,
    account: &crate::client::Account,
) -> Result<Connection, BotError> {
    if account.user_id <= 0 || account.chat_id != account.user_id {
        return Err(BotError {
            problem: Problem::PairChanged,
            retry_after_seconds: None,
            delivery_uncertain: false,
        });
    }
    let mut next = connection.clone();
    next.owner_id = Some(account.user_id);
    next.owner_chat_id = Some(account.chat_id);
    next.owner_name = Some(account.name.clone());
    next.enabled = false;
    Ok(next)
}

/// Connect a token: validate the shape, ask the door who
/// the bot is, and build the record. Reusing the same bot
/// keeps the owner and offset; a different bot clears
/// both. The original's connect, ported.
pub fn connect(
    previous: Option<&Connection>,
    token: &str,
    api: &dyn BotApi,
) -> Result<Connection, BotError> {
    let clean = token.trim();
    if !valid_token(clean) {
        return Err(BotError {
            problem: Problem::TokenFormat,
            retry_after_seconds: None,
            delivery_uncertain: false,
        });
    }
    let bot = api.get_me()?;
    if !valid_bot_username(&bot.username) || bot.id <= 0 {
        return Err(BotError {
            problem: Problem::Response,
            retry_after_seconds: None,
            delivery_uncertain: false,
        });
    }
    let same_bot = previous.map(|old| old.bot_id == bot.id).unwrap_or(false);
    Ok(Connection {
        token: clean.to_string(),
        bot_id: bot.id,
        bot_username: bot.username,
        owner_id: previous.and_then(|old| if same_bot { old.owner_id } else { None }),
        owner_chat_id: previous.and_then(|old| if same_bot { old.owner_chat_id } else { None }),
        owner_name: previous.and_then(|old| {
            if same_bot {
                old.owner_name.clone()
            } else {
                None
            }
        }),
        project_id: previous.and_then(|old| old.project_id.clone()),
        session_id: previous.and_then(|old| old.session_id.clone()),
        offset: if same_bot {
            previous.map(|old| old.offset).unwrap_or(0)
        } else {
            0
        },
        enabled: false,
        mode: previous
            .map(|old| old.mode.clone())
            .unwrap_or_else(|| "ACT".to_string()),
    })
}

/// Serialize the connection for the vault. This is the one
/// place the token is written out, and its only caller is
/// the shell's KeyVault write.
pub fn encode_for_vault(connection: &Connection) -> String {
    serde_json::to_string(connection).unwrap_or_default()
}

/// Decode a vault payload, refusing a malformed record.
pub fn decode_from_vault(text: &str) -> Option<Connection> {
    let connection: Connection = serde_json::from_str(text).ok()?;
    if connection.well_formed() {
        Some(connection)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{Account, BotIdentity};

    struct FakeApi;
    impl BotApi for FakeApi {
        fn get_me(&self) -> Result<BotIdentity, BotError> {
            Ok(BotIdentity {
                id: 99,
                username: "alpha_bot".to_string(),
            })
        }
        fn get_updates(&self, _offset: i64) -> Result<Vec<Update>, BotError> {
            Ok(Vec::new())
        }
        fn send_message(&self, _chat_id: i64, _text: &str) -> Result<(), BotError> {
            Ok(())
        }
    }

    const TOKEN: &str = "123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11";

    #[test]
    fn connect_builds_a_record_and_debug_hides_the_token() {
        let connection = connect(None, TOKEN, &FakeApi).unwrap();
        assert_eq!(connection.bot_id, 99);
        assert!(connection.well_formed());
        let debug = format!("{connection:?}");
        assert!(!debug.contains(TOKEN));
        assert!(debug.contains("99"));
        assert_eq!(
            connect(None, "bad token", &FakeApi).unwrap_err().problem,
            Problem::TokenFormat
        );
    }

    #[test]
    fn pairing_round_trip() {
        let connection = connect(None, TOKEN, &FakeApi).unwrap();
        let pairing = begin_pairing(&connection, [0xAB; 8], 1_000, 600_000).unwrap();
        assert_eq!(pairing.code, "ABABABABABABABAB");
        let update = Update {
            id: 5,
            account: Some(Account {
                user_id: 42,
                chat_id: 42,
                name: "Owner".to_string(),
            }),
            text: Some(format!("/pair {}", pairing.code)),
            sent_at_seconds: None,
            message_id: Some(1),
            callback: None,
        };
        let candidate = find_pairing_candidate(&[update], &pairing, 0).unwrap();
        let paired = confirm_pairing(&connection, &candidate).unwrap();
        assert_eq!(paired.owner_id, Some(42));
        assert!(!paired.enabled);
        assert!(paired.gateway_ready());
    }

    #[test]
    fn vault_round_trip_and_malformed_refusal() {
        let connection = connect(None, TOKEN, &FakeApi).unwrap();
        let text = encode_for_vault(&connection);
        assert_eq!(decode_from_vault(&text), Some(connection));
        assert!(decode_from_vault("{\"token\":1}").is_none());
    }
}

//! The Bot API transport seam and its HTTP client.
//!
//! The trait is the whole surface: text, buttons, and
//! callbacks. There is no shell, file, upload, or download
//! method here, exactly the original's boundary. The HTTP
//! client's errors never include the request URL or the
//! token: a failure is a problem word plus, for rate
//! limits, a retry count.

use serde_json::{json, Value};

use crate::token::{valid_bot_username, valid_token};

/// A bot identity from getMe.
#[derive(Debug, Clone, PartialEq)]
pub struct BotIdentity {
    /// The bot's numeric id.
    pub id: i64,
    /// The bot's username.
    pub username: String,
}

/// One Telegram account as an update carries it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Account {
    /// The user's numeric id.
    pub user_id: i64,
    /// The chat's numeric id.
    pub chat_id: i64,
    /// The display name, capped by the parser.
    pub name: String,
}

/// One callback query.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Callback {
    /// The callback query id.
    pub id: String,
    /// The message the button sits on.
    pub message_id: i64,
    /// The callback data.
    pub data: String,
}

/// One update. `account` is Some only for a private chat
/// owned by its sender who is not a bot: the original's
/// privateOwner check, applied at parse time.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    /// The update id.
    pub id: i64,
    /// The private owner account, when the shape allows one.
    pub account: Option<Account>,
    /// The message text, for a plain message update.
    pub text: Option<String>,
    /// The sent-at seconds, when present.
    pub sent_at_seconds: Option<i64>,
    /// The message id, when present.
    pub message_id: Option<i64>,
    /// The callback, when this is a button press.
    pub callback: Option<Callback>,
}

/// One inline button.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    /// The button label.
    pub text: String,
    /// The callback data (1 to 64 bytes).
    pub data: String,
}

/// The plain problem words a setup or transport step can
/// fail with, the original's TelegramSetupProblem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The token shape is wrong.
    TokenFormat,
    /// Telegram rejected the token.
    TokenRejected,
    /// The network did not answer.
    Network,
    /// Telegram is busy.
    RateLimit,
    /// Another receiver polls this bot.
    ReceiverConflict,
    /// An unexpected response.
    Response,
    /// Pairing expired.
    PairExpired,
    /// The bot setup changed mid pairing.
    PairChanged,
    /// No paired account yet.
    NotPaired,
    /// The setup could not be saved.
    Storage,
}

impl Problem {
    /// The plain hint for this problem.
    pub fn hint(self) -> &'static str {
        match self {
            Problem::TokenFormat => "Check the bot token copied from BotFather.",
            Problem::TokenRejected => {
                "Telegram rejected this token. Check BotFather and try again."
            }
            Problem::Network => "Could not reach Telegram. Check your connection and retry.",
            Problem::RateLimit => "Telegram is busy. Wait a little, then retry.",
            Problem::ReceiverConflict => {
                "Another receiver is using this bot. Stop it or use a separate bot."
            }
            Problem::Response => "Telegram returned an unexpected response. Please retry.",
            Problem::PairExpired => "Pairing expired. Start again for a new code.",
            Problem::PairChanged => "Bot setup changed. Pair your account again.",
            Problem::NotPaired => "Pair your Telegram account first.",
            Problem::Storage => "Could not save Telegram setup. Please retry.",
        }
    }

    /// The stable word for this problem, for wire answers.
    pub fn word(self) -> &'static str {
        match self {
            Problem::TokenFormat => "token_format",
            Problem::TokenRejected => "token_rejected",
            Problem::Network => "network",
            Problem::RateLimit => "rate_limit",
            Problem::ReceiverConflict => "receiver_conflict",
            Problem::Response => "response",
            Problem::PairExpired => "pair_expired",
            Problem::PairChanged => "pair_changed",
            Problem::NotPaired => "not_paired",
            Problem::Storage => "storage",
        }
    }
}

/// One failed call: a problem word, an optional retry
/// count, and whether a delivery may have happened.
#[derive(Debug, Clone, PartialEq)]
pub struct BotError {
    /// The problem.
    pub problem: Problem,
    /// Seconds to wait before a retry, when Telegram said.
    pub retry_after_seconds: Option<i64>,
    /// Whether the call may have landed despite the failure.
    pub delivery_uncertain: bool,
}

impl BotError {
    fn new(problem: Problem) -> Self {
        Self {
            problem,
            retry_after_seconds: None,
            delivery_uncertain: false,
        }
    }
}

/// Map an HTTP or envelope error code to a problem, the
/// original's telegramHttpError.
pub fn http_problem(code: i64) -> Problem {
    match code {
        401 | 404 => Problem::TokenRejected,
        409 => Problem::ReceiverConflict,
        429 => Problem::RateLimit,
        _ => Problem::Response,
    }
}

/// The Bot API surface the bridge uses.
pub trait BotApi {
    /// This bot's identity.
    fn get_me(&self) -> Result<BotIdentity, BotError>;
    /// Updates at or after `offset`.
    fn get_updates(&self, offset: i64) -> Result<Vec<Update>, BotError>;
    /// Send one plain text message.
    fn send_message(&self, chat_id: i64, text: &str) -> Result<(), BotError>;
    /// Publish one message with buttons, returning its id.
    fn publish(&self, chat_id: i64, text: &str, buttons: &[Vec<Button>]) -> Result<i64, BotError> {
        let _ = buttons;
        self.send_message(chat_id, text)?;
        Ok(0)
    }
    /// Edit one published message.
    fn edit(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _text: &str,
        _buttons: &[Vec<Button>],
    ) -> Result<(), BotError> {
        Ok(())
    }
    /// Answer one callback query.
    fn answer_callback(&self, _id: &str, _text: &str) -> Result<(), BotError> {
        Ok(())
    }
    /// True when a webhook is set on this bot.
    fn webhook_active(&self) -> Result<bool, BotError> {
        Ok(false)
    }
    /// Register the command list, best effort.
    fn register_commands(&self) -> Result<(), BotError> {
        Ok(())
    }
}

/// Parse one update element, the original's
/// parseTelegramUpdate. A non private chat, a bot sender,
/// or a chat that is not its sender's own yields an update
/// with no account, which the store's allowlist then drops.
pub fn parse_update(element: &Value) -> Option<Update> {
    let update = element.as_object()?;
    let id = update.get("update_id")?.as_i64()?;
    if id < 0 {
        return None;
    }
    let callback = update.get("callback_query");
    let message = update
        .get("message")
        .or_else(|| callback.and_then(|c| c.get("message")));
    let from = callback
        .and_then(|c| c.get("from"))
        .or_else(|| message.and_then(|m| m.get("from")));
    let chat = message.and_then(|m| m.get("chat"));
    let user_id = from.and_then(|f| f.get("id")).and_then(Value::as_i64);
    let chat_id = chat.and_then(|c| c.get("id")).and_then(Value::as_i64);
    let private_owner = user_id.map(|u| u > 0).unwrap_or(false)
        && chat_id.is_some()
        && chat_id == user_id
        && chat.and_then(|c| c.get("type")).and_then(Value::as_str) == Some("private")
        && from.and_then(|f| f.get("is_bot")).and_then(Value::as_bool) == Some(false);
    let first = from
        .and_then(|f| f.get("first_name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let last = from
        .and_then(|f| f.get("last_name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let name: String = format!("{first} {last}")
        .trim()
        .chars()
        .take(120)
        .collect::<String>()
        .if_empty("Telegram account");
    let message_id = message
        .and_then(|m| m.get("message_id"))
        .and_then(Value::as_i64)
        .filter(|m| *m > 0);
    let callback_id = callback
        .and_then(|c| c.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let callback_data = callback
        .and_then(|c| c.get("data"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let action = if private_owner
        && message_id.is_some()
        && !callback_id.is_empty()
        && callback_data
            .as_ref()
            .map(|d| !d.is_empty() && d.len() <= 64)
            .unwrap_or(false)
    {
        Some(Callback {
            id: callback_id,
            message_id: message_id.unwrap_or(0),
            data: callback_data.unwrap_or_default(),
        })
    } else {
        None
    };
    Some(Update {
        id,
        account: if private_owner {
            Some(Account {
                user_id: user_id.unwrap_or(0),
                chat_id: chat_id.unwrap_or(0),
                name,
            })
        } else {
            None
        },
        text: if callback.is_none() {
            message
                .and_then(|m| m.get("text"))
                .and_then(Value::as_str)
                .map(str::to_string)
        } else {
            None
        },
        sent_at_seconds: message.and_then(|m| m.get("date")).and_then(Value::as_i64),
        message_id,
        callback: action,
    })
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

/// The production Bot API client over HTTPS (ureq). The
/// token rides only in the request URL it builds; no error
/// path formats that URL.
pub struct HttpBotClient {
    token: String,
    base_url: String,
    poll_timeout_seconds: u32,
}

impl HttpBotClient {
    /// Build a client, refusing a malformed token whole.
    pub fn new(token: &str, base_url: &str, poll_timeout_seconds: u32) -> Result<Self, BotError> {
        if !valid_token(token) {
            return Err(BotError::new(Problem::TokenFormat));
        }
        Ok(Self {
            token: token.to_string(),
            base_url: base_url.trim_end_matches('/').to_string(),
            poll_timeout_seconds,
        })
    }

    fn call(&self, method: &str, payload: Value) -> Result<Value, BotError> {
        let url = format!("{}/bot{}/{}", self.base_url, self.token, method);
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(
                u64::from(self.poll_timeout_seconds) + 20,
            ))
            .redirects(0)
            .build();
        let response = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .send_string(&payload.to_string());
        let (status, body) = match response {
            Ok(resp) => {
                let status = resp.status();
                let text = resp.into_string().unwrap_or_default();
                (status, text)
            }
            Err(ureq::Error::Status(status, resp)) => {
                let text = resp.into_string().unwrap_or_default();
                (status, text)
            }
            Err(_) => {
                return Err(BotError {
                    problem: Problem::Network,
                    retry_after_seconds: None,
                    delivery_uncertain: true,
                })
            }
        };
        let envelope: Value = serde_json::from_str(&body).map_err(|_| BotError {
            problem: if (200..300).contains(&status) {
                Problem::Response
            } else {
                http_problem(i64::from(status))
            },
            retry_after_seconds: None,
            delivery_uncertain: true,
        })?;
        if method == "editMessageText" && status == 400 {
            let description = envelope
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            if description
                .to_lowercase()
                .contains("message is not modified")
            {
                return Ok(Value::Bool(true));
            }
        }
        let retry_after = envelope
            .get("parameters")
            .and_then(|p| p.get("retry_after"))
            .and_then(Value::as_i64)
            .map(|v| v.clamp(1, 86_400));
        if !(200..300).contains(&status) {
            return Err(BotError {
                problem: http_problem(i64::from(status)),
                retry_after_seconds: retry_after,
                delivery_uncertain: false,
            });
        }
        if envelope.get("ok").and_then(Value::as_bool) != Some(true) {
            let code = envelope
                .get("error_code")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            return Err(BotError {
                problem: http_problem(code),
                retry_after_seconds: retry_after,
                delivery_uncertain: false,
            });
        }
        envelope
            .get("result")
            .cloned()
            .ok_or_else(|| BotError::new(Problem::Response))
    }

    fn message_payload(&self, chat_id: i64, text: &str, buttons: &[Vec<Button>]) -> Value {
        let rows: Vec<Value> = buttons
            .iter()
            .map(|row| {
                json!(row
                    .iter()
                    .map(|button| json!({
                        "text": button.text.chars().take(80).collect::<String>(),
                        "callback_data": button.data,
                    }))
                    .collect::<Vec<_>>())
            })
            .collect();
        json!({
            "chat_id": chat_id,
            "text": crate::format::html(text),
            "parse_mode": "HTML",
            "link_preview_options": { "is_disabled": true },
            "reply_markup": { "inline_keyboard": rows },
        })
    }
}

impl BotApi for HttpBotClient {
    fn get_me(&self) -> Result<BotIdentity, BotError> {
        let bot = self.call("getMe", json!({}))?;
        let id = bot.get("id").and_then(Value::as_i64).unwrap_or(0);
        let username = bot
            .get("username")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if id <= 0
            || bot.get("is_bot").and_then(Value::as_bool) != Some(true)
            || !valid_bot_username(&username)
        {
            return Err(BotError::new(Problem::Response));
        }
        Ok(BotIdentity { id, username })
    }

    fn get_updates(&self, offset: i64) -> Result<Vec<Update>, BotError> {
        let updates = self.call(
            "getUpdates",
            json!({
                "offset": offset,
                "timeout": self.poll_timeout_seconds,
                "allowed_updates": ["message", "callback_query"],
            }),
        )?;
        let rows = updates.as_array().cloned().unwrap_or_default();
        Ok(rows.iter().filter_map(parse_update).collect())
    }

    fn send_message(&self, chat_id: i64, text: &str) -> Result<(), BotError> {
        self.call("sendMessage", json!({ "chat_id": chat_id, "text": text }))?;
        Ok(())
    }

    fn publish(&self, chat_id: i64, text: &str, buttons: &[Vec<Button>]) -> Result<i64, BotError> {
        let message = self.call("sendMessage", self.message_payload(chat_id, text, buttons))?;
        message
            .get("message_id")
            .and_then(Value::as_i64)
            .filter(|id| *id > 0)
            .ok_or(BotError {
                problem: Problem::Response,
                retry_after_seconds: None,
                delivery_uncertain: true,
            })
    }

    fn edit(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
        buttons: &[Vec<Button>],
    ) -> Result<(), BotError> {
        let mut payload = self.message_payload(chat_id, text, buttons);
        payload["message_id"] = json!(message_id);
        self.call("editMessageText", payload)?;
        Ok(())
    }

    fn answer_callback(&self, id: &str, text: &str) -> Result<(), BotError> {
        self.call(
            "answerCallbackQuery",
            json!({
                "callback_query_id": id,
                "text": text.chars().take(180).collect::<String>(),
            }),
        )?;
        Ok(())
    }

    fn webhook_active(&self) -> Result<bool, BotError> {
        let info = self.call("getWebhookInfo", json!({}))?;
        Ok(info
            .get("url")
            .and_then(Value::as_str)
            .map(|u| !u.is_empty())
            .unwrap_or(false))
    }

    fn register_commands(&self) -> Result<(), BotError> {
        let commands: Vec<Value> = [
            ("help", "Show controls"),
            ("new", "Start a new chat"),
            ("projects", "Choose a project"),
            ("chats", "Choose a chat"),
            ("model", "Choose a model"),
            ("status", "Show project, model and task status"),
            ("stop", "Stop the task and its queue"),
            ("retry", "Retry or resume a saved request"),
            ("mode", "Switch between plan and act"),
            ("pause", "Pause Telegram"),
        ]
        .iter()
        .map(|(name, description)| json!({ "command": name, "description": description }))
        .collect();
        self.call("setMyCommands", json!({ "commands": commands }))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private_message(user: i64, chat: i64, text: &str) -> Value {
        json!({
            "update_id": 5,
            "message": {
                "message_id": 9,
                "date": 100,
                "text": text,
                "from": { "id": user, "is_bot": false, "first_name": "Owner" },
                "chat": { "id": chat, "type": "private" },
            },
        })
    }

    #[test]
    fn parse_keeps_only_the_private_owner_shape() {
        let update = parse_update(&private_message(42, 42, "hello")).unwrap();
        assert_eq!(update.account.as_ref().unwrap().user_id, 42);
        assert_eq!(update.text.as_deref(), Some("hello"));
        let group = parse_update(&private_message(42, -100, "hello")).unwrap();
        assert!(group.account.is_none());
        let stranger = parse_update(&private_message(7, 42, "hello")).unwrap();
        assert!(stranger.account.is_none());
    }

    #[test]
    fn http_problem_mapping() {
        assert_eq!(http_problem(401), Problem::TokenRejected);
        assert_eq!(http_problem(409), Problem::ReceiverConflict);
        assert_eq!(http_problem(429), Problem::RateLimit);
        assert_eq!(http_problem(500), Problem::Response);
    }

    #[test]
    fn bad_token_refused_before_any_call() {
        let refused = HttpBotClient::new("bad", "https://example.invalid", 20);
        assert!(matches!(refused, Err(e) if e.problem == Problem::TokenFormat));
    }
}

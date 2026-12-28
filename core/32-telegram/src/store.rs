//! The durable gateway record: requests, deliveries, and
//! button actions in one JSON document, ported from the
//! original's TelegramGatewayStore.
//!
//! The commit rule is the original's: the update offset
//! advances in the same change as the requests it carried,
//! so an update is never acknowledged before its request
//! is durable. The file form writes a temp file, syncs it,
//! and renames it over the original.
//!
//! The allowlist gate lives in ingest: an update whose
//! account is not the paired owner (user id and chat id
//! both equal to the owner) is dropped, and dropped means
//! nothing is stored for it and no delivery is made for
//! it. It does nothing and says nothing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::client::{Callback, Update};
use crate::config::TelegramConfig;

/// A request's lifecycle word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RequestStatus {
    /// Ingested, not yet dispatched.
    Received,
    /// Queued as a prompt for the agent.
    Queued,
    /// The agent run is starting.
    Starting,
    /// The agent run is running.
    Running,
    /// Finished with a reply.
    Completed,
    /// Failed.
    Failed,
    /// Interrupted by a process stop.
    Interrupted,
    /// Cancelled by /stop or a pause.
    Cancelled,
}

/// A delivery's lifecycle word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeliveryStatus {
    /// Waiting to send.
    Pending,
    /// A send is in flight.
    Sending,
    /// Sent.
    Sent,
    /// The send failed.
    Failed,
    /// The send may or may not have landed.
    Uncertain,
}

/// One stored callback.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredCallback {
    /// The callback query id.
    pub id: String,
    /// The message the button sits on.
    pub message_id: i64,
    /// The callback data.
    pub data: String,
}

impl From<&Callback> for StoredCallback {
    fn from(callback: &Callback) -> Self {
        Self {
            id: callback.id.clone(),
            message_id: callback.message_id,
            data: callback.data.clone(),
        }
    }
}

/// One ingested request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// The update id, which is also the request id.
    pub id: i64,
    /// The message text, capped at ingest.
    pub text: String,
    /// When it was received, milliseconds.
    pub received_at: i64,
    /// The callback, when this request is a button press.
    pub callback: Option<StoredCallback>,
    /// The lifecycle word.
    pub status: RequestStatus,
    /// The selected chat id, stamped at dispatch.
    pub session_id: Option<String>,
    /// The selected project id, stamped at dispatch.
    pub project_id: Option<String>,
    /// The mode word stamped at dispatch.
    pub mode: String,
    /// The progress message id, once one is published.
    pub progress_message_id: Option<i64>,
    /// The plain error line, when failed.
    pub error: Option<String>,
    /// Whether this request resumes a saved task.
    pub resume: bool,
    /// How many work attempts ran.
    pub attempt: i64,
}

impl Request {
    /// The durable prompt id for this request under one
    /// binding, the original's shape.
    pub fn prompt_id(&self, binding: &str) -> String {
        format!("telegram-{}-{}", binding.replace(':', "-"), self.id)
    }

    /// True while the agent is working on this request.
    pub fn active(&self) -> bool {
        matches!(
            self.status,
            RequestStatus::Starting | RequestStatus::Running
        )
    }

    /// True when /retry or /resume may take this request.
    pub fn retryable(&self) -> bool {
        matches!(
            self.status,
            RequestStatus::Failed | RequestStatus::Interrupted
        )
    }
}

/// One stored button on a delivery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredButton {
    /// The button label.
    pub text: String,
    /// The action id the button carries.
    pub action_id: String,
}

/// One button action. Actions are one shot: consuming one
/// marks it used, checks the message id, and checks the
/// expiry, atomically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    /// The action id (also the callback data suffix).
    pub id: String,
    /// The action kind word.
    pub kind: String,
    /// The action value.
    pub value: String,
    /// An extra value, when the kind needs two.
    pub extra: String,
    /// The session the action belongs to.
    pub session_id: Option<String>,
    /// The message the button sits on, once delivered.
    pub message_id: Option<i64>,
    /// When the action stops being live, milliseconds.
    pub expires_at: i64,
    /// Whether the action was already answered.
    pub consumed: bool,
}

/// One outbound delivery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Delivery {
    /// The delivery key, unique per logical message.
    pub key: String,
    /// The text to send.
    pub text: String,
    /// Button rows.
    pub buttons: Vec<Vec<StoredButton>>,
    /// The Telegram message id, once sent.
    pub message_id: Option<i64>,
    /// The request this delivery belongs to, when one.
    pub request_id: Option<i64>,
    /// Whether this is an editable progress message.
    pub progress: bool,
    /// The lifecycle word.
    pub status: DeliveryStatus,
    /// How many sends were tried.
    pub attempts: i64,
    /// When a retry may run, milliseconds.
    pub retry_at: i64,
    /// The plain error line, when failed.
    pub error: Option<String>,
    /// Higher sends first.
    pub priority: i64,
}

impl Delivery {
    /// A plain pending delivery.
    pub fn new(key: &str, text: &str, priority: i64) -> Self {
        Self {
            key: key.to_string(),
            text: text.to_string(),
            buttons: Vec::new(),
            message_id: None,
            request_id: None,
            progress: false,
            status: DeliveryStatus::Pending,
            attempts: 0,
            retry_at: 0,
            error: None,
            priority,
        }
    }
}

/// The whole gateway record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Record {
    /// The binding word, bot id and owner id joined.
    pub binding: String,
    /// The bot id this record belongs to.
    pub bot_id: i64,
    /// The next update offset.
    pub offset: i64,
    /// Every kept request.
    pub requests: Vec<Request>,
    /// Every kept delivery.
    pub deliveries: Vec<Delivery>,
    /// Every kept action.
    pub actions: Vec<Action>,
}

/// The binding word for one connection.
pub fn binding(bot_id: i64, owner_id: i64) -> String {
    format!("{bot_id}:{owner_id}")
}

/// What one ingest did, as counts for diag. Refused counts
/// updates dropped by the allowlist: they left no row and
/// no delivery behind.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IngestOutcome {
    /// Requests stored.
    pub stored: usize,
    /// Updates dropped by the allowlist.
    pub refused: usize,
}

/// The store seam: the gateway works against this trait,
/// tests use the memory form, the shell uses the file form.
pub trait GatewayStore {
    /// The current record.
    fn record(&self) -> Record;
    /// Apply one change and persist it before returning.
    fn change(&mut self, block: impl FnOnce(Record) -> Record) -> Record;
}

/// An in memory store for tests.
#[derive(Debug, Default)]
pub struct MemoryStore {
    record: Record,
}

impl MemoryStore {
    /// A store over one starting record.
    pub fn new(record: Record) -> Self {
        Self { record }
    }
}

impl GatewayStore for MemoryStore {
    fn record(&self) -> Record {
        self.record.clone()
    }

    fn change(&mut self, block: impl FnOnce(Record) -> Record) -> Record {
        self.record = block(self.record.clone());
        self.record.clone()
    }
}

/// A file store: one JSON file, written by temp file,
/// sync, and rename, the original's atomic shape.
pub struct FileStore {
    path: PathBuf,
    record: Record,
    /// The plain load error line, when the saved record
    /// could not be read. A store with a load error refuses
    /// changes, so saved work is never silently discarded.
    pub load_error: Option<String>,
}

impl FileStore {
    /// Open the store at `path`, recovering interrupted
    /// deliveries the original's way.
    pub fn open(path: &Path) -> Self {
        let (mut record, load_error) = match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Record>(&text) {
                Ok(record) => (record, None),
                Err(_) => (
                    Record::default(),
                    Some(
                        "Telegram's saved requests could not be read. App chats are still available."
                            .to_string(),
                    ),
                ),
            },
            Err(_) => (Record::default(), None),
        };
        recover_sending(&mut record);
        Self {
            path: path.to_path_buf(),
            record,
            load_error,
        }
    }

    fn persist(&self, record: &Record) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string(record).unwrap_or_default();
        let tmp = self.path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)
    }
}

impl GatewayStore for FileStore {
    fn record(&self) -> Record {
        self.record.clone()
    }

    fn change(&mut self, block: impl FnOnce(Record) -> Record) -> Record {
        assert!(
            self.load_error.is_none(),
            "telegram store: change refused, the saved record could not be read"
        );
        let next = block(self.record.clone());
        assert!(next.offset >= 0, "telegram store: offset went negative");
        if self.persist(&next).is_ok() {
            self.record = next;
        }
        self.record.clone()
    }
}

/// Move interrupted SENDING deliveries back to a safe
/// word: PENDING when the message id is known, UNCERTAIN
/// when it is not.
pub fn recover_sending(record: &mut Record) {
    for delivery in &mut record.deliveries {
        if delivery.status == DeliveryStatus::Sending {
            delivery.status = if delivery.message_id.is_some() {
                DeliveryStatus::Pending
            } else {
                DeliveryStatus::Uncertain
            };
            delivery.error = Some(crate::config::DELIVERY_INTERRUPTED_TEXT.to_string());
        }
    }
}

fn prune_requests(rows: Vec<Request>, kept: usize) -> Vec<Request> {
    fn terminal(row: &Request) -> bool {
        matches!(
            row.status,
            RequestStatus::Completed | RequestStatus::Cancelled
        ) || (row.status == RequestStatus::Failed && row.session_id.is_none())
    }
    let terminal_ids: HashSet<i64> = rows
        .iter()
        .filter(|row| terminal(row))
        .rev()
        .take(kept)
        .map(|row| row.id)
        .collect();
    rows.into_iter()
        .filter(|row| !terminal(row) || terminal_ids.contains(&row.id))
        .collect()
}

/// Ingest one batch of updates for `owner`. Only updates
/// from the owner's own private chat become requests;
/// every other update is counted refused and leaves
/// nothing behind. The offset advances in the same change.
pub fn ingest<S: GatewayStore>(
    store: &mut S,
    updates: &[Update],
    owner: i64,
    now_ms: i64,
    config: &TelegramConfig,
) -> IngestOutcome {
    let mut outcome = IngestOutcome::default();
    let stored = store.change(|mut saved| {
        let mut known: HashSet<i64> = saved.requests.iter().map(|r| r.id).collect();
        let mut pending = saved
            .requests
            .iter()
            .filter(|r| matches!(r.status, RequestStatus::Received | RequestStatus::Queued))
            .count() as u32;
        let mut received: Vec<Request> = Vec::new();
        for update in updates {
            if update.id < saved.offset {
                continue;
            }
            let allowed = update
                .account
                .as_ref()
                .map(|a| a.user_id == owner && a.chat_id == owner)
                .unwrap_or(false);
            if !allowed || (update.text.is_none() && update.callback.is_none()) {
                outcome.refused += 1;
                continue;
            }
            if !known.insert(update.id) {
                continue;
            }
            let callback = update.callback.as_ref().map(StoredCallback::from);
            let text = update.text.clone().unwrap_or_default();
            let command = text
                .trim()
                .split([' ', '\n'])
                .next()
                .unwrap_or("")
                .split('@')
                .next()
                .unwrap_or("")
                .to_lowercase();
            let is_prompt = callback.is_none() && (!command.starts_with('/') || command == "/ask");
            let too_long = text.chars().count() as u32 > config.text_max_chars;
            let queue_full = is_prompt && pending >= config.queue_max;
            let rejected = too_long || queue_full;
            if !rejected && is_prompt {
                pending += 1;
            }
            received.push(Request {
                id: update.id,
                text: text.chars().take(config.text_max_chars as usize).collect(),
                received_at: now_ms,
                callback,
                status: if rejected {
                    RequestStatus::Failed
                } else {
                    RequestStatus::Received
                },
                session_id: None,
                project_id: None,
                mode: "ACT".to_string(),
                progress_message_id: None,
                error: if too_long {
                    Some(format!(
                        "{} Send up to {} characters.",
                        crate::config::TOO_LONG_TEXT,
                        config.text_max_chars
                    ))
                } else if queue_full {
                    Some(crate::config::QUEUE_FULL_TEXT.to_string())
                } else {
                    None
                },
                resume: false,
                attempt: 0,
            });
        }
        outcome.stored = received.len();
        let rejected_rows: Vec<Delivery> = received
            .iter()
            .filter(|r| r.status == RequestStatus::Failed)
            .map(|r| {
                Delivery::new(
                    &format!("rejected-{}", r.id),
                    &format!("Request #{}: {}", r.id, r.error.clone().unwrap_or_default()),
                    2,
                )
            })
            .collect();
        let next_offset = updates
            .iter()
            .map(|u| u.id + 1)
            .max()
            .map(|next| next.max(saved.offset))
            .unwrap_or(saved.offset);
        saved.offset = next_offset;
        saved.requests = prune_requests(
            saved.requests.into_iter().chain(received).collect(),
            config.terminal_kept as usize,
        );
        saved.deliveries.extend(rejected_rows);
        saved
    });
    let _ = stored;
    outcome
}

/// Bind the store to one connection: a new binding starts
/// a fresh record carrying the furthest offset known for
/// the same bot.
pub fn bind<S: GatewayStore>(store: &mut S, bot_id: i64, owner: i64, connection_offset: i64) {
    let word = binding(bot_id, owner);
    store.change(|saved| {
        if saved.binding == word {
            return saved;
        }
        let offset = if saved.bot_id == bot_id {
            saved.offset.max(connection_offset)
        } else {
            connection_offset
        };
        Record {
            binding: word,
            bot_id,
            offset,
            ..Record::default()
        }
    });
}

/// Enqueue one delivery plus its actions, deduplicated by
/// key, trimming SENT rows to the kept count.
pub fn enqueue<S: GatewayStore>(
    store: &mut S,
    delivery: Delivery,
    actions: Vec<Action>,
    config: &TelegramConfig,
    now_ms: i64,
) {
    store.change(|mut saved| {
        if saved.deliveries.iter().any(|d| d.key == delivery.key) {
            return saved;
        }
        let mut sent: Vec<Delivery> = saved
            .deliveries
            .iter()
            .filter(|d| d.status == DeliveryStatus::Sent)
            .rev()
            .take(config.sent_kept as usize)
            .cloned()
            .collect();
        sent.reverse();
        let unsent: Vec<Delivery> = saved
            .deliveries
            .into_iter()
            .filter(|d| d.status != DeliveryStatus::Sent)
            .collect();
        saved.deliveries = sent.into_iter().chain(unsent).chain([delivery]).collect();
        saved.actions = saved
            .actions
            .into_iter()
            .filter(|a| !a.consumed && a.expires_at > now_ms)
            .chain(actions)
            .collect();
        saved
    });
}

/// Consume one action atomically: it must exist, be
/// unconsumed, be unexpired, and sit on the message the
/// callback came from. A replay earns None.
pub fn consume_action<S: GatewayStore>(
    store: &mut S,
    id: &str,
    message_id: i64,
    now_ms: i64,
) -> Option<Action> {
    let mut found: Option<Action> = None;
    store.change(|mut saved| {
        for action in &mut saved.actions {
            if action.id == id
                && !action.consumed
                && action.expires_at > now_ms
                && action.message_id == Some(message_id)
            {
                action.consumed = true;
                found = Some(action.clone());
            }
        }
        saved
    });
    found
}

/// Record a delivery as sent: stamp the message id, bind
/// its button actions to that message, and remember the
/// progress message id on its request.
pub fn delivered<S: GatewayStore>(store: &mut S, key: &str, message_id: i64) {
    store.change(|mut saved| {
        let Some(delivery) = saved.deliveries.iter().find(|d| d.key == key).cloned() else {
            return saved;
        };
        let action_ids: HashSet<String> = delivery
            .buttons
            .iter()
            .flatten()
            .map(|b| b.action_id.clone())
            .collect();
        for row in &mut saved.deliveries {
            if row.key == key {
                row.status = DeliveryStatus::Sent;
                row.error = None;
                row.message_id = Some(message_id);
            }
        }
        for action in &mut saved.actions {
            if action_ids.contains(&action.id) {
                action.message_id = Some(message_id);
            }
        }
        if delivery.progress {
            for request in &mut saved.requests {
                if Some(request.id) == delivery.request_id && request.progress_message_id.is_none()
                {
                    request.progress_message_id = Some(message_id);
                }
            }
        }
        saved
    });
}

/// Update one request in place.
pub fn update_request<S: GatewayStore>(
    store: &mut S,
    id: i64,
    transform: impl FnOnce(Request) -> Request,
) {
    let mut transform = Some(transform);
    store.change(|mut saved| {
        for row in &mut saved.requests {
            if row.id == id {
                if let Some(f) = transform.take() {
                    let old = row.clone();
                    *row = f(old);
                }
                break;
            }
        }
        saved
    });
}

/// Update one delivery in place.
pub fn update_delivery<S: GatewayStore>(
    store: &mut S,
    key: &str,
    transform: impl FnOnce(Delivery) -> Delivery,
) {
    let mut transform = Some(transform);
    store.change(|mut saved| {
        for row in &mut saved.deliveries {
            if row.key == key {
                if let Some(f) = transform.take() {
                    let old = row.clone();
                    *row = f(old);
                }
                break;
            }
        }
        saved
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Account;

    fn update(id: i64, user: i64, chat: i64, text: &str) -> Update {
        Update {
            id,
            account: Some(Account {
                user_id: user,
                chat_id: chat,
                name: "Owner".to_string(),
            }),
            text: Some(text.to_string()),
            sent_at_seconds: None,
            message_id: Some(1),
            callback: None,
        }
    }

    #[test]
    fn allowlisted_message_is_stored_and_offset_advances() {
        let mut store = MemoryStore::default();
        let config = TelegramConfig::default();
        let outcome = ingest(
            &mut store,
            &[update(10, 42, 42, "hello agent")],
            42,
            100,
            &config,
        );
        assert_eq!(outcome.stored, 1);
        assert_eq!(outcome.refused, 0);
        let record = store.record();
        assert_eq!(record.offset, 11);
        assert_eq!(record.requests.len(), 1);
        assert_eq!(record.requests[0].status, RequestStatus::Received);
    }

    #[test]
    fn non_allowlisted_sender_does_nothing_and_says_nothing() {
        let mut store = MemoryStore::default();
        let config = TelegramConfig::default();
        let outcome = ingest(
            &mut store,
            &[
                update(10, 7, 7, "run something"),
                update(11, 42, -100, "group text"),
            ],
            42,
            100,
            &config,
        );
        assert_eq!(outcome.stored, 0);
        assert_eq!(outcome.refused, 2);
        let record = store.record();
        assert!(record.requests.is_empty());
        assert!(
            record.deliveries.is_empty(),
            "a refused sender earns no reply"
        );
        assert_eq!(
            record.offset, 12,
            "the offset still advances past refused updates"
        );
    }

    #[test]
    fn too_long_message_is_rejected_with_a_reply() {
        let mut store = MemoryStore::default();
        let config = TelegramConfig {
            text_max_chars: 10,
            ..TelegramConfig::default()
        };
        let outcome = ingest(
            &mut store,
            &[update(3, 42, 42, "this is far too long")],
            42,
            0,
            &config,
        );
        assert_eq!(outcome.stored, 1);
        let record = store.record();
        assert_eq!(record.requests[0].status, RequestStatus::Failed);
        assert_eq!(record.deliveries.len(), 1);
    }

    #[test]
    fn action_consume_is_one_shot() {
        let mut store = MemoryStore::default();
        let config = TelegramConfig::default();
        let action = Action {
            id: "a1".to_string(),
            kind: "approve".to_string(),
            value: String::new(),
            extra: String::new(),
            session_id: None,
            message_id: None,
            expires_at: 10_000,
            consumed: false,
        };
        let mut delivery = Delivery::new("d1", "ok?", 1);
        delivery.buttons = vec![vec![StoredButton {
            text: "Approve".to_string(),
            action_id: "a1".to_string(),
        }]];
        enqueue(&mut store, delivery, vec![action], &config, 0);
        delivered(&mut store, "d1", 55);
        assert!(consume_action(&mut store, "a1", 55, 100).is_some());
        assert!(
            consume_action(&mut store, "a1", 55, 100).is_none(),
            "replay refused"
        );
        assert!(
            consume_action(&mut store, "a1", 99, 100).is_none(),
            "wrong message refused"
        );
    }

    #[test]
    fn recover_sending_splits_on_message_id() {
        let known = Delivery {
            status: DeliveryStatus::Sending,
            message_id: Some(3),
            ..Delivery::new("a", "x", 1)
        };
        let unknown = Delivery {
            status: DeliveryStatus::Sending,
            ..Delivery::new("b", "y", 1)
        };
        let mut record = Record {
            deliveries: vec![known, unknown],
            ..Record::default()
        };
        recover_sending(&mut record);
        assert_eq!(record.deliveries[0].status, DeliveryStatus::Pending);
        assert_eq!(record.deliveries[1].status, DeliveryStatus::Uncertain);
    }
}

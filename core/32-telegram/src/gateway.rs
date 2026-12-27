//! The gateway: polling, command processing, agent work,
//! and reply delivery, ported from the original's
//! TelegramGateway in step form.
//!
//! The original runs four loops; this crate runs the same
//! four steps as callable units (poll_once, process_next,
//! work_next, deliver_next) so the shell can drive them
//! from its own service loop and tests can drive them one
//! step at a time. The order and the rules are the
//! original's: ingest is durable before dispatch, a plain
//! message queues a prompt, commands answer directly, and
//! deliveries go one at a time under the rate limit pause
//! the shell observes between deliver_next calls.
//!
//! The bridge is the only seam to the agent. Telegram can
//! answer a decision a run already raised; it cannot
//! create an approval, raise a permission, or reach a
//! shell, a file, or a download. Remote work rides the
//! same approvals ladder as local work because the bridge
//! starts runs through the same run system.

use crate::client::{BotApi, BotError, Button, Problem};
use crate::config::TelegramConfig;
use crate::store::{
    consume_action, delivered, enqueue, ingest, update_delivery, update_request, Action, Delivery,
    GatewayStore, IngestOutcome, Request, RequestStatus,
};

/// A decision a run is waiting on, as the bridge reports
/// it. The fingerprint binds a button to this exact
/// prompt: a stale button cannot answer a different one.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The kind word: approval, question, or environment.
    pub kind: String,
    /// The prompt text shown to the owner.
    pub text: String,
    /// A stable fingerprint of this exact prompt.
    pub fingerprint: String,
    /// The session the prompt belongs to.
    pub session_id: Option<String>,
    /// Choice labels for a question (at most the menu page
    /// size are published).
    pub options: Vec<String>,
}

/// The seam between Telegram and the app's run system.
/// Implementations live in the shell; tests use fakes.
pub trait AgentBridge {
    /// The /status text: project, model, and task state.
    fn status_text(&self) -> String;
    /// Start the agent on one queued prompt and return its
    /// final text. The implementation runs the prompt
    /// through the ordinary run system, approvals ladder
    /// included, with no extra rung for the remote sender.
    fn start_prompt(&self, request: &Request) -> Result<String, String>;
    /// Stop the current run and cancel its queue.
    fn stop_current(&self) -> String;
    /// Create and select a fresh chat; returns the reply.
    fn new_chat(&self) -> String;
    /// The menu text for one kind word (projects, chats,
    /// model), or None when this bridge has no menu.
    fn menu_text(&self, _kind: &str) -> Option<String> {
        None
    }
    /// The pending decision for one session, when one waits.
    fn pending_decision(&self, _request: &Request) -> Option<Decision> {
        None
    }
    /// Answer one consumed action against the run system.
    fn decide(&self, _action: &Action) -> Result<String, String> {
        Err("No decision is waiting.".to_string())
    }
}

/// One poll step: refuse a webhook bot, pull updates at
/// the stored offset, and ingest them durably.
pub fn poll_once<S: GatewayStore>(
    api: &dyn BotApi,
    store: &mut S,
    owner: i64,
    config: &TelegramConfig,
    now_ms: i64,
) -> Result<IngestOutcome, BotError> {
    if api.webhook_active()? {
        return Err(BotError {
            problem: Problem::ReceiverConflict,
            retry_after_seconds: None,
            delivery_uncertain: false,
        });
    }
    let offset = store.record().offset;
    let updates = api.get_updates(offset)?;
    Ok(ingest(store, &updates, owner, now_ms, config))
}

/// The command word and the rest of one message.
pub fn split_command(text: &str) -> (String, String) {
    let trimmed = text.trim();
    let mut parts = trimmed.splitn(2, [' ', '\n']);
    let head = parts.next().unwrap_or("");
    let command = head.split('@').next().unwrap_or("").to_lowercase();
    let args = parts.next().unwrap_or("").trim().to_string();
    (command, args)
}

/// Page one menu: at most `page` labels plus a More marker
/// when more remain, the original's menu shape.
pub fn menu_page(labels: &[String], page: usize) -> (Vec<String>, bool) {
    let shown: Vec<String> = labels.iter().take(page).cloned().collect();
    let more = labels.len() > shown.len();
    (shown, more)
}

fn reply<S: GatewayStore>(
    store: &mut S,
    request_id: i64,
    text: &str,
    config: &TelegramConfig,
    now_ms: i64,
) {
    let mut delivery = Delivery::new(&format!("reply-{request_id}"), text, 1);
    delivery.request_id = Some(request_id);
    enqueue(store, delivery, Vec::new(), config, now_ms);
}

fn complete<S: GatewayStore>(store: &mut S, id: i64) {
    update_request(store, id, |mut row| {
        row.status = RequestStatus::Completed;
        row
    });
}

fn fail<S: GatewayStore>(store: &mut S, id: i64, error: &str) {
    let error = error.to_string();
    update_request(store, id, move |mut row| {
        row.status = RequestStatus::Failed;
        row.error = Some(error);
        row
    });
}

/// What one process step did, for diag and the surface.
#[derive(Debug, Clone, PartialEq)]
pub enum ProcessOutcome {
    /// No received request was waiting.
    Idle,
    /// A command was answered with a reply delivery.
    Command(String),
    /// A prompt was queued for the agent path.
    Queued(i64),
    /// A callback action was consumed and answered.
    Callback(String),
    /// A callback was refused (expired, replayed, or stale).
    CallbackRefused,
    /// The gateway should pause after delivering (the
    /// /pause command).
    Pause(i64),
}

/// Process the oldest received request, once.
pub fn process_next<S: GatewayStore>(
    store: &mut S,
    bridge: &dyn AgentBridge,
    config: &TelegramConfig,
    now_ms: i64,
) -> ProcessOutcome {
    let Some(request) = store
        .record()
        .requests
        .into_iter()
        .find(|r| r.status == RequestStatus::Received)
    else {
        return ProcessOutcome::Idle;
    };
    if let Some(callback) = request.callback.clone() {
        return handle_callback(store, bridge, &request, &callback, config, now_ms);
    }
    handle_message(store, bridge, &request, config, now_ms)
}

fn handle_callback<S: GatewayStore>(
    store: &mut S,
    bridge: &dyn AgentBridge,
    request: &Request,
    callback: &crate::store::StoredCallback,
    config: &TelegramConfig,
    now_ms: i64,
) -> ProcessOutcome {
    let action_id = callback.data.strip_prefix("tg:").unwrap_or("").to_string();
    let consumed = if action_id.is_empty() {
        None
    } else {
        consume_action(store, &action_id, callback.message_id, now_ms)
    };
    match consumed {
        None => {
            reply(
                store,
                request.id,
                crate::config::BUTTON_EXPIRED_TEXT,
                config,
                now_ms,
            );
            complete(store, request.id);
            ProcessOutcome::CallbackRefused
        }
        Some(action) => {
            match bridge.decide(&action) {
                Ok(text) => {
                    reply(store, request.id, &text, config, now_ms);
                }
                Err(text) => {
                    reply(store, request.id, &text, config, now_ms);
                }
            }
            complete(store, request.id);
            ProcessOutcome::Callback(action.kind)
        }
    }
}

fn handle_message<S: GatewayStore>(
    store: &mut S,
    bridge: &dyn AgentBridge,
    request: &Request,
    config: &TelegramConfig,
    now_ms: i64,
) -> ProcessOutcome {
    let (command, args) = split_command(&request.text);
    let word = command.clone();
    let answer = |store: &mut S, text: &str| {
        reply(store, request.id, text, config, now_ms);
        complete(store, request.id);
        ProcessOutcome::Command(word.clone())
    };
    match command.as_str() {
        "/start" | "/help" => answer(store, &config.help_text.clone()),
        "/status" => answer(store, &bridge.status_text()),
        "/projects" | "/chats" | "/model" => {
            let kind = command.trim_start_matches('/');
            match bridge.menu_text(kind) {
                Some(text) => answer(store, &text),
                None => answer(
                    store,
                    "That choice is made in the app for now. Your current selection stays as it is.",
                ),
            }
        }
        "/new" => {
            let text = bridge.new_chat();
            answer(store, &text)
        }
        "/mode" => {
            let mode = args.to_uppercase();
            if mode == "ACT" || mode == "PLAN" {
                update_request(store, request.id, move |mut row| {
                    row.mode = mode.clone();
                    row
                });
                answer(store, "Mode set. It applies to the next request.")
            } else {
                answer(store, "Choose ACT or PLAN: send /mode ACT or /mode PLAN.")
            }
        }
        "/stop" => {
            let text = bridge.stop_current();
            answer(store, &text)
        }
        "/retry" | "/resume" => {
            let target = store.record().requests.into_iter().rfind(|r| r.retryable());
            match target {
                Some(row) => {
                    update_request(store, row.id, |mut r| {
                        r.status = RequestStatus::Queued;
                        r.resume = true;
                        r.error = None;
                        r
                    });
                    complete(store, request.id);
                    ProcessOutcome::Queued(row.id)
                }
                None => answer(store, "There is no saved request to retry."),
            }
        }
        "/pause" => {
            reply(store, request.id, "Pausing Telegram.", config, now_ms);
            complete(store, request.id);
            ProcessOutcome::Pause(request.id)
        }
        "/pair" => answer(store, "This chat is already paired."),
        "/ask" => {
            if args.is_empty() {
                answer(
                    store,
                    "Send /ask with the words to ask, or just send a plain message.",
                )
            } else {
                update_request(store, request.id, |mut row| {
                    row.status = RequestStatus::Queued;
                    row.text = args.clone();
                    row
                });
                ProcessOutcome::Queued(request.id)
            }
        }
        "/answer" => {
            if args.is_empty() {
                answer(store, "Send /answer with the answer words.")
            } else {
                update_request(store, request.id, |mut row| {
                    row.status = RequestStatus::Queued;
                    row.text = args.clone();
                    row
                });
                ProcessOutcome::Queued(request.id)
            }
        }
        _ if command.starts_with('/') => answer(store, crate::config::UNKNOWN_COMMAND_TEXT),
        _ => {
            update_request(store, request.id, |mut row| {
                row.status = RequestStatus::Queued;
                row
            });
            ProcessOutcome::Queued(request.id)
        }
    }
}

/// Run the agent on the oldest queued request, once. The
/// final text is chunked into deliveries and the request
/// completes in the same step the chunks are enqueued,
/// the original's one change commit shape.
pub fn work_next<S: GatewayStore>(
    store: &mut S,
    bridge: &dyn AgentBridge,
    config: &TelegramConfig,
    now_ms: i64,
) -> Option<i64> {
    let request = store
        .record()
        .requests
        .into_iter()
        .find(|r| r.status == RequestStatus::Queued)?;
    let id = request.id;
    update_request(store, id, |mut row| {
        row.status = RequestStatus::Running;
        row.attempt += 1;
        row
    });
    if let Some(decision) = bridge.pending_decision(&request) {
        publish_decision(store, &request, &decision, config, now_ms);
        update_request(store, id, |mut row| {
            row.status = RequestStatus::Queued;
            row
        });
        return Some(id);
    }
    match bridge.start_prompt(&request) {
        Ok(text) => {
            complete_request(store, id, &text, config, now_ms);
        }
        Err(error) => {
            let text = crate::format::agent_error(&error);
            reply(store, id, &text, config, now_ms);
            fail(store, id, &error);
        }
    }
    Some(id)
}

/// Complete one queued or running request with the
/// agent's final text: the text is chunked into deliveries
/// and the request completes in the same step, the
/// original's one change commit shape. The shell's agent
/// seam calls this when a run it took from the queue
/// finishes, so a prompt queued by Telegram is answered
/// through exactly the path work_next uses.
pub fn complete_request<S: GatewayStore>(
    store: &mut S,
    id: i64,
    text: &str,
    config: &TelegramConfig,
    now_ms: i64,
) {
    let safe = crate::format::agent_error(text);
    for (index, chunk) in crate::format::chunks(&safe, config.chunk_chars as usize)
        .into_iter()
        .enumerate()
    {
        let mut delivery = Delivery::new(&format!("final-{id}-{index}"), &chunk, 1);
        delivery.request_id = Some(id);
        enqueue(store, delivery, Vec::new(), config, now_ms);
    }
    complete(store, id);
}

/// Fail one request with a plain error reply delivery.
pub fn fail_request<S: GatewayStore>(
    store: &mut S,
    id: i64,
    error: &str,
    config: &TelegramConfig,
    now_ms: i64,
) {
    let text = crate::format::agent_error(error);
    reply(store, id, &text, config, now_ms);
    fail(store, id, error);
}

/// Publish one pending decision as a button delivery.
/// Buttons only answer the decision that already exists:
/// approve once or deny for an approval, and the listed
/// options for a question. The action carries the
/// decision fingerprint, so a button minted for one prompt
/// cannot answer another.
pub fn publish_decision<S: GatewayStore>(
    store: &mut S,
    request: &Request,
    decision: &Decision,
    config: &TelegramConfig,
    now_ms: i64,
) {
    let expires = now_ms + config.action_expiry_ms;
    let make = |kind: &str, value: &str| Action {
        id: format!("{}-{}-{}", request.id, kind, value),
        kind: kind.to_string(),
        value: value.to_string(),
        extra: decision.fingerprint.clone(),
        session_id: decision.session_id.clone(),
        message_id: None,
        expires_at: expires,
        consumed: false,
    };
    let (actions, buttons): (Vec<Action>, Vec<Vec<crate::store::StoredButton>>) =
        if decision.kind == "question" {
            let options: Vec<String> = decision
                .options
                .iter()
                .take(config.menu_page_size as usize)
                .cloned()
                .collect();
            let actions: Vec<Action> = options
                .iter()
                .map(|option| make("answer", option))
                .collect();
            let buttons = actions
                .iter()
                .zip(options.iter())
                .map(|(action, option)| {
                    vec![crate::store::StoredButton {
                        text: option.clone(),
                        action_id: action.id.clone(),
                    }]
                })
                .collect();
            (actions, buttons)
        } else {
            let approve = make("decision", "approve");
            let deny = make("decision", "deny");
            let buttons = vec![vec![
                crate::store::StoredButton {
                    text: "Approve once".to_string(),
                    action_id: approve.id.clone(),
                },
                crate::store::StoredButton {
                    text: "Deny".to_string(),
                    action_id: deny.id.clone(),
                },
            ]];
            (vec![approve, deny], buttons)
        };
    let mut delivery = Delivery::new(
        &format!("decision-{}-{}", request.id, decision.fingerprint),
        &decision.text,
        2,
    );
    delivery.request_id = Some(request.id);
    delivery.buttons = buttons;
    enqueue(store, delivery, actions, config, now_ms);
}

/// Deliver the highest priority due delivery, once.
/// Returns true when one was attempted. The shell waits
/// the configured delivery pause between calls.
pub fn deliver_next<S: GatewayStore>(
    api: &dyn BotApi,
    store: &mut S,
    owner_chat_id: i64,
    config: &TelegramConfig,
    now_ms: i64,
) -> bool {
    let _ = config;
    let Some(delivery) = store
        .record()
        .deliveries
        .into_iter()
        .filter(|d| d.status == crate::store::DeliveryStatus::Pending && d.retry_at <= now_ms)
        .max_by_key(|d| d.priority)
    else {
        return false;
    };
    let key = delivery.key.clone();
    update_delivery(store, &key, |mut row| {
        row.status = crate::store::DeliveryStatus::Sending;
        row.attempts += 1;
        row
    });
    let buttons: Vec<Vec<Button>> = delivery
        .buttons
        .iter()
        .map(|row| {
            row.iter()
                .map(|b| Button {
                    text: b.text.clone(),
                    data: format!("tg:{}", b.action_id),
                })
                .collect()
        })
        .collect();
    let result = if buttons.iter().all(|row| row.is_empty()) {
        api.send_message(owner_chat_id, &delivery.text).map(|_| 0)
    } else {
        api.publish(owner_chat_id, &delivery.text, &buttons)
    };
    match result {
        Ok(message_id) => {
            delivered(store, &key, message_id);
        }
        Err(error) => {
            let uncertain = error.delivery_uncertain;
            update_delivery(store, &key, move |mut row| {
                row.status = if uncertain {
                    crate::store::DeliveryStatus::Uncertain
                } else {
                    crate::store::DeliveryStatus::Failed
                };
                row.error = Some(error.problem.hint().to_string());
                row
            });
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{Account, Update};
    use crate::store::{ingest, MemoryStore};
    use std::cell::RefCell;

    struct FakeBridge {
        started: RefCell<Vec<String>>,
    }

    impl AgentBridge for FakeBridge {
        fn status_text(&self) -> String {
            "Status: one project, model fake, no task running.".to_string()
        }
        fn start_prompt(&self, request: &Request) -> Result<String, String> {
            self.started.borrow_mut().push(request.text.clone());
            Ok(format!("Answer to: {}", request.text))
        }
        fn stop_current(&self) -> String {
            "Stopped.".to_string()
        }
        fn new_chat(&self) -> String {
            "New chat started.".to_string()
        }
        fn decide(&self, action: &Action) -> Result<String, String> {
            Ok(format!("Decision {} recorded.", action.value))
        }
    }

    struct FakeApi {
        sent: RefCell<Vec<String>>,
        updates: Vec<Update>,
    }

    impl BotApi for FakeApi {
        fn get_me(&self) -> Result<crate::client::BotIdentity, BotError> {
            Ok(crate::client::BotIdentity {
                id: 99,
                username: "alpha_bot".to_string(),
            })
        }
        fn get_updates(&self, _offset: i64) -> Result<Vec<Update>, BotError> {
            Ok(self.updates.clone())
        }
        fn send_message(&self, _chat_id: i64, text: &str) -> Result<(), BotError> {
            self.sent.borrow_mut().push(text.to_string());
            Ok(())
        }
        fn publish(
            &self,
            chat_id: i64,
            text: &str,
            _buttons: &[Vec<Button>],
        ) -> Result<i64, BotError> {
            self.send_message(chat_id, text)?;
            Ok(77)
        }
    }

    fn update(id: i64, user: i64, text: &str) -> Update {
        Update {
            id,
            account: Some(Account {
                user_id: user,
                chat_id: user,
                name: "Owner".to_string(),
            }),
            text: Some(text.to_string()),
            sent_at_seconds: None,
            message_id: Some(1),
            callback: None,
        }
    }

    #[test]
    fn allowlisted_plain_message_reaches_the_agent_path() {
        let config = TelegramConfig::default();
        let bridge = FakeBridge {
            started: RefCell::new(Vec::new()),
        };
        let mut store = MemoryStore::default();
        ingest(&mut store, &[update(1, 42, "do the thing")], 42, 0, &config);
        assert_eq!(
            process_next(&mut store, &bridge, &config, 0),
            ProcessOutcome::Queued(1)
        );
        assert_eq!(work_next(&mut store, &bridge, &config, 0), Some(1));
        assert_eq!(bridge.started.borrow().len(), 1);
        let record = store.record();
        assert_eq!(record.requests[0].status, RequestStatus::Completed);
        assert!(record
            .deliveries
            .iter()
            .any(|d| d.text.contains("Answer to: do the thing")));
    }

    #[test]
    fn help_command_answers_without_the_agent() {
        let config = TelegramConfig::default();
        let bridge = FakeBridge {
            started: RefCell::new(Vec::new()),
        };
        let mut store = MemoryStore::default();
        ingest(&mut store, &[update(2, 42, "/help")], 42, 0, &config);
        match process_next(&mut store, &bridge, &config, 0) {
            ProcessOutcome::Command(word) => assert_eq!(word, "/help"),
            other => panic!("unexpected {other:?}"),
        }
        assert!(bridge.started.borrow().is_empty());
        assert!(store
            .record()
            .deliveries
            .iter()
            .any(|d| d.text.contains("Telegram controls")));
    }

    #[test]
    fn poll_once_pulls_and_ingests() {
        let config = TelegramConfig::default();
        let api = FakeApi {
            sent: RefCell::new(Vec::new()),
            updates: vec![update(9, 42, "hello"), update(10, 7, "intruder")],
        };
        let mut store = MemoryStore::default();
        let outcome = poll_once(&api, &mut store, 42, &config, 0).unwrap();
        assert_eq!(outcome.stored, 1);
        assert_eq!(outcome.refused, 1);
        assert_eq!(store.record().requests.len(), 1);
    }

    #[test]
    fn delivery_sends_and_marks_sent() {
        let config = TelegramConfig::default();
        let bridge = FakeBridge {
            started: RefCell::new(Vec::new()),
        };
        let mut store = MemoryStore::default();
        ingest(&mut store, &[update(3, 42, "/status")], 42, 0, &config);
        process_next(&mut store, &bridge, &config, 0);
        let api = FakeApi {
            sent: RefCell::new(Vec::new()),
            updates: Vec::new(),
        };
        assert!(deliver_next(&api, &mut store, 42, &config, 0));
        assert_eq!(api.sent.borrow().len(), 1);
        assert_eq!(
            store.record().deliveries[0].status,
            crate::store::DeliveryStatus::Sent
        );
    }

    #[test]
    fn menu_page_caps_and_marks_more() {
        let labels: Vec<String> = (0..15).map(|i| format!("item {i}")).collect();
        let (shown, more) = menu_page(&labels, 12);
        assert_eq!(shown.len(), 12);
        assert!(more);
    }
}

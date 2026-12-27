//! Module 32-telegram: Telegram remote control (parity
//! item KG27).
//!
//! Pairs a private Telegram bot with one account so the
//! agent, its chats, and its tool approvals can be driven
//! from a phone chat while the app runs. The shape is the
//! original's: a single owner whose private chat (chat id
//! equal to user id, equal to the paired owner) is the
//! whole allowlist; a message from any other chat does
//! nothing and says nothing.
//!
//! The bot token is a secret: it lives in the shell's
//! KeyVault as one encrypted connection record, is handed
//! in one call at a time, and never appears in a log, a
//! diag line, a telemetry pulse, the gateway store, a
//! settings document, or a backup. Errors name problem
//! words only, never URLs or tokens.
//!
//! Remote commands ride the same approvals ladder as
//! local ones: the bridge starts runs through the ordinary
//! run system, and Telegram can only answer a decision a
//! run already raised. A remote sender never gains a rung.
//! The Bot API surface here is text, buttons, and
//! callbacks only: no shell, no files, no uploads.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: diag lines and Beacon pulse events carry event
//! names and counts only (see diag.rs). The wiring lives
//! in app-core's telegram_jni, against the landed
//! pa-config settings, and the shell's Telegram screen.

pub mod client;
pub mod config;
pub mod diag;
pub mod format;
pub mod gateway;
pub mod setup;
pub mod store;
pub mod token;

pub use client::{
    Account, BotApi, BotError, BotIdentity, Button, Callback, HttpBotClient, Problem, Update,
};
pub use config::{backoff_seconds, TelegramConfig};
pub use gateway::{
    deliver_next, poll_once, process_next, publish_decision, work_next, AgentBridge, Decision,
    ProcessOutcome,
};
pub use setup::{begin_pairing, confirm_pairing, connect, Connection, Pairing, SetupState};
pub use store::{FileStore, GatewayStore, MemoryStore, Record, Request, RequestStatus};
pub use token::{redact, valid_token};

//! Module 16-cloud-brain: Optional OpenAI-compatible cloud
//! client. Off by default; the local model is the default
//! brain. Keys stay in the Android Keystore via the shim.
//!
//! Phase 1 provider core: the pure-Rust half of talking to a
//! cloud door. The network calls themselves live in the Java
//! shell (it owns the keystore and the HTTP stack); this
//! crate owns everything that can be decided without a
//! socket:
//!
//! - `presets`: the shipped provider preset catalog, as data.
//! - `request`: building a streaming chat completions body.
//! - `sse`: incremental parsing of the streamed reply.
//! - `stream`: one reply session, SSE plus think filtering.
//! - `errors`: classifying an HTTP failure in plain words.
//! - `redact`: scrubbing secrets out of text.
//! - `urlrule`: which base URLs a door may use at all.
//! - `models`: reading a door's `/models` answer.
//! - `catalog`: the models.dev catalog of real windows,
//!   prices, and flags for the whole shelf, plus the
//!   snapshot of it bundled with the crate.
//!
//! Provider timeouts and limits are named settings in
//! pa-config (`provider_*`), never literals here. The app
//! core reaches this crate through the `Core` JNI exports in
//! app-core's `provider_jni`.

mod catalog;
mod catalog_parse;
mod errors;
mod models;
mod presets;
mod redact;
mod request;
mod sse;
mod stream;
mod urlrule;

pub use catalog::{models_dev_provider_id, Catalog, CatalogHit, ModelFacts};
pub use errors::{classify, Classified, ErrorClass};
pub use models::parse_models;
pub use presets::{by_id, presets, KeyPolicy, Preset, PRESETS};
pub use redact::{redact, MASK};
pub use request::{
    build_body, build_body_from_json, build_body_with_tools, ChatMessage, ToolCallOut,
};
pub use sse::{ChunkFact, SseParser, ToolCallDelta, Usage};
pub use stream::{StreamSession, ToolCall};
pub use urlrule::{check, UrlCheck};

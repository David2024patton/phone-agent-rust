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
//! - `wire`: the three request wires a door can speak, and
//!   the pin names and tokens that name them.
//! - `request_anthropic` / `request_responses`: building
//!   the same conversation in the other two wires' shapes.
//! - `sse`: incremental parsing of the streamed reply.
//! - `sse_anthropic` / `sse_responses`: the same parsing
//!   for the other two wires, emitting the same facts.
//! - `stream`: one reply session, SSE plus think filtering.
//! - `harness_pool`: the pooled free provider behind the
//!   harness preset (NG9): pool rules, sanitize and gate,
//!   and the wire probe plan.
//! - `kilo_catalog`: the Kilo free model list filter that
//!   feeds the pool.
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
mod harness_pool;
mod kilo_catalog;
mod models;
mod presets;
mod redact;
mod request;
mod request_anthropic;
mod request_responses;
mod sse;
mod sse_anthropic;
mod sse_responses;
mod stream;
mod urlrule;
mod wire;

pub use catalog::{models_dev_provider_id, Catalog, CatalogHit, ModelFacts};
pub use errors::{classify, Classified, ErrorClass};
pub use harness_pool::{
    effective_key, effective_pool, fallback_pool, is_opencode_branded, is_pooled, pool_from_json,
    pool_to_json, probe_accepts, probe_plan, route_for, route_rule, sanitize_model, wire_path,
    zen_base_for_wire, zen_gate, HarnessConfig, PoolEntry, ProbeStep, Route, ANONYMOUS_REFERER,
    ANONYMOUS_TITLE, HARNESS_PRESET_ID, KEYLESS_SENTINEL, KILO_NOTE, POLLINATIONS_MODEL,
    POLLINATIONS_NOTE, USER_AGENT,
};
pub use kilo_catalog::filter_kilo_free_models;
pub use models::parse_models;
pub use presets::{by_id, presets, KeyPolicy, Preset, PRESETS};
pub use redact::{redact, MASK};
pub use request::{
    build_body, build_body_from_json, build_body_with_tools, parse_messages_from_json, ChatMessage,
    ToolCallOut,
};
pub use request_anthropic::{build_body_anthropic, ANTHROPIC_DEFAULT_MAX_TOKENS};
pub use request_responses::build_body_responses;
pub use sse::{ChunkFact, SseParser, ToolCallDelta, Usage};
pub use sse_anthropic::AnthropicSseParser;
pub use sse_responses::ResponsesSseParser;
pub use stream::{build_wire_body_from_json, StreamSession, ToolCall};
pub use urlrule::{check, UrlCheck};
pub use wire::Wire;

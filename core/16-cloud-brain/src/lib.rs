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
//! - `provider_order`: the one persisted Providers list order
//!   (U4), the ProviderListPreferences port: decode, encode,
//!   apply, and one-step move over provider ids.
//! - `request`: building a streaming chat completions body.
//! - `wire`: the four request wires a door can speak, and
//!   the pin names and tokens that name them.
//! - `request_anthropic` / `request_responses` /
//!   `request_gemini`: building the same conversation in
//!   the other three wires' shapes.
//! - `sse`: incremental parsing of the streamed reply.
//! - `sse_anthropic` / `sse_responses` / `sse_gemini`:
//!   the same parsing for the other three wires, emitting
//!   the same facts.
//! - `stream`: one reply session, SSE plus think filtering.
//! - `stall`: the stream stall guard (KG18): fires only
//!   when no bytes have arrived for the whole named
//!   window, never on a slow but living stream.
//! - `harness_pool`: the pooled free provider behind the
//!   harness preset (NG9): pool rules, sanitize and gate,
//!   and the wire probe plan.
//! - `harness_card`: the built-in provider card decision
//!   (U7): the card's counts, serving, and active facts
//!   computed from the real pool, never display constants.
//! - `kilo_catalog`: the Kilo free model list filter that
//!   feeds the pool.
//! - `errors`: classifying an HTTP failure in plain words.
//! - `redact`: scrubbing secrets out of text.
//! - `urlrule`: which base URLs a door may use at all.
//! - `models`: reading a door's `/models` answer.
//! - `prices` / `prices_table`: the ModelPrices port
//!   (NG15 part 2): catalog prices first, the static rate
//!   table second, name heuristics third, local models
//!   priced zero, with the DeepSeek off-peak halving.
//! - `provider_headers` / `provider_proxy`: custom
//!   provider headers and the per-provider proxy (KG9),
//!   the original's one policy for the editor, the
//!   KeyVault storage, and every transport; secret values
//!   never render, log, or pulse.
//! - `placement`: the Phase 14 step 4 placement gate: the
//!   one decision for whether a job may offload to the
//!   user's home computer, made from request metadata only
//!   (class names, sizes, Pro id, manual choice), never a
//!   payload, enforcing the never-offload list first.
//! - `catalog`: the models.dev catalog of real windows,
//!   prices, and flags for the whole shelf, plus the
//!   snapshot of it bundled with the crate.
//! - `server_provider` / `server_shelf`: the Phase 14
//!   step 1 server provider: the user's home computer as
//!   an OpenAI-style API door, shaped from the named
//!   `server_provider_*` settings into the preset catalog,
//!   with its known models sized on a shelf that feeds the
//!   one catalog surface.
//! - `thinking` / `thinking_spec_table` / `thinking_specs`:
//!   the NG10 thinking ladder: the eight stored levels,
//!   the family data tables, and the per-model spec and
//!   resolution engine the picker and every transport
//!   share.
//! - `reasoning_defaults`: the native request fields one
//!   resolution puts on the chat and router roads, and
//!   the inherited CEL expressions that generate the
//!   same fields for a custom vocabulary (R5).
//! - `custom_reasoning` / `reasoning_store`: the custom
//!   reasoning vocabularies (NG10 R5): the config type,
//!   its routed-identity keying, validation, resolution,
//!   and the request-time mapping application, plus the
//!   global store the configs live in.
//!
//! Provider timeouts and limits are named settings in
//! pa-config (`provider_*`), never literals here. The app
//! core reaches this crate through the `Core` JNI exports in
//! app-core's `provider_jni`.

mod catalog;
mod catalog_parse;
mod custom_reasoning;
mod errors;
mod free_limit;
mod harness_card;
mod harness_pool;
mod kilo_catalog;
mod models;
mod placement;
mod presets;
mod prices;
mod prices_table;
mod provider_headers;
mod provider_order;
mod provider_proxy;
mod reasoning_defaults;
mod reasoning_store;
mod redact;
mod request;
mod request_anthropic;
mod request_gemini;
mod request_responses;
mod retry_after;
mod server_provider;
mod server_shelf;
mod sse;
mod sse_anthropic;
mod sse_gemini;
mod sse_responses;
pub mod stall;
mod stream;
mod thinking;
mod thinking_spec_table;
mod thinking_specs;
mod urlrule;
mod wire;

pub use catalog::{models_dev_provider_id, Catalog, CatalogHit, ModelFacts, ReasoningFacts};
pub use custom_reasoning::{
    config_key, default_levels, effective_expression, mapping_patch, merge_mapping_patch,
    normalized, resolve_custom, type_name, validate_config, CustomReasoningConfig, CustomSettings,
    LEVEL_HELP,
};
pub use errors::{classify, Classified, ErrorClass};
pub use free_limit::{
    normalize as normalize_free_limit, FreeLimit, FreeLimitKind, QUOTA_CODE, RATE_CODE,
};
pub use harness_card::{card_status, CardStatus};
pub use harness_pool::{
    effective_key, effective_pool, fallback_pool, is_opencode_branded, is_pooled, pool_from_json,
    pool_to_json, probe_accepts, probe_plan, route_for, route_rule, sanitize_model, wire_path,
    zen_base_for_wire, zen_gate, HarnessConfig, PoolEntry, ProbeStep, Route, ANONYMOUS_TITLE,
    HARNESS_PRESET_ID, KEYLESS_SENTINEL, KILO_NOTE, POLLINATIONS_MODEL, POLLINATIONS_NOTE,
    USER_AGENT,
};
pub use kilo_catalog::filter_kilo_free_models;
pub use models::{parse_models, parse_reported_models, ReportedModel};
pub use placement::{
    decide as placement_decide, ManualChoice, PlacementDecision, PlacementGate, PlacementPolicy,
    PlacementReason, PlacementRequest, PolicyGate,
    TELEMETRY_EVENT_DECIDED as PLACEMENT_TELEMETRY_EVENT,
};
pub use presets::{by_id, presets, KeyPolicy, Preset, PRESETS};
pub use prices::{
    cost_for, deepseek_off_peak, estimate, estimate_at, estimate_split, estimate_with,
    is_local_model, Cost, PriceRoad, LOCAL_MODEL_PREFIX,
};
pub use provider_headers::{
    any_enabled as headers_any_enabled, editable as headers_editable, headers_error,
    headers_from_json, headers_to_json, normalized as headers_normalized, ProviderHeader,
};
pub use provider_order::{
    apply_order, config_json as provider_order_config_json, decode_order, encode_order, move_order,
    OrderDiag,
};
pub use provider_proxy::{
    proxy_from_json, proxy_to_json, selected as proxy_selected,
    selected_checked as proxy_selected_checked, ProviderProxy, ProviderProxyMode,
    ProviderProxyType,
};
pub use reasoning_defaults::{inherited_expression, native_patch};
pub use reasoning_store::ReasoningConfigStore;
pub use redact::{redact, MASK};
pub use request::{
    build_body, build_body_from_json, build_body_with_tools, merge_patch, parse_messages_from_json,
    ChatMessage, ToolCallOut,
};
pub use request_anthropic::{build_body_anthropic, ANTHROPIC_DEFAULT_MAX_TOKENS};
pub use request_gemini::build_gemini_body;
pub use request_responses::build_body_responses;
pub use retry_after::{body_retry_after_seconds, header_retry_after_seconds};
pub use server_provider::{
    shape as shape_server_provider, ServerConfig, ServerPreset, ServerShape, DEFAULT_LABEL,
    SERVER_PRESET_ID, TELEMETRY_EVENT_SHAPED,
};
pub use server_shelf::{facts_for as server_shelf_facts, hits as server_shelf_hits, shelf};
pub use sse::{ChunkFact, SseParser, ToolCallDelta, Usage};
pub use sse_anthropic::AnthropicSseParser;
pub use sse_gemini::GeminiSseParser;
pub use sse_responses::ResponsesSseParser;
pub use stall::{
    describe_stall, describe_stall_for_status, format_stall, is_stall_failure, stalled_message,
    Stall, StallGuard, StallWindows, NO_STALL_LIMIT_MS, STALL_NEVER_SECONDS,
};
pub use stream::{build_wire_body_from_json, StreamSession, ToolCall};
pub use thinking::ThinkingLevel;
pub use thinking_spec_table::provider_key_for_url;
pub use thinking_specs::{
    custom_label, custom_native, custom_wire, for_provider, resolve, router_reasoning,
    uses_router_reasoning, DevEntry, LiveEntry, ProviderKind, ResolvedThinking, RouterReasoning,
    Spec, Style, ThinkingQuery, ThinkingSettings,
};
pub use urlrule::{check, UrlCheck};
pub use wire::Wire;

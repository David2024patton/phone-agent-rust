//! The harness pool (NG9): one preset, many free doors.
//!
//! The `harness` preset is a pool, not a single endpoint.
//! Behind it, free models ride one of two routes: the
//! Kilo gateway (most models) or Pollinations (the one
//! model that lives there). This module owns the pool's
//! pure decisions, with no socket in sight:
//!
//! - The pool itself: which model ids are pooled, in
//!   what order, on which route, with which plain rate
//!   note. The pool comes from the cached Kilo free list
//!   when its source tag still matches the settings tag,
//!   and from a two-entry fallback otherwise.
//! - Sanitizing a saved model choice against the pool
//!   and the user's own custom ids (NG11), and the gate
//!   that refuses a model the pool no longer carries.
//! - The wire probe plan: the three request shapes tried
//!   against the OpenCode Zen door to learn which wire a
//!   model answers, and the rule for reading a probe
//!   reply. Zen answers on all three wires from one base
//!   URL, with the Anthropic door living one segment up.
//! - Small shared facts: the preset id, the keyless
//!   sentinel the shell stores when a door needs no key,
//!   the user agent, and the anonymous-attribution
//!   headers the free doors ask for.
//!
//! Every tunable value arrives through [`HarnessConfig`],
//! built from the `harness_*` settings in pa-config;
//! nothing is a literal here beyond the pool's own shape
//! constants (route names, the Pollinations model id, and
//! the rate notes, which are data about the doors).

use crate::wire::Wire;

/// The preset id of the pooled door, matching the
/// `harness` entry in the preset catalog.
pub const HARNESS_PRESET_ID: &str = "harness";

/// The value the shell stores in place of an API key when
/// a door needs none. It is a marker, never a credential:
/// it must never be sent as a key, and
/// [`effective_key`] treats it as "no key".
pub const KEYLESS_SENTINEL: &str = "harness-keyless";

/// The user agent the shell sends on harness requests.
pub const USER_AGENT: &str = "Alpha83";

/// The one pooled model that rides the Pollinations
/// route; every other pooled model rides Kilo.
pub const POLLINATIONS_MODEL: &str = "openai-fast";

/// The plain rate note carried by Kilo-routed pool
/// entries.
pub const KILO_NOTE: &str = "Kilo \u{b7} ~200 req/hour per IP";

/// The plain rate note carried by the Pollinations pool
/// entry.
pub const POLLINATIONS_NOTE: &str = "Pollinations \u{b7} ~4 req/min per IP";

/// The title sent alongside the anonymous referer on
/// anonymous free-door requests. The referer itself is
/// not a constant: it is the `harness_anonymous_referer`
/// named setting, carried on [`HarnessConfig`].
pub const ANONYMOUS_TITLE: &str = "Alpha83";

/// The harness pool's tunables, read from the
/// `harness_*` settings. Built by the app core from
/// settings and handed in, so this crate's rules can be
/// tested without a settings file.
#[derive(Debug, Clone, PartialEq)]
pub struct HarnessConfig {
    /// The pool is on at all (the `harness_enabled` switch).
    pub enabled: bool,
    /// Base URL of the OpenCode Zen door the probe walks.
    pub zen_base_url: String,
    /// Base URL of the Kilo gateway door.
    pub kilo_base_url: String,
    /// Base URL of the Pollinations door.
    pub pollinations_base_url: String,
    /// The model preselected for the preset, and the
    /// first sanitize fallback.
    pub default_model: String,
    /// Source tag a cached Kilo free list must carry to
    /// count as the pool.
    pub catalog_source_tag: String,
    /// The wire probe is on (the `harness_probe_enabled`
    /// switch).
    pub probe_enabled: bool,
    /// HTTP connect timeout for one probe request, in
    /// milliseconds.
    pub probe_connect_timeout_ms: u64,
    /// HTTP write timeout for one probe request, in
    /// milliseconds.
    pub probe_write_timeout_ms: u64,
    /// HTTP read timeout for one probe request, in
    /// milliseconds.
    pub probe_read_timeout_ms: u64,
    /// Token cap on a probe reply.
    pub probe_max_tokens: u32,
    /// The referer sent on anonymous free-door requests,
    /// so the doors can attribute the traffic to the
    /// project (the `harness_anonymous_referer` setting).
    pub anonymous_referer: String,
}

impl HarnessConfig {
    /// Build the config from the app settings, field for
    /// field from the `harness_*` entries.
    pub fn from_settings(settings: &pa_config::Settings) -> Self {
        Self {
            enabled: settings.harness_enabled,
            zen_base_url: settings.harness_zen_base_url.clone(),
            kilo_base_url: settings.harness_kilo_base_url.clone(),
            pollinations_base_url: settings.harness_pollinations_base_url.clone(),
            default_model: settings.harness_default_model.clone(),
            catalog_source_tag: settings.harness_catalog_source_tag.clone(),
            probe_enabled: settings.harness_probe_enabled,
            probe_connect_timeout_ms: settings.harness_probe_connect_timeout_ms,
            probe_write_timeout_ms: settings.harness_probe_write_timeout_ms,
            probe_read_timeout_ms: settings.harness_probe_read_timeout_ms,
            probe_max_tokens: settings.harness_probe_max_tokens,
            anonymous_referer: settings.harness_anonymous_referer.clone(),
        }
    }
}

/// Which door a pooled model rides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The Kilo gateway.
    Kilo,
    /// The Pollinations door.
    Pollinations,
}

impl Route {
    /// The word the pool JSON and the JNI seam use.
    pub fn as_str(&self) -> &'static str {
        match self {
            Route::Kilo => "kilo",
            Route::Pollinations => "pollinations",
        }
    }

    /// Read a route word back; anything that is not
    /// "pollinations" is the Kilo route, the pool's
    /// default road. This is deliberately not the
    /// `FromStr` trait: reading a route never fails, it
    /// falls through, which the trait's `Result` shape
    /// would misstate.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Route {
        match s {
            "pollinations" => Route::Pollinations,
            _ => Route::Kilo,
        }
    }
}

/// One pooled model: its id, the route it rides, and the
/// plain rate note the shell shows beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolEntry {
    /// The model id.
    pub id: String,
    /// The door this model rides.
    pub route: Route,
    /// The plain rate note for that door.
    pub note: String,
}

impl PoolEntry {
    /// This entry as one pool JSON object:
    /// `{"id":..,"route":..,"note":..}`.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "route": self.route.as_str(),
            "note": self.note,
        })
    }

    /// Read one pool JSON object back, or `None` when it
    /// carries no string id. A missing route word reads
    /// as the route the rule gives the id, an unknown
    /// word as the Kilo route, and a missing note as that
    /// route's standard note.
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        let id = v.get("id")?.as_str()?.to_owned();
        let route = v
            .get("route")
            .and_then(|r| r.as_str())
            .map(Route::from_str)
            .unwrap_or_else(|| route_rule(&id));
        let note = v
            .get("note")
            .and_then(|n| n.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| note_rule(&id).to_owned());
        Some(Self { id, route, note })
    }
}

/// The whole pool as a JSON array string, the shape the
/// JNI seam hands the shell.
pub fn pool_to_json(pool: &[PoolEntry]) -> String {
    let entries: Vec<serde_json::Value> = pool.iter().map(PoolEntry::to_json).collect();
    serde_json::json!(entries).to_string()
}

/// Read a pool JSON array string back. Bad input (not
/// JSON, not an array, entries without an id) yields an
/// empty pool, never a panic; callers that need a pool
/// fall back through [`effective_pool`].
pub fn pool_from_json(text: &str) -> Vec<PoolEntry> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(rows) = v.as_array() else {
        return Vec::new();
    };
    rows.iter().filter_map(PoolEntry::from_json).collect()
}

/// The route rule: the Pollinations model rides
/// Pollinations, everything else rides Kilo.
pub fn route_rule(id: &str) -> Route {
    if id == POLLINATIONS_MODEL {
        Route::Pollinations
    } else {
        Route::Kilo
    }
}

/// The note rule: each route's standard rate note.
pub fn note_rule(id: &str) -> &'static str {
    match route_rule(id) {
        Route::Kilo => KILO_NOTE,
        Route::Pollinations => POLLINATIONS_NOTE,
    }
}

/// One pool entry built by the rules, for `id`.
fn entry_for(id: &str) -> PoolEntry {
    PoolEntry {
        id: id.to_owned(),
        route: route_rule(id),
        note: note_rule(id).to_owned(),
    }
}

/// The pool when there is no usable cached list: the
/// configured default model on Kilo, and the
/// Pollinations model on its own door, in that order.
pub fn fallback_pool(cfg: &HarnessConfig) -> Vec<PoolEntry> {
    vec![
        PoolEntry {
            id: cfg.default_model.clone(),
            route: Route::Kilo,
            note: KILO_NOTE.to_owned(),
        },
        PoolEntry {
            id: POLLINATIONS_MODEL.to_owned(),
            route: Route::Pollinations,
            note: POLLINATIONS_NOTE.to_owned(),
        },
    ]
}

/// The pool in force. When the stored source tag matches
/// the configured tag and the stored id list is
/// non-empty, the pool is those ids in order, deduped,
/// each routed by [`route_rule`], with the Pollinations
/// entry guaranteed present and last (a stored list from
/// Kilo never names it, so it is appended; if it appears
/// earlier it is moved). Anything else (a stale tag, an
/// empty list) is the fallback pool.
pub fn effective_pool(
    cfg: &HarnessConfig,
    stored_tag: &str,
    stored_ids: &[String],
) -> Vec<PoolEntry> {
    if stored_tag != cfg.catalog_source_tag || stored_ids.is_empty() {
        return fallback_pool(cfg);
    }
    let mut pool: Vec<PoolEntry> = Vec::new();
    for id in stored_ids {
        if pool.iter().any(|e| &e.id == id) {
            continue;
        }
        pool.push(entry_for(id));
    }
    match pool.iter().position(|e| e.route == Route::Pollinations) {
        Some(pos) if pos + 1 == pool.len() => {}
        Some(pos) => {
            let entry = pool.remove(pos);
            pool.push(entry);
        }
        None => pool.push(entry_for(POLLINATIONS_MODEL)),
    }
    pool
}

/// The route a model rides in this pool, or `None` when
/// the model is not pooled.
pub fn route_for(pool: &[PoolEntry], model_id: &str) -> Option<Route> {
    pool.iter().find(|e| e.id == model_id).map(|e| e.route)
}

/// True when the model is in this pool.
pub fn is_pooled(pool: &[PoolEntry], model_id: &str) -> bool {
    route_for(pool, model_id).is_some()
}

/// Pick the model a saved choice should become: the
/// saved id when it is still pooled or one of the user's
/// custom ids (NG11); otherwise the configured default
/// when that is pooled or custom; otherwise the first
/// pooled entry that does not ride Pollinations;
/// otherwise the Pollinations model itself (the pool
/// guarantees it is present, so this always lands).
pub fn sanitize_model(
    cfg: &HarnessConfig,
    pool: &[PoolEntry],
    custom_ids: &[String],
    saved: &str,
) -> String {
    let usable = |id: &str| is_pooled(pool, id) || custom_ids.iter().any(|c| c == id);
    if usable(saved) {
        return saved.to_owned();
    }
    if usable(&cfg.default_model) {
        return cfg.default_model.clone();
    }
    if let Some(entry) = pool.iter().find(|e| e.route != Route::Pollinations) {
        return entry.id.clone();
    }
    POLLINATIONS_MODEL.to_owned()
}

/// The Zen gate: a model may be sent to the Zen door
/// only when it is pooled or one of the user's custom
/// ids. The refusal names the model and says plainly
/// what to do, in the wording the shell shows as-is.
pub fn zen_gate(pool: &[PoolEntry], custom_ids: &[String], model_id: &str) -> Result<(), String> {
    if is_pooled(pool, model_id) || custom_ids.iter().any(|c| c == model_id) {
        return Ok(());
    }
    Err(format!(
        "{model_id} is no longer available in Harness. Refresh the model list and choose an available model."
    ))
}

/// One step of the wire probe: a wire, the URL to post
/// to, and the exact request body to post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeStep {
    /// The wire this step speaks.
    pub wire: Wire,
    /// The full URL for this step.
    pub url: String,
    /// The serialized request body.
    pub body: String,
}

/// The Zen base for one wire: the Anthropic door lives
/// one segment up from the `/v1` base the other wires
/// use, so a trailing `/v1` segment is stripped for it.
/// Other wires get the base unchanged. Trailing slashes
/// are trimmed either way.
pub fn zen_base_for_wire(zen_base: &str, wire: Wire) -> String {
    let trimmed = zen_base.trim_end_matches('/');
    match wire {
        Wire::AnthropicMessages => trimmed
            .strip_suffix("/v1")
            .unwrap_or(trimmed)
            .trim_end_matches('/')
            .to_owned(),
        _ => trimmed.to_owned(),
    }
}

/// The path under the wire's Zen base for one probe or
/// request: chat completions and responses hang off the
/// `/v1` base, and the Anthropic path carries its own
/// `v1` because its base had the segment stripped. The
/// Gemini wire has no Zen path: it is never probed (the
/// Q4 decision in the NG10 plan) and never rides the Zen
/// road, because its path names the model
/// (`models/{model}:streamGenerateContent`), which this
/// function cannot express. Its arm is the empty string,
/// so a hand-forged GEMINI pin fails at the door instead
/// of silently speaking a wrong wire; no code path in
/// the app can write such a pin.
pub fn wire_path(wire: Wire) -> &'static str {
    match wire {
        Wire::ChatCompletions => "chat/completions",
        Wire::AnthropicMessages => "v1/messages",
        Wire::OpenAiResponses => "responses",
        Wire::Gemini => "",
    }
}

/// Join a wire's base and path into the full URL.
fn wire_url(zen_base: &str, wire: Wire) -> String {
    format!("{}/{}", zen_base_for_wire(zen_base, wire), wire_path(wire))
}

/// The probe plan for one model: three steps, chat
/// first, then Anthropic, then responses, each asking
/// for the single word "ok" under the configured probe
/// token cap. An empty plan when the pool or the probe
/// switch is off: no probing happens at all then.
pub fn probe_plan(cfg: &HarnessConfig, model_id: &str) -> Vec<ProbeStep> {
    if !cfg.enabled || !cfg.probe_enabled {
        return Vec::new();
    }
    let prompt = "reply with the single word ok";
    vec![
        ProbeStep {
            wire: Wire::ChatCompletions,
            url: wire_url(&cfg.zen_base_url, Wire::ChatCompletions),
            body: serde_json::json!({
                "model": model_id,
                "messages": [{"role": "user", "content": prompt}],
                "max_tokens": cfg.probe_max_tokens,
                "stream": false,
            })
            .to_string(),
        },
        ProbeStep {
            wire: Wire::AnthropicMessages,
            url: wire_url(&cfg.zen_base_url, Wire::AnthropicMessages),
            body: serde_json::json!({
                "model": model_id,
                "max_tokens": cfg.probe_max_tokens,
                "messages": [{"role": "user", "content": prompt}],
            })
            .to_string(),
        },
        ProbeStep {
            wire: Wire::OpenAiResponses,
            url: wire_url(&cfg.zen_base_url, Wire::OpenAiResponses),
            body: serde_json::json!({
                "model": model_id,
                "input": prompt,
                "max_output_tokens": cfg.probe_max_tokens,
            })
            .to_string(),
        },
    ]
}

/// Read a probe reply: accepted when the status is 2xx
/// and the body is not an Anthropic-shaped error wearing
/// a success status (the Zen door is known to answer 200
/// with `{"type":"error","error":{...}}` for a model
/// that does not speak the wire). An Anthropic error
/// shape is the word `"error"` as a key together with a
/// top-level `"type":"error"` marker, with or without a
/// space after the colon.
pub fn probe_accepts(status: u16, body: &str) -> bool {
    if !(200..300).contains(&status) {
        return false;
    }
    let anthropic_error = (body.contains("\"type\":\"error\"")
        || body.contains("\"type\": \"error\""))
        && body.contains("\"error\"");
    !anthropic_error
}

/// True when a door is the OpenCode Zen door wearing any
/// of its names: the harness preset id, or "opencode"
/// appearing in the base URL or the display name (any
/// case). The shell uses this to offer the pooled
/// behavior only for the door it belongs to.
pub fn is_opencode_branded(preset_id: &str, base_url: &str, name: &str) -> bool {
    preset_id == HARNESS_PRESET_ID
        || base_url.to_lowercase().contains("opencode")
        || name.to_lowercase().contains("opencode")
}

/// The key a harness request actually uses: the door's
/// own key when it is a real key, else a borrowed key
/// (for example the Zen key on a Kilo-routed request)
/// when that is real. Empty strings and the keyless
/// sentinel both count as "no key", and when neither
/// side has a real key the answer is `None`, so the
/// request goes out with no key header at all.
pub fn effective_key(own: &str, borrowed: &str) -> Option<String> {
    for candidate in [own, borrowed] {
        if !candidate.is_empty() && candidate != KEYLESS_SENTINEL {
            return Some(candidate.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> HarnessConfig {
        HarnessConfig::from_settings(&pa_config::Settings::default())
    }

    fn ids(pool: &[PoolEntry]) -> Vec<&str> {
        pool.iter().map(|e| e.id.as_str()).collect()
    }

    #[test]
    fn config_reads_the_harness_settings() {
        let c = cfg();
        assert!(c.enabled);
        assert_eq!(c.zen_base_url, "https://opencode.ai/zen/v1");
        assert_eq!(c.kilo_base_url, "https://api.kilo.ai/api/gateway");
        assert_eq!(
            c.pollinations_base_url,
            "https://text.pollinations.ai/openai"
        );
        assert_eq!(c.default_model, "kilo-auto/free");
        assert_eq!(c.catalog_source_tag, "kilo-free-v1");
        assert!(c.probe_enabled);
        assert_eq!(c.probe_connect_timeout_ms, 30_000);
        assert_eq!(c.probe_write_timeout_ms, 60_000);
        assert_eq!(c.probe_read_timeout_ms, 90_000);
        assert_eq!(c.probe_max_tokens, 16);
        assert_eq!(c.anonymous_referer, "https://pulse.itak.live/feed/");
        assert_eq!(USER_AGENT, "Alpha83");
        assert_eq!(ANONYMOUS_TITLE, "Alpha83");
    }

    #[test]
    fn fallback_pool_is_exactly_the_two_doors() {
        assert_eq!(
            fallback_pool(&cfg()),
            vec![
                PoolEntry {
                    id: "kilo-auto/free".to_owned(),
                    route: Route::Kilo,
                    note: KILO_NOTE.to_owned(),
                },
                PoolEntry {
                    id: "openai-fast".to_owned(),
                    route: Route::Pollinations,
                    note: POLLINATIONS_NOTE.to_owned(),
                },
            ]
        );
    }

    #[test]
    fn fallback_pool_uses_the_configured_default_model() {
        let mut c = cfg();
        c.default_model = "someone/else-free".to_owned();
        let pool = fallback_pool(&c);
        assert_eq!(pool[0].id, "someone/else-free");
        assert_eq!(pool[0].route, Route::Kilo);
    }

    #[test]
    fn pool_json_round_trips_and_bad_input_is_empty() {
        let pool = fallback_pool(&cfg());
        let text = pool_to_json(&pool);
        assert_eq!(
            text,
            "[{\"id\":\"kilo-auto/free\",\"note\":\"Kilo \u{b7} ~200 req/hour per IP\",\"route\":\"kilo\"},{\"id\":\"openai-fast\",\"note\":\"Pollinations \u{b7} ~4 req/min per IP\",\"route\":\"pollinations\"}]"
        );
        assert_eq!(pool_from_json(&text), pool);
        assert!(pool_from_json("not json").is_empty());
        assert!(pool_from_json("{}").is_empty());
        assert!(pool_from_json("[{\"route\":\"kilo\"}]").is_empty());
        // A missing route or note is filled by the rules.
        let filled = pool_from_json("[{\"id\":\"openai-fast\"}]");
        assert_eq!(filled[0].route, Route::Pollinations);
        assert_eq!(filled[0].note, POLLINATIONS_NOTE);
    }

    #[test]
    fn route_words_round_trip_with_kilo_as_the_default() {
        assert_eq!(Route::Kilo.as_str(), "kilo");
        assert_eq!(Route::Pollinations.as_str(), "pollinations");
        assert_eq!(Route::from_str("kilo"), Route::Kilo);
        assert_eq!(Route::from_str("pollinations"), Route::Pollinations);
        assert_eq!(Route::from_str("junk"), Route::Kilo);
    }

    #[test]
    fn effective_pool_uses_stored_ids_when_the_tag_matches() {
        let stored = vec![
            "a/free".to_owned(),
            "b/free".to_owned(),
            "a/free".to_owned(),
        ];
        let pool = effective_pool(&cfg(), "kilo-free-v1", &stored);
        assert_eq!(ids(&pool), ["a/free", "b/free", "openai-fast"]);
        assert_eq!(pool[0].route, Route::Kilo);
        assert_eq!(pool[0].note, KILO_NOTE);
        assert_eq!(pool[2].route, Route::Pollinations);
        assert_eq!(pool[2].note, POLLINATIONS_NOTE);
    }

    #[test]
    fn effective_pool_moves_pollinations_last() {
        let stored = vec!["openai-fast".to_owned(), "a/free".to_owned()];
        let pool = effective_pool(&cfg(), "kilo-free-v1", &stored);
        assert_eq!(ids(&pool), ["a/free", "openai-fast"]);
    }

    #[test]
    fn effective_pool_falls_back_on_tag_mismatch_or_empty_ids() {
        let stored = vec!["a/free".to_owned()];
        assert_eq!(
            effective_pool(&cfg(), "stale-tag", &stored),
            fallback_pool(&cfg())
        );
        assert_eq!(
            effective_pool(&cfg(), "kilo-free-v1", &[]),
            fallback_pool(&cfg())
        );
    }

    #[test]
    fn route_for_and_is_pooled_read_the_pool() {
        let pool = fallback_pool(&cfg());
        assert_eq!(route_for(&pool, "kilo-auto/free"), Some(Route::Kilo));
        assert_eq!(route_for(&pool, "openai-fast"), Some(Route::Pollinations));
        assert_eq!(route_for(&pool, "nope"), None);
        assert!(is_pooled(&pool, "kilo-auto/free"));
        assert!(!is_pooled(&pool, "nope"));
    }

    #[test]
    fn sanitize_keeps_a_saved_model_that_is_still_usable() {
        let pool = fallback_pool(&cfg());
        assert_eq!(
            sanitize_model(&cfg(), &pool, &[], "openai-fast"),
            "openai-fast"
        );
        // A custom id (NG11) is usable even unpooled.
        let custom = vec!["my/custom-model".to_owned()];
        assert_eq!(
            sanitize_model(&cfg(), &pool, &custom, "my/custom-model"),
            "my/custom-model"
        );
    }

    #[test]
    fn sanitize_fallback_order() {
        let pool = fallback_pool(&cfg());
        // Gone from the pool: the configured default, pooled.
        assert_eq!(sanitize_model(&cfg(), &pool, &[], "gone"), "kilo-auto/free");
        // Default not pooled but custom: the default.
        let custom = vec!["kilo-auto/free".to_owned()];
        let kilo_less = vec![PoolEntry {
            id: "openai-fast".to_owned(),
            route: Route::Pollinations,
            note: POLLINATIONS_NOTE.to_owned(),
        }];
        assert_eq!(
            sanitize_model(&cfg(), &kilo_less, &custom, "gone"),
            "kilo-auto/free"
        );
        // Default unusable: the first non-Pollinations entry.
        let mut c = cfg();
        c.default_model = "not-pooled".to_owned();
        let mixed = vec![
            PoolEntry {
                id: "openai-fast".to_owned(),
                route: Route::Pollinations,
                note: POLLINATIONS_NOTE.to_owned(),
            },
            PoolEntry {
                id: "z/free".to_owned(),
                route: Route::Kilo,
                note: KILO_NOTE.to_owned(),
            },
        ];
        assert_eq!(sanitize_model(&c, &mixed, &[], "gone"), "z/free");
        // Nothing but Pollinations: the Pollinations model.
        assert_eq!(sanitize_model(&c, &kilo_less, &[], "gone"), "openai-fast");
    }

    #[test]
    fn zen_gate_wording_is_exact() {
        let pool = fallback_pool(&cfg());
        assert!(zen_gate(&pool, &[], "kilo-auto/free").is_ok());
        let custom = vec!["my/custom-model".to_owned()];
        assert!(zen_gate(&pool, &custom, "my/custom-model").is_ok());
        assert_eq!(
            zen_gate(&pool, &[], "gone/model"),
            Err("gone/model is no longer available in Harness. Refresh the model list and choose an available model.".to_owned())
        );
    }

    #[test]
    fn probe_plan_walks_the_three_wires_in_order() {
        let plan = probe_plan(&cfg(), "kilo-auto/free");
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0].wire, Wire::ChatCompletions);
        assert_eq!(plan[0].url, "https://opencode.ai/zen/v1/chat/completions");
        assert_eq!(
            plan[0].body,
            "{\"max_tokens\":16,\"messages\":[{\"content\":\"reply with the single word ok\",\"role\":\"user\"}],\"model\":\"kilo-auto/free\",\"stream\":false}"
        );
        assert_eq!(plan[1].wire, Wire::AnthropicMessages);
        assert_eq!(plan[1].url, "https://opencode.ai/zen/v1/messages");
        assert_eq!(
            plan[1].body,
            "{\"max_tokens\":16,\"messages\":[{\"content\":\"reply with the single word ok\",\"role\":\"user\"}],\"model\":\"kilo-auto/free\"}"
        );
        assert_eq!(plan[2].wire, Wire::OpenAiResponses);
        assert_eq!(plan[2].url, "https://opencode.ai/zen/v1/responses");
        assert_eq!(
            plan[2].body,
            "{\"input\":\"reply with the single word ok\",\"max_output_tokens\":16,\"model\":\"kilo-auto/free\"}"
        );
    }

    #[test]
    fn probe_plan_handles_a_trailing_slash_on_the_zen_base() {
        let mut c = cfg();
        c.zen_base_url = "https://opencode.ai/zen/v1/".to_owned();
        let plan = probe_plan(&c, "m");
        assert_eq!(plan[0].url, "https://opencode.ai/zen/v1/chat/completions");
        assert_eq!(plan[1].url, "https://opencode.ai/zen/v1/messages");
        assert_eq!(plan[2].url, "https://opencode.ai/zen/v1/responses");
    }

    #[test]
    fn probe_plan_is_empty_when_either_switch_is_off() {
        let mut c = cfg();
        c.probe_enabled = false;
        assert!(probe_plan(&c, "m").is_empty());
        let mut c = cfg();
        c.enabled = false;
        assert!(probe_plan(&c, "m").is_empty());
    }

    #[test]
    fn probe_accepts_rules() {
        assert!(probe_accepts(200, "{\"choices\":[]}"));
        assert!(probe_accepts(204, ""));
        assert!(!probe_accepts(404, "{}"));
        assert!(!probe_accepts(500, "{\"choices\":[]}"));
        // A 200 wearing an Anthropic error body is a refusal.
        assert!(!probe_accepts(
            200,
            "{\"type\":\"error\",\"error\":{\"type\":\"not_found_error\",\"message\":\"no\"}}"
        ));
        assert!(!probe_accepts(
            200,
            "{\"type\": \"error\", \"error\": {\"message\": \"no\"}}"
        ));
        // The word error alone, without the type marker, is fine.
        assert!(probe_accepts(200, "{\"error\":null,\"choices\":[]}"));
    }

    #[test]
    fn zen_base_and_path_per_wire() {
        let base = "https://opencode.ai/zen/v1";
        assert_eq!(
            zen_base_for_wire(base, Wire::ChatCompletions),
            "https://opencode.ai/zen/v1"
        );
        assert_eq!(
            zen_base_for_wire(base, Wire::AnthropicMessages),
            "https://opencode.ai/zen"
        );
        assert_eq!(
            zen_base_for_wire(base, Wire::OpenAiResponses),
            "https://opencode.ai/zen/v1"
        );
        // A base without the /v1 segment is left alone.
        assert_eq!(
            zen_base_for_wire("https://opencode.ai/zen", Wire::AnthropicMessages),
            "https://opencode.ai/zen"
        );
        assert_eq!(wire_path(Wire::ChatCompletions), "chat/completions");
        assert_eq!(wire_path(Wire::AnthropicMessages), "v1/messages");
        assert_eq!(wire_path(Wire::OpenAiResponses), "responses");
    }

    #[test]
    fn branded_checks_cover_id_url_and_name() {
        assert!(is_opencode_branded("harness", "", ""));
        assert!(is_opencode_branded(
            "custom",
            "https://opencode.ai/zen/v1",
            "Custom endpoint"
        ));
        assert!(is_opencode_branded("custom", "", "My OpenCode door"));
        assert!(!is_opencode_branded(
            "custom",
            "https://api.kilo.ai/api/gateway",
            "Kilo"
        ));
        assert!(!is_opencode_branded("server-door", "", ""));
    }

    #[test]
    fn effective_key_skips_empties_and_the_sentinel() {
        assert_eq!(
            effective_key("sk-own", "sk-borrowed"),
            Some("sk-own".to_owned())
        );
        assert_eq!(
            effective_key("", "sk-borrowed"),
            Some("sk-borrowed".to_owned())
        );
        assert_eq!(
            effective_key(KEYLESS_SENTINEL, "sk-borrowed"),
            Some("sk-borrowed".to_owned())
        );
        assert_eq!(
            effective_key("sk-own", KEYLESS_SENTINEL),
            Some("sk-own".to_owned())
        );
        assert_eq!(effective_key("", ""), None);
        assert_eq!(effective_key(KEYLESS_SENTINEL, ""), None);
        assert_eq!(effective_key("", KEYLESS_SENTINEL), None);
        assert_eq!(effective_key(KEYLESS_SENTINEL, KEYLESS_SENTINEL), None);
    }
}

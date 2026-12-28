//! Per-model thinking specs and resolution (NG10): the
//! port of the original's ThinkingSpecs.kt.
//!
//! A spec is one model's reasoning vocabulary: a style,
//! the offered levels, budget bounds, and the rest of the
//! capability policy the picker and every transport share.
//! The stored pick is never rewritten; `resolve` runs
//! fresh at picker-display time and again at request-build
//! time, per attempt, so a router fallback to a different
//! model re-resolves against the new model.
//!
//! The family data lives in `thinking_spec_table`; this
//! module is the dispatch and the math, in the original's
//! order: provider spec (with wire degradation), then the
//! reported-vocabulary override, then resolution.
//!
//! Two deliberate shape differences from the original,
//! both internal: the provider "type" the original reads
//! off its config is here the wire the shell resolved for
//! the request (chat, Anthropic, Responses), because ours
//! has no provider-type field on a record; and the
//! ChatGPT-subscription provider branch is absent, because
//! ours has no ChatGPT provider (KG7, dormant). The
//! ChatGPT model table still applies on the compat road
//! through `for_model`, exactly as in the original.

use crate::thinking::ThinkingLevel;
use crate::thinking_spec_table as table;

/// How a model takes reasoning control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// No reasoning control exists.
    None,
    /// The model manages its own reasoning, or its
    /// vocabulary is unknown.
    Automatic,
    /// Thinking is on or off.
    Toggle,
    /// A graded effort vocabulary.
    Effort,
    /// An explicit thinking budget in tokens.
    Budget,
    /// Anthropic's adaptive thinking with an effort.
    Adaptive,
}

/// One model's reasoning capability policy.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub style: Style,
    /// The offered levels, in ladder order.
    pub levels: Vec<ThinkingLevel>,
    /// Budget floor for a BUDGET spec, in tokens.
    pub budget_min: u64,
    /// Budget ceiling for a BUDGET spec, in tokens.
    pub budget_max: u64,
    /// The model's output cap when known.
    pub output_max: Option<u64>,
    /// The native compat toggle field for documented
    /// endpoint families ("thinking"), when one exists.
    pub toggle_field: Option<String>,
    /// The level an OFF pick resolves to on a spec that
    /// carries one (always-on and managed families).
    pub default_level: Option<ThinkingLevel>,
    /// The output limit is managed by the provider
    /// (the ChatGPT family).
    pub output_limit_managed: bool,
    /// Reasoning is known to be supported (drives the
    /// AUTOMATIC label and detail wording).
    pub reasoning_supported: bool,
    /// The provider-reported vocabulary, display labels,
    /// when a door reported one; also seeds the custom
    /// editor in R5.
    pub reported_levels: Option<Vec<String>>,
}

/// The outcome of resolving one stored pick against one
/// model's spec: what the request will actually ask for,
/// plus the label and detail lines the picker shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedThinking {
    /// The level in force after clamping.
    pub level: ThinkingLevel,
    pub spec: Spec,
    /// The stored pick, untouched.
    pub requested: ThinkingLevel,
    /// The wire effort word for EFFORT and ADAPTIVE
    /// styles; `None` for every other style.
    pub effort: Option<String>,
    /// The thinking budget for a BUDGET spec (0 at OFF).
    pub budget: Option<u64>,
    /// The output cap the request carries.
    pub max_output_tokens: u64,
    /// The custom reasoning config in play for this
    /// resolution (NG10 R5): the user's saved config, or
    /// one auto-synthesized from the reported vocabulary.
    /// `None` on the plain native path, which never
    /// touches the mapping evaluator.
    pub custom_config: Option<crate::custom_reasoning::CustomReasoningConfig>,
    /// The chosen custom level's wire name, when a custom
    /// config is in play.
    pub custom_level: Option<String>,
    /// The effective mapping expression for this
    /// resolution (the config's own mapping, or the
    /// inherited per-family expression), when a custom
    /// config is in play on a remote door. `None` for
    /// local models, whose custom levels ride the native
    /// control only.
    pub request_mapping: Option<String>,
}

impl ResolvedThinking {
    /// The short label for the resolved state, exactly as
    /// the original renders it: a chosen custom level's
    /// label when a custom config is in play, else the
    /// native style's label.
    pub fn label(&self) -> String {
        if let Some(custom) = &self.custom_level {
            return crate::thinking_specs::custom_label(custom);
        }
        match self.spec.style {
            Style::Automatic => {
                if self.spec.reasoning_supported {
                    "On".to_owned()
                } else {
                    "Thinking".to_owned()
                }
            }
            Style::None => "Off".to_owned(),
            Style::Toggle => {
                if self.level == ThinkingLevel::Off {
                    "Off".to_owned()
                } else {
                    "On".to_owned()
                }
            }
            _ => self.level.label().to_owned(),
        }
    }

    /// The label for one offered level in the picker menu:
    /// a TOGGLE spec calls every non-OFF level "On".
    pub fn option_label(&self, value: ThinkingLevel) -> String {
        if self.spec.style == Style::Toggle && value != ThinkingLevel::Off {
            "On".to_owned()
        } else {
            value.label().to_owned()
        }
    }

    /// True when reasoning will actually run: on the
    /// custom path, whenever the chosen level is not the
    /// disabled one.
    pub fn active(&self) -> bool {
        if let Some(custom) = &self.custom_level {
            return custom != "disabled";
        }
        self.spec.style == Style::Automatic || self.level != ThinkingLevel::Off
    }

    /// The detail lines under the picker row, exactly as
    /// the original words them, newline-joined. On the
    /// custom path the second line names where the
    /// request fields come from: the native control (a
    /// local model, or a toggle spec with no mapping),
    /// a missing mapping, the inherited mapping, or the
    /// user's own CEL mapping.
    pub fn detail(&self) -> String {
        if self.custom_level.is_some() {
            let source = if self.spec.style == Style::Toggle && self.request_mapping.is_none() {
                "Native on/off control"
            } else if self.request_mapping.is_none() {
                "Reasoning mapping required"
            } else if self
                .custom_config
                .as_ref()
                .map(|c| c.mapping.trim().is_empty())
                .unwrap_or(true)
            {
                "Inherited model/provider mapping"
            } else {
                "Custom CEL request mapping"
            };
            return format!("Thinking: {}\n{}", self.label(), source);
        }
        match self.spec.style {
            Style::None => "This model has no reasoning control".to_owned(),
            Style::Automatic => {
                if self.spec.reasoning_supported {
                    "On · This model manages its own reasoning effort".to_owned()
                } else {
                    "Reasoning support is unverified. Add a custom mapping only for settings this model supports."
                        .to_owned()
                }
            }
            Style::Toggle => {
                format!("{} · This model supports thinking on or off", self.label())
            }
            _ => {
                let mut lines = vec![format!("Thinking: {}", self.label())];
                if self.requested != self.level {
                    lines.push(format!(
                        "Requested {} · Using {}",
                        self.requested.label(),
                        self.level.label()
                    ));
                }
                if let Some(budget) = self.budget {
                    if budget > 0 {
                        lines.push(format!("Up to {budget} thinking tokens"));
                    }
                }
                if self.spec.output_limit_managed {
                    lines.push("Output limit managed by ChatGPT".to_owned());
                } else {
                    lines.push(format!(
                        "Up to {} total output tokens",
                        self.max_output_tokens
                    ));
                }
                lines.join("\n")
            }
        }
    }
}

/// The thinking numbers the named settings carry, read
/// once per resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinkingSettings {
    /// `thinking_answer_reserve_tokens`.
    pub answer_reserve_tokens: u64,
    /// `thinking_default_output_tokens`.
    pub default_output_tokens: u64,
    /// `thinking_budget_min_default`.
    pub budget_min_default: u64,
    /// `thinking_budget_max_default`.
    pub budget_max_default: u64,
}

impl ThinkingSettings {
    pub fn from_settings(settings: &pa_config::Settings) -> Self {
        ThinkingSettings {
            answer_reserve_tokens: settings.thinking_answer_reserve_tokens,
            default_output_tokens: settings.thinking_default_output_tokens,
            budget_min_default: settings.thinking_budget_min_default,
            budget_max_default: settings.thinking_budget_max_default,
        }
    }
}

/// The models.dev catalog facts for one model, as the
/// family rules read them (the original's ModelsDev
/// Entry). Built by the caller from the catalog; a field
/// the feed does not publish stays absent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DevEntry {
    /// The published reasoning flag; `None` when the feed
    /// entry carries none.
    pub reasoning: Option<bool>,
    /// The published effort vocabulary, raw words.
    pub effort_values: Option<Vec<String>>,
    /// The entry publishes a budget_tokens option.
    pub budget_tokens: bool,
    /// The budget option's floor, in tokens.
    pub budget_min: Option<u64>,
    /// The budget option's ceiling, in tokens.
    pub budget_max: Option<u64>,
    /// The entry publishes a toggle option.
    pub toggle: bool,
    /// The published output limit, in tokens.
    pub output_tokens: Option<u64>,
}

/// The live-entry facts one door's own `/models` answer
/// reported for one model (the original's ModelEntry).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveEntry {
    /// The reported reasoning flag (or the custom model's
    /// stored tri-state, which rides the same slot).
    pub reasoning: Option<bool>,
    /// The reported effort vocabulary, raw words.
    pub reasoning_efforts: Option<Vec<String>>,
    /// The reported default effort word.
    pub default_reasoning_effort: Option<String>,
}

/// Which wire family the request rides, standing in for
/// the original's provider type at spec time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Compat,
    Anthropic,
    Responses,
    /// The Gemini wire (NG10 R3): the spec is the gemini()
    /// family function's, with no wire degradation, because
    /// the wire speaks the family's own vocabulary.
    Gemini,
}

/// Everything one resolution needs to know about the
/// door and the model.
#[derive(Debug, Clone, PartialEq)]
pub struct ThinkingQuery {
    /// The routed base URL the request will post to (for
    /// the Harness provider, the pool door or the Zen
    /// door, as routed).
    pub base_url: String,
    /// The model id as the door knows it.
    pub model_id: String,
    /// The wire family the request rides.
    pub kind: ProviderKind,
    /// The on-device engine serves this model.
    pub local: bool,
    /// The models.dev entry for the model, when published.
    pub dev_entry: Option<DevEntry>,
    /// The door-reported entry for the model, when the
    /// door reported one.
    pub live_entry: Option<LiveEntry>,
    /// The output cap the caller brings, in tokens; 0
    /// means the named default.
    pub max_output_tokens: u64,
}

fn base_spec(settings: &ThinkingSettings, style: Style) -> Spec {
    Spec {
        style,
        levels: Vec::new(),
        budget_min: settings.budget_min_default,
        budget_max: settings.budget_max_default,
        output_max: None,
        toggle_field: None,
        default_level: None,
        output_limit_managed: false,
        reasoning_supported: false,
        reported_levels: None,
    }
}

fn automatic(settings: &ThinkingSettings, output_max: Option<u64>) -> Spec {
    Spec {
        output_max,
        ..base_spec(settings, Style::Automatic)
    }
}

fn none_spec(settings: &ThinkingSettings, output_max: Option<u64>) -> Spec {
    Spec {
        output_max,
        ..base_spec(settings, Style::None)
    }
}

/// Clamp a level's fixed-table budget into a spec's
/// bounds: MINIMAL takes the floor, MAX and ULTRA take
/// the ceiling, OFF is 0 (handled by the caller for
/// BUDGET specs; here OFF clamps like any other value,
/// as the original's budgetFor does when reached).
fn budget_for(level: ThinkingLevel, spec: &Spec) -> u64 {
    let raw = match level {
        ThinkingLevel::Max | ThinkingLevel::Ultra => spec.budget_max,
        ThinkingLevel::Minimal => spec.budget_min,
        other => other.budget_tokens(),
    };
    if spec.budget_min <= spec.budget_max {
        raw.clamp(spec.budget_min, spec.budget_max)
    } else {
        spec.budget_min
    }
}

/// Resolve a stored pick against a spec: the level the
/// request will use. `None` only when the spec offers no
/// enabled level and the pick is MAX or ULTRA (the
/// caller then falls back to OFF, as the original does).
pub fn resolve_level(level: ThinkingLevel, spec: &Spec) -> Option<ThinkingLevel> {
    if spec.style == Style::None || spec.style == Style::Automatic {
        return Some(ThinkingLevel::Off);
    }
    let enabled: Vec<ThinkingLevel> = spec
        .levels
        .iter()
        .copied()
        .filter(|l| *l != ThinkingLevel::Off)
        .collect();
    if spec.levels.contains(&level) {
        return Some(level);
    }
    if level == ThinkingLevel::Max || level == ThinkingLevel::Ultra {
        return enabled.iter().max_by_key(|l| l.rank()).copied();
    }
    if level == ThinkingLevel::Off {
        if let Some(default) = spec.default_level {
            if enabled.contains(&default) {
                return Some(default);
            }
        }
        return enabled.first().copied();
    }
    enabled
        .iter()
        .filter(|l| l.rank() <= level.rank())
        .max_by_key(|l| l.rank())
        .copied()
        .or_else(|| enabled.first().copied())
}

/// Resolve one stored pick for one door and model: the
/// spec, the clamped level, the effort or budget, and
/// the output cap the request carries.
pub fn resolve(
    query: &ThinkingQuery,
    requested: ThinkingLevel,
    settings: &ThinkingSettings,
) -> ResolvedThinking {
    let spec = for_provider(query, settings);
    let level = resolve_level(requested, &spec).unwrap_or(ThinkingLevel::Off);
    let entry_cap = if query.max_output_tokens == 0 {
        settings.default_output_tokens
    } else {
        query.max_output_tokens
    };
    let mut output = entry_cap.max(1);
    if let Some(output_max) = spec.output_max {
        output = output.min(output_max);
    }
    let budget = if spec.style == Style::Budget {
        Some(if level == ThinkingLevel::Off {
            0
        } else {
            budget_for(level, &spec)
        })
    } else {
        None
    };
    if let Some(budget) = budget {
        if budget > 0 {
            output = output.max(budget + settings.answer_reserve_tokens);
            if let Some(output_max) = spec.output_max {
                output = output.min(output_max);
            }
        }
    }
    let effort = if spec.style == Style::Effort || spec.style == Style::Adaptive {
        Some(level.wire().to_owned())
    } else {
        None
    };
    ResolvedThinking {
        level,
        spec,
        requested,
        effort,
        budget,
        max_output_tokens: output,
        custom_config: None,
        custom_level: None,
        request_mapping: None,
    }
}

/// The spec for one door and model: the native family
/// rules, then the reported-vocabulary override, then
/// the reasoning-supported fold.
pub fn for_provider(query: &ThinkingQuery, settings: &ThinkingSettings) -> Spec {
    let native = native_provider_spec(query, settings);
    let mut spec = reported_spec(query, native, settings);
    let known = query
        .live_entry
        .as_ref()
        .and_then(|e| e.reasoning)
        .unwrap_or(false)
        || query
            .dev_entry
            .as_ref()
            .and_then(|e| e.reasoning)
            .unwrap_or(false);
    spec.reasoning_supported = spec.reasoning_supported
        || known
        || (spec.style != Style::None && spec.style != Style::Automatic);
    spec
}

/// True when the routed base URL is a router host that
/// receives the structured reasoning object.
pub fn uses_router_reasoning(base_url: &str) -> bool {
    match table::host_of(base_url) {
        Some(host) => table::ROUTER_HOSTS.contains(&host.as_str()),
        None => false,
    }
}

/// Build a BUDGET spec from published bounds and the
/// caller's output figure: the ceiling is the tighter of
/// the published ceiling and the output room left after
/// the answer reserve; a ceiling below the floor degrades
/// to AUTOMATIC, as the original does. Levels dedupe by
/// computed budget, the highest level winning a tie.
fn budget_spec(
    entry: Option<&DevEntry>,
    minimum: u64,
    maximum: u64,
    output: u64,
    off: bool,
    settings: &ThinkingSettings,
) -> Spec {
    let output_max = entry
        .and_then(|e| e.output_tokens)
        .map(|t| t.max(1))
        .unwrap_or(output);
    let floor = minimum.max(entry.and_then(|e| e.budget_min).unwrap_or(minimum));
    let ceiling = entry
        .and_then(|e| e.budget_max)
        .unwrap_or(maximum)
        .min(output_max.saturating_sub(settings.answer_reserve_tokens));
    if ceiling < floor {
        return automatic(settings, Some(output_max));
    }
    let mut spec = base_spec(settings, Style::Budget);
    spec.budget_min = floor;
    spec.budget_max = ceiling;
    spec.output_max = Some(output_max);
    let mut levels: Vec<ThinkingLevel> = Vec::new();
    for level in table::BUDGET_LEVELS.iter().rev() {
        if *level == ThinkingLevel::Off && !off {
            continue;
        }
        let budget = if *level == ThinkingLevel::Off {
            0
        } else {
            budget_for(*level, &spec)
        };
        if levels.iter().any(|kept: &ThinkingLevel| {
            let kept_budget = if *kept == ThinkingLevel::Off {
                0
            } else {
                budget_for(*kept, &spec)
            };
            kept_budget == budget
        }) {
            continue;
        }
        levels.push(*level);
    }
    levels.reverse();
    spec.levels = levels;
    spec
}

/// The Anthropic family: NONE for the oldest generations,
/// ADAPTIVE for the current ones, a manual budget for the
/// 3.7 line and the regex-matched manual families, and
/// AUTOMATIC for anything else. `model` is the stripped,
/// lowercased id.
fn anthropic(model: &str, entry: Option<&DevEntry>, settings: &ThinkingSettings) -> Spec {
    let output_tokens = entry.and_then(|e| e.output_tokens);
    if !model.starts_with("claude-") {
        return automatic(settings, output_tokens);
    }
    if table::anthropic_none_family(model) {
        return none_spec(
            settings,
            Some(output_tokens.unwrap_or(table::ANTHROPIC_NONE_OUTPUT_DEFAULT)),
        );
    }
    if table::anthropic_adaptive_family(model) {
        let always_on = model.contains("mythos")
            || model.contains("fable")
            || model.contains("opus-5-5")
            || model.contains("sonnet-5-5");
        let extended = !model.contains("4-6") && !model.contains("mythos-preview");
        let mut fallback: Vec<ThinkingLevel> = table::EFFORT_LEVELS.to_vec();
        if extended {
            fallback.push(ThinkingLevel::XHigh);
        }
        fallback.push(ThinkingLevel::Max);
        let published: Vec<ThinkingLevel> = entry
            .and_then(|e| e.effort_values.as_ref())
            .map(|values| {
                values
                    .iter()
                    .filter_map(|v| ThinkingLevel::parse_wire(v))
                    .filter(|l| *l != ThinkingLevel::Off)
                    .collect()
            })
            .filter(|levels: &Vec<ThinkingLevel>| !levels.is_empty())
            .unwrap_or(fallback);
        let mut levels: Vec<ThinkingLevel> = Vec::new();
        if !always_on {
            levels.push(ThinkingLevel::Off);
        }
        for level in published {
            if !levels.contains(&level) {
                levels.push(level);
            }
        }
        levels.sort_by_key(|l| l.rank());
        let mut spec = base_spec(settings, Style::Adaptive);
        spec.levels = levels;
        spec.output_max = Some(output_tokens.unwrap_or(table::ANTHROPIC_ADAPTIVE_OUTPUT_DEFAULT));
        spec.default_level = Some(if model.contains("5-5") {
            ThinkingLevel::Medium
        } else {
            ThinkingLevel::High
        });
        return spec;
    }
    let manual = model.starts_with("claude-3-7-sonnet")
        || model.starts_with("claude-3.7-sonnet")
        || table::anthropic_manual_family(model);
    if !manual && !entry.map(|e| e.budget_tokens).unwrap_or(false) {
        return automatic(settings, output_tokens);
    }
    let output = output_tokens.unwrap_or(if model.contains("-4-5") {
        table::ANTHROPIC_MANUAL_OUTPUT_45_DEFAULT
    } else {
        table::ANTHROPIC_MANUAL_OUTPUT_DEFAULT
    });
    budget_spec(
        entry,
        table::ANTHROPIC_MANUAL_BUDGET_MIN,
        output.saturating_sub(settings.answer_reserve_tokens),
        output,
        true,
        settings,
    )
}

/// The Gemini family: budgets for 2.5, efforts for 3 and
/// later. `model` is the stripped, lowercased id.
fn gemini(model: &str, entry: Option<&DevEntry>, settings: &ThinkingSettings) -> Spec {
    let output_tokens = entry.and_then(|e| e.output_tokens);
    if model.starts_with("gemini-2.5") {
        let pro = model.contains("pro");
        return budget_spec(
            entry,
            if pro {
                table::GEMINI_25_PRO_BUDGET_MIN
            } else {
                table::GEMINI_25_BUDGET_MIN
            },
            if pro {
                table::GEMINI_25_PRO_BUDGET_MAX
            } else {
                table::GEMINI_25_BUDGET_MAX
            },
            table::GEMINI_OUTPUT_DEFAULT,
            !pro,
            settings,
        );
    }
    if model.starts_with("gemini-3") || model.starts_with("gemini-4") {
        let levels = if model.starts_with("gemini-4") || model.starts_with("gemini-3.8") {
            table::EFFORT_LEVELS.to_vec()
        } else if model.contains("image") && model.contains("flash-lite") {
            vec![ThinkingLevel::Minimal, ThinkingLevel::High]
        } else if model.contains("flash") {
            let mut levels = vec![ThinkingLevel::Minimal];
            levels.extend_from_slice(&table::EFFORT_LEVELS);
            levels
        } else {
            vec![ThinkingLevel::Low, ThinkingLevel::High]
        };
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = levels;
        spec.output_max = Some(output_tokens.unwrap_or(table::GEMINI_OUTPUT_DEFAULT));
        spec.default_level = Some(ThinkingLevel::High);
        return spec;
    }
    if entry.and_then(|e| e.reasoning) == Some(false) {
        none_spec(settings, None)
    } else {
        automatic(settings, None)
    }
}

/// The catalog-driven family rules for one model, shared
/// by every wire: the original's `forModel`. `model_id`
/// is the full id; the strip and lowercase happen here.
fn for_model(
    model_id: Option<&str>,
    dev_key: Option<&str>,
    entry: Option<&DevEntry>,
    settings: &ThinkingSettings,
) -> Spec {
    let output_tokens = entry.and_then(|e| e.output_tokens);
    if entry.and_then(|e| e.reasoning) == Some(false) {
        return none_spec(settings, output_tokens);
    }
    let model = model_id
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let zai = dev_key
        .map(|k| k.split("-coding-plan").next().unwrap_or(""))
        .map(|k| k == "zhipuai" || k == "zai")
        .unwrap_or(false);
    let moonshot = matches!(dev_key, Some("moonshotai") | Some("moonshotai-cn"));
    if moonshot && model.starts_with("kimi-k2.7") {
        let mut spec = automatic(settings, output_tokens);
        spec.reasoning_supported = true;
        return spec;
    }
    let always_on = (zai && model.starts_with("glm-5.3"))
        || (moonshot && (model.starts_with("kimi-k3") || model.starts_with("kimi-k2.7")));
    let toggle_field = if !always_on
        && ((dev_key == Some("deepseek") && model.starts_with("deepseek-"))
            || (moonshot && (model.starts_with("kimi-k2.5") || model.starts_with("kimi-k2.6")))
            || (zai && model.starts_with("glm-")))
    {
        Some("thinking".to_owned())
    } else {
        None
    };
    if let Some(values) = entry.and_then(|e| e.effort_values.as_ref()) {
        let mut levels: Vec<ThinkingLevel> = Vec::new();
        for value in values {
            if let Some(level) = ThinkingLevel::parse_wire(value) {
                if !levels.contains(&level) {
                    levels.push(level);
                }
            }
        }
        levels.sort_by_key(|l| l.rank());
        if !levels.is_empty() {
            let with_off = if always_on {
                levels
                    .iter()
                    .copied()
                    .filter(|l| *l != ThinkingLevel::Off)
                    .collect()
            } else if entry.map(|e| e.toggle).unwrap_or(false) {
                let mut with_off = vec![ThinkingLevel::Off];
                for level in &levels {
                    if !with_off.contains(level) {
                        with_off.push(*level);
                    }
                }
                with_off
            } else {
                levels.clone()
            };
            let default_level = if moonshot && model.starts_with("kimi-k3") {
                Some(ThinkingLevel::Max)
            } else if levels.contains(&ThinkingLevel::Medium) {
                Some(ThinkingLevel::Medium)
            } else if levels.contains(&ThinkingLevel::High) {
                Some(ThinkingLevel::High)
            } else {
                None
            };
            let mut spec = base_spec(settings, Style::Effort);
            spec.levels = with_off;
            spec.output_max = output_tokens;
            spec.toggle_field = toggle_field.clone();
            spec.default_level = default_level;
            return spec;
        }
    }
    if moonshot && model.starts_with("kimi-k3") {
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = vec![ThinkingLevel::Low, ThinkingLevel::High, ThinkingLevel::Max];
        spec.output_max = output_tokens;
        spec.default_level = Some(ThinkingLevel::Max);
        return spec;
    }
    if always_on {
        let mut spec = automatic(settings, output_tokens);
        spec.reasoning_supported = true;
        return spec;
    }
    if toggle_field.is_some() && (moonshot || zai) && entry.is_none() {
        let mut spec = base_spec(settings, Style::Toggle);
        spec.levels = vec![ThinkingLevel::Off, ThinkingLevel::High];
        spec.toggle_field = toggle_field.clone();
        return spec;
    }
    if let Some(entry) = entry {
        if entry.budget_tokens {
            if let (Some(budget_max), Some(entry_output)) = (entry.budget_max, entry.output_tokens)
            {
                return budget_spec(
                    Some(entry),
                    entry.budget_min.unwrap_or(settings.budget_min_default),
                    budget_max,
                    entry_output,
                    entry.toggle,
                    settings,
                );
            }
        }
    }
    if entry.map(|e| e.toggle).unwrap_or(false) {
        let mut spec = base_spec(settings, Style::Toggle);
        spec.levels = vec![ThinkingLevel::Off, ThinkingLevel::High];
        spec.toggle_field = toggle_field.clone();
        spec.output_max = output_tokens;
        return spec;
    }
    if model.starts_with("deepseek-v4") || model == "deepseek-flash" {
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = vec![
            ThinkingLevel::Off,
            ThinkingLevel::Low,
            ThinkingLevel::High,
            ThinkingLevel::Max,
        ];
        spec.toggle_field = toggle_field.clone();
        spec.default_level = Some(ThinkingLevel::High);
        spec.output_max = output_tokens;
        return spec;
    }
    if let Some(documented) = table::chatgpt_documented_levels(&model) {
        let mut levels: Vec<ThinkingLevel> = Vec::new();
        for word in documented {
            if let Some(level) = ThinkingLevel::parse_wire(word) {
                if !levels.contains(&level) {
                    levels.push(level);
                }
            }
        }
        levels.sort_by_key(|l| l.rank());
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = levels;
        spec.output_max = output_tokens;
        spec.default_level = Some(ThinkingLevel::Medium);
        return spec;
    }
    if table::o_series_family(&model) {
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = if model.contains("pro") {
            vec![ThinkingLevel::High]
        } else {
            table::EFFORT_LEVELS.to_vec()
        };
        spec.output_max = output_tokens;
        spec.default_level = Some(ThinkingLevel::Medium);
        return spec;
    }
    if model.starts_with("gpt-oss") {
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = table::EFFORT_LEVELS.to_vec();
        spec.output_max = output_tokens;
        return spec;
    }
    if model.starts_with("grok-3-mini") {
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = vec![ThinkingLevel::Low, ThinkingLevel::High];
        spec.output_max = output_tokens;
        return spec;
    }
    if model.contains("muse-spark") {
        let mut levels = vec![ThinkingLevel::Minimal];
        levels.extend_from_slice(&table::EFFORT_LEVELS);
        levels.push(ThinkingLevel::XHigh);
        let mut spec = base_spec(settings, Style::Effort);
        spec.levels = levels;
        return spec;
    }
    if model.starts_with("claude-") {
        return anthropic(&model, entry, settings);
    }
    if model.starts_with("gemini-") {
        return gemini(&model, entry, settings);
    }
    automatic(settings, output_tokens)
}

/// The native spec for one door and model, before the
/// reported override: the original's nativeProviderSpec,
/// with the wire kind standing in for the provider type.
fn native_provider_spec(query: &ThinkingQuery, settings: &ThinkingSettings) -> Spec {
    let key = table::provider_key_for_url(&query.base_url);
    let key = key.as_deref();
    let entry = query.dev_entry.as_ref();
    let output_tokens = entry.and_then(|e| e.output_tokens);
    if query.model_id.starts_with("kilo-auto/") {
        return automatic(settings, output_tokens);
    }
    if query.live_entry.as_ref().and_then(|e| e.reasoning) == Some(false)
        || entry.and_then(|e| e.reasoning) == Some(false)
    {
        return none_spec(settings, output_tokens);
    }
    if query.local {
        let mut spec = base_spec(settings, Style::Toggle);
        spec.levels = vec![ThinkingLevel::Off, ThinkingLevel::High];
        return spec;
    }
    let model = query
        .model_id
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase();
    match query.kind {
        ProviderKind::Anthropic => {
            if model.starts_with("claude-") && key != Some("deepseek") {
                anthropic(&model, entry, settings)
            } else {
                let capability_model: &str =
                    if key == Some("deepseek") && model.starts_with("claude-") {
                        if model.starts_with("claude-opus") {
                            "deepseek-v4-pro"
                        } else {
                            "deepseek-flash"
                        }
                    } else {
                        &query.model_id
                    };
                let mut spec = for_model(Some(capability_model), key, entry, settings);
                if spec.style == Style::Effort {
                    spec.style = Style::Adaptive;
                }
                spec
            }
        }
        ProviderKind::Responses => {
            let mut spec = for_model(Some(&query.model_id), key, entry, settings);
            match spec.style {
                Style::Adaptive => spec.style = Style::Effort,
                Style::Budget | Style::Toggle => {
                    return automatic(settings, spec.output_max);
                }
                _ => {}
            }
            spec
        }
        // The original's ThinkingSpecs.kt Gemini arm,
        // verbatim in shape: the family function IS the
        // spec on its own wire (R3).
        ProviderKind::Gemini => gemini(&model, entry, settings),
        ProviderKind::Compat => {
            if table::is_local_host(&query.base_url) {
                return automatic(settings, None);
            }
            let spec = for_model(Some(&query.model_id), key, entry, settings);
            if uses_router_reasoning(&query.base_url) {
                return spec;
            }
            if model.starts_with("deepseek-")
                && key != Some("deepseek")
                && entry
                    .and_then(|e| e.effort_values.as_ref())
                    .map(|v| v.is_empty())
                    .unwrap_or(true)
            {
                return automatic(settings, None);
            }
            match spec.style {
                Style::Effort => {
                    let raw_has_none = entry
                        .and_then(|e| e.effort_values.as_ref())
                        .map(|values| values.iter().any(|v| v == "none"))
                        .unwrap_or(false);
                    if spec.toggle_field.is_none()
                        && entry.map(|e| e.toggle).unwrap_or(false)
                        && !raw_has_none
                    {
                        let mut spec = spec;
                        spec.levels.retain(|l| *l != ThinkingLevel::Off);
                        spec
                    } else {
                        spec
                    }
                }
                Style::Budget | Style::Adaptive => automatic(settings, spec.output_max),
                Style::Toggle => {
                    if spec.toggle_field.is_none() {
                        automatic(settings, spec.output_max)
                    } else {
                        spec
                    }
                }
                _ => spec,
            }
        }
    }
}

/// The reported-vocabulary override: when the door's own
/// `/models` answer published an effort list, the native
/// spec's levels are replaced by the reported set, with
/// OFF kept only when the native spec could express off
/// (a toggle field or the adaptive wire).
fn reported_spec(query: &ThinkingQuery, native: Spec, settings: &ThinkingSettings) -> Spec {
    let Some(live) = query.live_entry.as_ref() else {
        return native;
    };
    let Some(reported) = live.reasoning_efforts.as_ref() else {
        return native;
    };
    if live.reasoning == Some(false) || query.local {
        return native;
    }
    if reported.is_empty() {
        let mut spec = automatic(settings, native.output_max);
        spec.reported_levels = Some(Vec::new());
        return spec;
    }
    let mut levels: Vec<ThinkingLevel> = Vec::new();
    for word in reported {
        if let Some(level) = custom_native(word) {
            if !levels.contains(&level) {
                levels.push(level);
            }
        }
    }
    let toggle = native.toggle_field.clone().or_else(|| {
        if query.kind == ProviderKind::Compat
            && table::provider_key_for_url(&query.base_url).as_deref() == Some("deepseek")
        {
            Some("thinking".to_owned())
        } else {
            None
        }
    });
    let off = native.levels.contains(&ThinkingLevel::Off)
        && (toggle.is_some() || native.style == Style::Adaptive);
    let mut available: Vec<ThinkingLevel> = Vec::new();
    if off {
        available.push(ThinkingLevel::Off);
    }
    for level in levels {
        if !available.contains(&level) {
            available.push(level);
        }
    }
    let mut names: Vec<String> = Vec::new();
    if off {
        names.push("Disabled".to_owned());
    }
    for word in reported {
        let label = custom_label(word);
        if !names.contains(&label) {
            names.push(label);
        }
    }
    let default_level = live
        .default_reasoning_effort
        .as_ref()
        .and_then(|word| custom_native(word))
        .filter(|level| available.contains(level))
        .or_else(|| {
            native
                .default_level
                .filter(|level| available.contains(level))
        });
    Spec {
        style: if query.kind == ProviderKind::Anthropic {
            Style::Adaptive
        } else {
            Style::Effort
        },
        levels: available,
        toggle_field: toggle,
        reasoning_supported: true,
        reported_levels: Some(names),
        default_level,
        ..native
    }
}

/// Normalize a reported or custom effort word the way the
/// original's CustomReasoning.wire does: lowercase,
/// collapse runs of spaces, underscores, and hyphens to
/// one space, then fold the known spellings. Public for
/// `custom_reasoning`, which keys and matches custom
/// level names by the same normalization.
pub fn custom_wire(value: &str) -> String {
    let lowered = value.trim().to_lowercase();
    let mut collapsed = String::with_capacity(lowered.len());
    let mut in_run = false;
    for ch in lowered.chars() {
        if ch == ' ' || ch == '_' || ch == '-' {
            if !in_run {
                collapsed.push(' ');
                in_run = true;
            }
        } else {
            collapsed.push(ch);
            in_run = false;
        }
    }
    match collapsed.as_str() {
        "off" | "none" | "disabled" => "disabled".to_owned(),
        "x high" | "x highest" | "xhighest" | "extra high" | "extra highest" => "xhigh".to_owned(),
        _ => collapsed,
    }
}

/// The native level for a reported effort word:
/// "disabled" is OFF, "on" and "enabled" are HIGH, and
/// the rest match the enum by name (the original's
/// CustomReasoning.native). Public because the reported
/// models parse in `models` orders a reported vocabulary
/// by the same mapping.
pub fn custom_native(value: &str) -> Option<ThinkingLevel> {
    let wire = custom_wire(value);
    match wire.as_str() {
        "disabled" => Some(ThinkingLevel::Off),
        "on" | "enabled" => Some(ThinkingLevel::High),
        _ => ThinkingLevel::ALL
            .iter()
            .copied()
            .find(|level| level.name() == wire),
    }
}

/// The display label for a reported effort word (the
/// original's CustomReasoning.label). Public for
/// `custom_reasoning`, which labels custom levels by the
/// same rule.
pub fn custom_label(value: &str) -> String {
    let wire = custom_wire(value);
    match wire.as_str() {
        "disabled" => "Disabled".to_owned(),
        "xhigh" => "X-High".to_owned(),
        _ => {
            let mut chars = wire.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => wire,
            }
        }
    }
}

/// The router-host reasoning object for one resolution:
/// the original's routerReasoning shape. `None` when the
/// style carries nothing (NONE and AUTOMATIC).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouterReasoning {
    pub enabled: Option<bool>,
    pub max_tokens: Option<u64>,
    pub effort: Option<String>,
}

pub fn router_reasoning(resolved: &ResolvedThinking) -> Option<RouterReasoning> {
    match resolved.spec.style {
        Style::None | Style::Automatic => None,
        Style::Toggle => Some(RouterReasoning {
            enabled: Some(resolved.level != ThinkingLevel::Off),
            ..RouterReasoning::default()
        }),
        Style::Budget => {
            if resolved.level == ThinkingLevel::Off {
                Some(RouterReasoning {
                    enabled: Some(false),
                    ..RouterReasoning::default()
                })
            } else {
                Some(RouterReasoning {
                    max_tokens: resolved.budget,
                    ..RouterReasoning::default()
                })
            }
        }
        _ => Some(RouterReasoning {
            effort: resolved.effort.clone(),
            ..RouterReasoning::default()
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> ThinkingSettings {
        ThinkingSettings {
            answer_reserve_tokens: 4_096,
            default_output_tokens: 32_768,
            budget_min_default: 1_024,
            budget_max_default: 32_768,
        }
    }

    fn query(base_url: &str, model_id: &str) -> ThinkingQuery {
        ThinkingQuery {
            base_url: base_url.to_owned(),
            model_id: model_id.to_owned(),
            kind: ProviderKind::Compat,
            local: false,
            dev_entry: None,
            live_entry: None,
            max_output_tokens: 0,
        }
    }

    fn dev_entry(efforts: Option<Vec<&str>>) -> DevEntry {
        DevEntry {
            effort_values: efforts.map(|list| list.iter().map(|s| s.to_string()).collect()),
            ..DevEntry::default()
        }
    }

    #[test]
    fn stored_intent_clamps_down_with_the_notice() {
        let mut q = query("https://api.example.com/v1", "acme/chatty");
        q.dev_entry = Some(dev_entry(Some(vec!["low", "medium", "high"])));
        let resolved = resolve(&q, ThinkingLevel::XHigh, &settings());
        assert_eq!(resolved.level, ThinkingLevel::High);
        assert_eq!(resolved.requested, ThinkingLevel::XHigh);
        assert!(resolved.detail().contains("Requested X-High · Using High"));
        assert_eq!(resolved.effort.as_deref(), Some("high"));
    }

    #[test]
    fn max_and_ultra_take_the_highest_offered() {
        let mut q = query("https://api.example.com/v1", "acme/chatty");
        q.dev_entry = Some(dev_entry(Some(vec!["low", "medium"])));
        let resolved = resolve(&q, ThinkingLevel::Ultra, &settings());
        assert_eq!(resolved.level, ThinkingLevel::Medium);
    }

    #[test]
    fn off_on_a_plain_effort_spec_stays_off_when_offered() {
        let mut q = query("https://api.example.com/v1", "acme/chatty");
        q.dev_entry = Some(dev_entry(Some(vec!["none", "low", "high"])));
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert_eq!(resolved.level, ThinkingLevel::Off);
        assert_eq!(resolved.effort.as_deref(), Some("none"));
    }

    #[test]
    fn none_family_shows_its_line() {
        let q = query("https://api.anthropic.com/v1", "claude-2.1");
        let mut q = q;
        q.kind = ProviderKind::Anthropic;
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::None);
        assert_eq!(resolved.detail(), "This model has no reasoning control");
        assert!(!resolved.active());
    }

    #[test]
    fn adaptive_family_defaults_and_always_on() {
        let mut q = query("https://api.anthropic.com/v1", "claude-opus-4-6");
        q.kind = ProviderKind::Anthropic;
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert_eq!(resolved.spec.style, Style::Adaptive);
        // OFF is offered on a 4-6, so OFF stays OFF.
        assert_eq!(resolved.level, ThinkingLevel::Off);
        // Mythos carries no OFF: an OFF pick resolves to the default.
        let mut q = query("https://api.anthropic.com/v1", "claude-mythos-5");
        q.kind = ProviderKind::Anthropic;
        let resolved = resolve(&q, ThinkingLevel::Off, &settings());
        assert!(!resolved.spec.levels.contains(&ThinkingLevel::Off));
        assert_eq!(resolved.level, ThinkingLevel::High);
    }

    #[test]
    fn manual_budget_family_computes_budgets() {
        let mut q = query("https://api.anthropic.com/v1", "claude-3-7-sonnet");
        q.kind = ProviderKind::Anthropic;
        let resolved = resolve(&q, ThinkingLevel::Low, &settings());
        assert_eq!(resolved.spec.style, Style::Budget);
        assert_eq!(resolved.budget, Some(1_024));
        let resolved = resolve(&q, ThinkingLevel::Max, &settings());
        // Ceiling is the output default (32,000 in the
        // original's decimal literal) minus the reserve.
        assert_eq!(resolved.budget, Some(32_000 - 4_096));
    }

    #[test]
    fn gemini_25_pro_budget_has_no_off() {
        // The family function itself: on the compat road a
        // BUDGET spec degrades to AUTOMATIC (checked in
        // compat_budget_degrades), so read the family the
        // way for_model's tail reaches it.
        let spec = for_model(Some("gemini-2.5-pro"), Some("google"), None, &settings());
        assert_eq!(spec.style, Style::Budget);
        assert!(!spec.levels.contains(&ThinkingLevel::Off));
        assert_eq!(spec.budget_min, 128);
    }

    #[test]
    fn compat_budget_degrades_to_automatic() {
        let q = query(
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-2.5-pro",
        );
        let spec = for_provider(&q, &settings());
        assert_eq!(spec.style, Style::Automatic);
        assert_eq!(spec.output_max, Some(65_536));
    }

    #[test]
    fn local_models_get_the_toggle() {
        let mut q = query("", "qwen3.5-4b");
        q.local = true;
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Toggle);
        assert_eq!(resolved.label(), "On");
        assert_eq!(
            resolved.detail(),
            "On · This model supports thinking on or off"
        );
    }

    #[test]
    fn localhost_compat_is_automatic() {
        let q = query("http://127.0.0.1:11434/v1", "llama3.1");
        let spec = for_provider(&q, &settings());
        assert_eq!(spec.style, Style::Automatic);
    }

    #[test]
    fn reported_vocabulary_replaces_native_levels() {
        let mut q = query("https://api.example.com/v1", "acme/chatty");
        q.live_entry = Some(LiveEntry {
            reasoning: Some(true),
            reasoning_efforts: Some(vec!["low".to_owned(), "high".to_owned()]),
            default_reasoning_effort: Some("low".to_owned()),
        });
        let resolved = resolve(&q, ThinkingLevel::Medium, &settings());
        assert_eq!(resolved.spec.style, Style::Effort);
        assert_eq!(
            resolved.spec.levels,
            vec![ThinkingLevel::Low, ThinkingLevel::High]
        );
        // Medium is not offered and nothing weaker above Low
        // fits: nearest weaker offered is Low.
        assert_eq!(resolved.level, ThinkingLevel::Low);
        assert_eq!(resolved.spec.default_level, Some(ThinkingLevel::Low));
    }

    #[test]
    fn reported_reasoning_false_is_none() {
        let mut q = query("https://api.example.com/v1", "acme/plain");
        q.live_entry = Some(LiveEntry {
            reasoning: Some(false),
            ..LiveEntry::default()
        });
        let spec = for_provider(&q, &settings());
        assert_eq!(spec.style, Style::None);
    }

    #[test]
    fn kilo_auto_is_automatic() {
        // The original's kilo-auto branch copies the bare
        // AUTOMATIC spec: reasoning support stays unstated,
        // so the detail is the unverified line.
        let q = query("https://api.kilo.ai/api/gateway", "kilo-auto/free");
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Automatic);
        assert_eq!(
            resolved.detail(),
            "Reasoning support is unverified. Add a custom mapping only for settings this model supports."
        );
    }

    #[test]
    fn unknown_model_is_automatic_unverified() {
        let q = query("https://api.example.com/v1", "mystery/model-9");
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        assert_eq!(resolved.spec.style, Style::Automatic);
        assert_eq!(
            resolved.detail(),
            "Reasoning support is unverified. Add a custom mapping only for settings this model supports."
        );
    }

    #[test]
    fn budget_ceiling_below_floor_degrades_to_automatic() {
        // A tiny output cap leaves no room after the reserve.
        let mut entry = dev_entry(None);
        entry.budget_tokens = true;
        entry.budget_max = Some(64_000);
        entry.output_tokens = Some(2_048);
        let mut q = query("https://api.example.com/v1", "acme/tight");
        q.dev_entry = Some(entry);
        let spec = for_provider(&q, &settings());
        assert_eq!(spec.style, Style::Automatic);
    }

    #[test]
    fn router_reasoning_shapes() {
        // Toggle on a router host: enabled flag only.
        let mut q = query("https://openrouter.ai/api/v1", "acme/toggled");
        let mut entry = dev_entry(None);
        entry.toggle = true;
        q.dev_entry = Some(entry);
        let resolved = resolve(&q, ThinkingLevel::High, &settings());
        let rr = router_reasoning(&resolved).expect("toggle resolves");
        assert_eq!(rr.enabled, Some(true));
        // Effort on a router host: effort word only.
        let mut q = query("https://openrouter.ai/api/v1", "acme/chatty");
        q.dev_entry = Some(dev_entry(Some(vec!["low", "medium", "high"])));
        let resolved = resolve(&q, ThinkingLevel::Low, &settings());
        let rr = router_reasoning(&resolved).expect("effort resolves");
        assert_eq!(rr.effort.as_deref(), Some("low"));
    }
}

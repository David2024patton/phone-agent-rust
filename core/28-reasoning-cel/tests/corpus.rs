//! The corpus: every inherited expression shape from the
//! original's `llm/ReasoningDefaults.kt`, built exactly as
//! the original builds it, evaluated at the ladder levels
//! and at custom levels, with the expected JSON written
//! out. If the evaluator drifts from the original's
//! behavior, this file is where it shows.

use pa_reasoning_cel::{evaluate, validate};
use serde_json::{json, Map, Value};

fn check(expression: &str, level: &str, expected: Value) {
    let out = evaluate(expression, level)
        .unwrap_or_else(|e| panic!("level {level}: expected success, got {e}"));
    assert_eq!(
        Value::Object(out),
        expected,
        "level {level} on {expression}"
    );
}

fn check_err(expression: &str, level: &str) -> String {
    match evaluate(expression, level) {
        Ok(out) => panic!("level {level}: expected refusal, got {out:?}"),
        Err(e) => e.to_string(),
    }
}

/// The budget map the original's `budgetExpression` builds
/// for a spec: every enum wire name plus `on` and
/// `enabled`, each mapped by `budgetFor` (OFF is 0, MINIMAL
/// takes the floor, MAX and ULTRA take the ceiling, the
/// rest take their table value clamped into range),
/// serialized compactly and indexed by the level.
fn budget_map(budget_min: i64, budget_max: i64) -> String {
    let clamp = |v: i64| v.clamp(budget_min, budget_max);
    let entries: [(&str, i64); 10] = [
        ("disabled", 0),
        ("minimal", budget_min),
        ("low", clamp(1_024)),
        ("medium", clamp(4_096)),
        ("high", clamp(16_384)),
        ("xhigh", clamp(24_576)),
        ("max", budget_max),
        ("ultra", budget_max),
        ("on", clamp(16_384)),
        ("enabled", clamp(16_384)),
    ];
    let inner: Vec<String> = entries
        .iter()
        .map(|(k, v)| format!("\"{k}\":{v}"))
        .collect();
    format!("{{{}}}", inner.join(","))
}

fn obj(map: Map<String, Value>) -> Value {
    Value::Object(map)
}

/// Router host, BUDGET style: the disabled branch is the
/// one place the original wraps a branch in `dyn(...)`.
#[test]
fn router_budget() {
    let expr = format!(
        "reasoningLevel == \"disabled\" ? dyn({{\"reasoning\": {{\"enabled\": false}}}}) : {{\"reasoning\": {{\"max_tokens\": {}[reasoningLevel]}}}}",
        budget_map(1_024, 32_768)
    );
    check(&expr, "disabled", json!({"reasoning": {"enabled": false}}));
    check(&expr, "minimal", json!({"reasoning": {"max_tokens": 1024}}));
    check(&expr, "low", json!({"reasoning": {"max_tokens": 1024}}));
    check(&expr, "medium", json!({"reasoning": {"max_tokens": 4096}}));
    check(&expr, "high", json!({"reasoning": {"max_tokens": 16384}}));
    check(&expr, "xhigh", json!({"reasoning": {"max_tokens": 24576}}));
    check(&expr, "max", json!({"reasoning": {"max_tokens": 32768}}));
    check(&expr, "ultra", json!({"reasoning": {"max_tokens": 32768}}));
    check(&expr, "on", json!({"reasoning": {"max_tokens": 16384}}));
    check(
        &expr,
        "enabled",
        json!({"reasoning": {"max_tokens": 16384}}),
    );
    // Stored spellings reach the expression in wire form.
    check(&expr, "Off", json!({"reasoning": {"enabled": false}}));
    check(&expr, "X-High", json!({"reasoning": {"max_tokens": 24576}}));
    // A custom level with no budget entry is refused, as
    // the original's map index refuses it.
    let msg = check_err(&expr, "turbo");
    assert_eq!(msg, "Reasoning mapping: No such key: 'turbo'.");
}

/// Router host, TOGGLE style.
#[test]
fn router_toggle() {
    let expr = "{\"reasoning\": {\"enabled\": !(reasoningLevel == \"disabled\")}}";
    check(expr, "disabled", json!({"reasoning": {"enabled": false}}));
    check(expr, "high", json!({"reasoning": {"enabled": true}}));
    check(expr, "on", json!({"reasoning": {"enabled": true}}));
}

/// Router host, every other style (the effort shape).
#[test]
fn router_effort() {
    let expr = "reasoningLevel in [\"on\", \"enabled\"] ? {\"reasoning\": {\"enabled\": true}} : {\"reasoning\": {\"effort\": reasoningLevel == \"disabled\" ? \"none\" : reasoningLevel}}";
    check(expr, "on", json!({"reasoning": {"enabled": true}}));
    check(expr, "enabled", json!({"reasoning": {"enabled": true}}));
    check(expr, "disabled", json!({"reasoning": {"effort": "none"}}));
    check(expr, "low", json!({"reasoning": {"effort": "low"}}));
    check(expr, "xhigh", json!({"reasoning": {"effort": "xhigh"}}));
    check(expr, "turbo", json!({"reasoning": {"effort": "turbo"}}));
    check(expr, " X-HIGH ", json!({"reasoning": {"effort": "xhigh"}}));
    check(expr, "none", json!({"reasoning": {"effort": "none"}}));
}

/// OpenAI-compat with a toggle field, TOGGLE style.
#[test]
fn compat_toggle() {
    let expr = "reasoningLevel == \"disabled\" ? {\"thinking\": {\"type\": \"disabled\"}} : {\"thinking\": {\"type\": \"enabled\"}}";
    check(expr, "disabled", json!({"thinking": {"type": "disabled"}}));
    check(expr, "high", json!({"thinking": {"type": "enabled"}}));
}

/// OpenAI-compat with a toggle field, graded style, Z.ai
/// extras (`clear_thinking: false` rides the on object).
#[test]
fn compat_toggle_graded_zai() {
    let expr = "reasoningLevel == \"disabled\" ? {\"thinking\": {\"type\": \"disabled\"}} : reasoningLevel in [\"on\", \"enabled\"] ? {\"thinking\": {\"type\": \"enabled\", \"clear_thinking\": false}} : {\"thinking\": {\"type\": \"enabled\", \"clear_thinking\": false}, \"reasoning_effort\": reasoningLevel}";
    check(expr, "disabled", json!({"thinking": {"type": "disabled"}}));
    check(
        expr,
        "on",
        json!({"thinking": {"type": "enabled", "clear_thinking": false}}),
    );
    check(
        expr,
        "high",
        json!({"thinking": {"type": "enabled", "clear_thinking": false}, "reasoning_effort": "high"}),
    );
}

/// OpenAI-compat with a toggle field, graded style,
/// Moonshot kimi-k2.6 extras (`keep: "all"`).
#[test]
fn compat_toggle_graded_moonshot() {
    let expr = "reasoningLevel == \"disabled\" ? {\"thinking\": {\"type\": \"disabled\"}} : reasoningLevel in [\"on\", \"enabled\"] ? {\"thinking\": {\"type\": \"enabled\", \"keep\": \"all\"}} : {\"thinking\": {\"type\": \"enabled\", \"keep\": \"all\"}, \"reasoning_effort\": reasoningLevel}";
    check(
        expr,
        "medium",
        json!({"thinking": {"type": "enabled", "keep": "all"}, "reasoning_effort": "medium"}),
    );
}

/// OpenAI-compat without a toggle field, graded style.
#[test]
fn compat_plain_effort() {
    let expr = "reasoningLevel in [\"on\", \"enabled\"] ? {} : {\"reasoning_effort\": reasoningLevel == \"disabled\" ? \"none\" : reasoningLevel}";
    check(expr, "on", obj(Map::new()));
    check(expr, "disabled", json!({"reasoning_effort": "none"}));
    check(expr, "medium", json!({"reasoning_effort": "medium"}));
}

/// OpenAI Responses wire shape.
#[test]
fn responses() {
    let expr = "reasoningLevel in [\"on\", \"enabled\"] ? {} : reasoningLevel == \"disabled\" ? {\"reasoning\": {\"effort\": \"none\"}} : {\"reasoning\": {\"effort\": reasoningLevel, \"summary\": \"auto\"}, \"include\": [\"reasoning.encrypted_content\"]}";
    check(expr, "on", obj(Map::new()));
    check(expr, "disabled", json!({"reasoning": {"effort": "none"}}));
    check(
        expr,
        "high",
        json!({"reasoning": {"effort": "high", "summary": "auto"}, "include": ["reasoning.encrypted_content"]}),
    );
}

/// Anthropic adaptive for a Claude model: type adaptive,
/// display summarized.
#[test]
fn anthropic_adaptive_claude() {
    let expr = "reasoningLevel == \"disabled\" ? {\"thinking\": {\"type\": \"disabled\"}} : reasoningLevel in [\"on\", \"enabled\"] ? {\"thinking\": {\"type\": \"adaptive\", \"display\": \"summarized\"}} : {\"thinking\": {\"type\": \"adaptive\", \"display\": \"summarized\"}, \"output_config\": {\"effort\": reasoningLevel}}";
    check(expr, "disabled", json!({"thinking": {"type": "disabled"}}));
    check(
        expr,
        "on",
        json!({"thinking": {"type": "adaptive", "display": "summarized"}}),
    );
    check(
        expr,
        "high",
        json!({"thinking": {"type": "adaptive", "display": "summarized"}, "output_config": {"effort": "high"}}),
    );
}

/// Anthropic adaptive served by the deepseek key: the
/// thinking type is `enabled`, not `adaptive`.
#[test]
fn anthropic_adaptive_deepseek_key() {
    let expr = "reasoningLevel == \"disabled\" ? {\"thinking\": {\"type\": \"disabled\"}} : reasoningLevel in [\"on\", \"enabled\"] ? {\"thinking\": {\"type\": \"enabled\", \"display\": \"summarized\"}} : {\"thinking\": {\"type\": \"enabled\", \"display\": \"summarized\"}, \"output_config\": {\"effort\": reasoningLevel}}";
    check(
        expr,
        "on",
        json!({"thinking": {"type": "enabled", "display": "summarized"}}),
    );
}

/// Anthropic adaptive for a non-Claude model: no display
/// field at all.
#[test]
fn anthropic_adaptive_no_display() {
    let expr = "reasoningLevel == \"disabled\" ? {\"thinking\": {\"type\": \"disabled\"}} : reasoningLevel in [\"on\", \"enabled\"] ? {\"thinking\": {\"type\": \"adaptive\"}} : {\"thinking\": {\"type\": \"adaptive\"}, \"output_config\": {\"effort\": reasoningLevel}}";
    check(expr, "on", json!({"thinking": {"type": "adaptive"}}));
}

/// Anthropic BUDGET style, spec max 28,672 (an output cap
/// of 32,768 minus the 4,096 answer reserve).
#[test]
fn anthropic_budget() {
    let expr = format!(
        "reasoningLevel == \"disabled\" ? {{\"thinking\": {{\"type\": \"disabled\"}}}} : {{\"thinking\": {{\"type\": \"enabled\", \"budget_tokens\": {}[reasoningLevel]}}}}",
        budget_map(1_024, 28_672)
    );
    check(&expr, "disabled", json!({"thinking": {"type": "disabled"}}));
    check(
        &expr,
        "minimal",
        json!({"thinking": {"type": "enabled", "budget_tokens": 1024}}),
    );
    check(
        &expr,
        "medium",
        json!({"thinking": {"type": "enabled", "budget_tokens": 4096}}),
    );
    check(
        &expr,
        "max",
        json!({"thinking": {"type": "enabled", "budget_tokens": 28672}}),
    );
}

/// Gemini BUDGET style for a Pro model: floor 128.
#[test]
fn gemini_budget() {
    let expr = format!(
        "{{\"generationConfig\": {{\"thinkingConfig\": {{\"thinkingBudget\": {}[reasoningLevel], \"includeThoughts\": !(reasoningLevel == \"disabled\")}}}}}}",
        budget_map(128, 32_768)
    );
    check(
        &expr,
        "minimal",
        json!({"generationConfig": {"thinkingConfig": {"thinkingBudget": 128, "includeThoughts": true}}}),
    );
    check(
        &expr,
        "disabled",
        json!({"generationConfig": {"thinkingConfig": {"thinkingBudget": 0, "includeThoughts": false}}}),
    );
    check(
        &expr,
        "max",
        json!({"generationConfig": {"thinkingConfig": {"thinkingBudget": 32768, "includeThoughts": true}}}),
    );
}

/// Gemini effort style.
#[test]
fn gemini_effort() {
    let expr = "reasoningLevel in [\"on\", \"enabled\"] ? {} : {\"generationConfig\": {\"thinkingConfig\": {\"thinkingLevel\": reasoningLevel, \"includeThoughts\": true}}}";
    check(expr, "on", obj(Map::new()));
    check(
        expr,
        "low",
        json!({"generationConfig": {"thinkingConfig": {"thinkingLevel": "low", "includeThoughts": true}}}),
    );
}

/// A user-written mapping of the shape the plan's R5
/// proof drive uses, kept here so the shape is pinned
/// before the editor exists.
#[test]
fn user_mapping_from_the_r5_drive() {
    let expr = "reasoningLevel == \"disabled\" ? {\"reasoning\": {\"exclude\": true}} : {\"reasoning_effort\": reasoningLevel}";
    check(expr, "disabled", json!({"reasoning": {"exclude": true}}));
    check(expr, "high", json!({"reasoning_effort": "high"}));
}

/// Validation evaluates against every configured level:
/// a level the expression cannot serve refuses the whole
/// validation, and a parse failure refuses it too.
#[test]
fn validate_covers_every_level() {
    let expr = format!(
        "reasoningLevel == \"disabled\" ? dyn({{\"reasoning\": {{\"enabled\": false}}}}) : {{\"reasoning\": {{\"max_tokens\": {}[reasoningLevel]}}}}",
        budget_map(1_024, 32_768)
    );
    assert!(validate(&expr, &["Off", "Low", "High", "X-High", "Max"]).is_ok());
    let msg = match validate(&expr, &["low", "turbo"]) {
        Ok(()) => panic!("expected refusal for the turbo level"),
        Err(e) => e.to_string(),
    };
    assert_eq!(msg, "Reasoning mapping: No such key: 'turbo'.");
    assert!(validate("reasoningLevel ==", &["high"]).is_err());
    let effort = "reasoningLevel in [\"on\", \"enabled\"] ? {\"reasoning\": {\"enabled\": true}} : {\"reasoning\": {\"effort\": reasoningLevel}}";
    assert!(validate(effort, &["disabled", "on", "turbo"]).is_ok());
}

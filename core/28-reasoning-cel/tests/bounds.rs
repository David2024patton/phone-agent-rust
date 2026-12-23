//! The bounds, each pinned at its edge and one past it,
//! plus the conversion refusals with the original's exact
//! wording. The surfaced error is always
//! `Reasoning mapping: ` plus the inner reason.

use pa_reasoning_cel::{evaluate, evaluate_with_bounds, Bounds};

fn err_text(expression: &str, level: &str) -> String {
    match evaluate(expression, level) {
        Ok(out) => panic!("expected refusal, got {out:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn expression_length_at_and_past_the_cap() {
    // `{"a": "` is 7 chars and `"}` is 2, so the padding
    // fixes the total exactly.
    let at_cap = format!("{{\"a\": \"{}\"}}", "x".repeat(8_192 - 9));
    assert_eq!(at_cap.chars().count(), 8_192);
    let out = evaluate(&at_cap, "high").expect("at the cap evaluates");
    assert_eq!(out["a"].as_str().map(str::len), Some(8_192 - 9));

    let past_cap = format!("{{\"a\": \"{}\"}}", "x".repeat(8_193 - 9));
    assert_eq!(past_cap.chars().count(), 8_193);
    assert_eq!(
        err_text(&past_cap, "high"),
        "Reasoning mapping: Mapping must be at most 8,192 characters."
    );
}

#[test]
fn expression_length_counts_utf16_units_too() {
    // 4,100 emoji are 4,100 code points but 8,200 UTF-16
    // units: inside the code point cap, past the UTF-16
    // cap, refused exactly as the original's Kotlin
    // String.length gate refuses it.
    let expr = format!("{{\"a\": \"{}\"}}", "\u{1f600}".repeat(4_100));
    assert!(expr.chars().count() <= 8_192);
    assert!(expr.encode_utf16().count() > 8_192);
    assert_eq!(
        err_text(&expr, "high"),
        "Reasoning mapping: Mapping must be at most 8,192 characters."
    );
}

#[test]
fn parse_depth_at_and_past_the_cap() {
    // The map value is one nested position; each paren is
    // one more. 63 parens put the literal at depth 64.
    let at_cap = format!("{{\"a\": {}1{}}}", "(".repeat(63), ")".repeat(63));
    let out = evaluate(&at_cap, "high").expect("at the cap evaluates");
    assert_eq!(out["a"], serde_json::json!(1));

    let past_cap = format!("{{\"a\": {}1{}}}", "(".repeat(64), ")".repeat(64));
    assert_eq!(
        err_text(&past_cap, "high"),
        "Reasoning mapping: Expression is nested too deeply."
    );
}

#[test]
fn parse_nodes_at_and_past_the_cap() {
    // Nodes: the map (1), its key (1), the list (1), and
    // one per integer. 2,045 integers make exactly 2,048.
    let at_cap = format!("{{\"a\": [{}1]}}", "1,".repeat(2_044));
    let out = evaluate(&at_cap, "high").expect("at the cap evaluates");
    assert_eq!(out["a"].as_array().map(Vec::len), Some(2_045));

    let past_cap = format!("{{\"a\": [{}1]}}", "1,".repeat(2_045));
    assert_eq!(
        err_text(&past_cap, "high"),
        "Reasoning mapping: Expression has too many parts."
    );
}

#[test]
fn result_depth_at_and_past_the_cap() {
    // A scalar inside L maps converts at depth L.
    let nest = |levels: usize| {
        let mut expr = "1".to_string();
        for _ in 0..levels {
            expr = format!("{{\"a\": {expr}}}");
        }
        expr
    };
    assert!(evaluate(&nest(32), "high").is_ok());
    assert_eq!(
        err_text(&nest(33), "high"),
        "Reasoning mapping: Mapping result is too deeply nested."
    );
}

#[test]
fn result_size_bound_bites_at_the_seam() {
    // Subset expressions cannot amplify a result past the
    // default 32,768 (no comprehensions, no shared
    // references), so the size check is pinned at its seam
    // with a tightened bound over the same code path.
    let expr = "{\"reasoning\": {\"effort\": \"high\"}}";
    let out = evaluate(expr, "high").expect("default bounds");
    let serialized = serde_json::to_string(&serde_json::Value::Object(out)).unwrap();
    let exact = Bounds {
        max_result_chars: serialized.encode_utf16().count(),
        ..Bounds::default()
    };
    assert!(evaluate_with_bounds(expr, "high", &exact).is_ok());
    let under = Bounds {
        max_result_chars: serialized.encode_utf16().count() - 1,
        ..Bounds::default()
    };
    match evaluate_with_bounds(expr, "high", &under) {
        Ok(_) => panic!("expected the size refusal"),
        Err(e) => assert_eq!(
            e.to_string(),
            "Reasoning mapping: Mapping result is too large."
        ),
    }
}

#[test]
fn conversion_refusals_carry_the_originals_words() {
    assert_eq!(
        err_text("{\"a\": 1e999}", "high"),
        "Reasoning mapping: JSON numbers must be finite."
    );
    assert_eq!(
        err_text("{\"a\": 1e308 * 10.0}", "high"),
        "Reasoning mapping: JSON numbers must be finite."
    );
    assert_eq!(
        err_text("{1: \"a\"}", "high"),
        "Reasoning mapping: JSON object keys must be strings."
    );
    assert_eq!(
        err_text("{\"a\": b\"x\"}", "high"),
        "Reasoning mapping: Mapping must contain only JSON values."
    );
}

#[test]
fn non_object_results_are_refused() {
    for expr in ["\"hello\"", "[1, 2]", "42", "reasoningLevel", "true"] {
        assert_eq!(
            err_text(expr, "high"),
            "Reasoning mapping: The CEL expression must return a JSON object.",
            "expression {expr}"
        );
    }
}

#[test]
fn long_inner_errors_are_cut_to_the_error_bound() {
    let expr = format!(
        "{{\"reasoning\": {{\"max_tokens\": {}[reasoningLevel]}}}}",
        "{\"disabled\":0}"
    );
    let level = "x".repeat(600);
    let msg = err_text(&expr, &level);
    let prefix = "Reasoning mapping: ";
    assert!(msg.starts_with(prefix));
    assert_eq!(msg.chars().count(), prefix.chars().count() + 500);
}

#[test]
fn comprehensions_and_regex_are_outside_the_language() {
    // Neither feature exists in the subset, so their
    // bounds (1,000 iterations, 1,000 program size) hold
    // by construction: the expressions are refused, never
    // evaluated loosely.
    assert!(evaluate("{\"a\": [1, 2, 3].map(x, x)}", "high").is_err());
    assert!(evaluate("{\"a\": [1, 2, 3].exists(x, x > 1)}", "high").is_err());
    assert!(evaluate("{\"a\": reasoningLevel.matches(\"^h\")}", "high").is_err());
}

#[test]
fn unknown_names_and_functions_are_refused() {
    assert_eq!(
        err_text("{\"a\": foo}", "high"),
        "Reasoning mapping: Unknown name 'foo'."
    );
    assert_eq!(
        err_text("{\"a\": abs(1)}", "high"),
        "Reasoning mapping: Unknown function 'abs'."
    );
}

#[test]
fn deep_nesting_is_refused_not_crashed() {
    // 4,000 parens fit the length cap and must meet the
    // depth refusal, not the stack.
    let expr = format!("{}1{}", "(".repeat(4_000), ")".repeat(4_000));
    assert!(expr.chars().count() <= 8_192);
    assert_eq!(
        err_text(&expr, "high"),
        "Reasoning mapping: Expression is nested too deeply."
    );
}

//! The overflow module's tests: the original's
//! ContextOverflowTest cases ported one for one, plus
//! the floor, the notice strings, and the formatter.

use super::*;
use pa_config::Settings;

fn settings() -> Settings {
    Settings::default()
}

const GATEWAY: &str = "HTTP 400: {\"error\":{\"message\":\"This model's maximum context length is 198000 tokens. Your messages are about 197589 tokens. Shorten the conversation.\",\"type\":\"invalid_request_error\",\"code\":\"context_length_exceeded\",\"param\":\"messages\",\"estimated_tokens\":197589,\"max_input_tokens\":197488}}";

#[test]
fn gateway_error_gives_the_input_window_and_its_own_count() {
    assert!(is_overflow(Some(GATEWAY)));
    assert_eq!(reported_limit(Some(GATEWAY), &settings()), Some(197_488));
    assert_eq!(reported_tokens(Some(GATEWAY)), Some(197_589));
}

#[test]
fn common_provider_wordings_are_recognised() {
    let s = settings();
    assert_eq!(
        reported_limit(
            Some("This model's maximum context length is 128000 tokens. However, you requested 130000 tokens."),
            &s
        ),
        Some(128_000)
    );
    assert_eq!(
        reported_tokens(Some(
            "This model's maximum context length is 128000 tokens. However, you requested 130000 tokens."
        )),
        Some(130_000)
    );
    assert_eq!(
        reported_limit(
            Some("prompt is too long: 210345 tokens > 200000 maximum"),
            &s
        ),
        Some(200_000)
    );
    assert_eq!(
        reported_tokens(Some("prompt is too long: 210345 tokens > 200000 maximum")),
        Some(210_345)
    );
    assert_eq!(
        reported_limit(
            Some("The input token count (1100000) exceeds the maximum number of tokens allowed (1048576)."),
            &s
        ),
        Some(1_048_576)
    );
    assert_eq!(
        reported_limit(
            Some(
                "the request exceeds the available context size (32768 tokens), try increasing it"
            ),
            &s
        ),
        Some(32_768)
    );
}

#[test]
fn overflow_without_a_number_is_still_recognised() {
    assert!(is_overflow(Some("Input is too long for requested model.")));
    assert_eq!(
        reported_limit(Some("Input is too long for requested model."), &settings()),
        None
    );
}

#[test]
fn rate_limits_and_unrelated_errors_are_not_overflow() {
    assert!(!is_overflow(Some(
        "Rate limit reached: too many tokens per minute (TPM). Limit 200000"
    )));
    assert!(!is_overflow(Some("HTTP 401: invalid api key")));
    assert!(!is_overflow(None));
    assert!(!is_overflow(Some("")));
    assert!(!is_overflow(Some("   ")));
}

#[test]
fn a_limit_below_the_floor_is_not_learned() {
    // The floor is the named setting (default 4096): a
    // smaller named number is more likely a reply cap.
    assert_eq!(
        reported_limit(Some("maximum context length is 2048 tokens"), &settings()),
        None
    );
    assert_eq!(
        reported_limit(Some("maximum context length is 4096 tokens"), &settings()),
        Some(4096)
    );
}

#[test]
fn a_rejection_lowers_the_budget_forces_compaction_and_caps_at_two() {
    let s = settings();
    let mut budget = ContextBudget::new(1_000_000);
    assert!(budget.recover(Some(GATEWAY), 150_000, "gw|gemini", &s));
    assert_eq!(budget.limit, 197_488);
    assert_eq!(budget.recovery.learned, Some(197_488));
    assert_eq!(budget.recovery.key, "gw|gemini");
    assert!(budget.recovery.force_compaction);
    // The server counted more than the estimate, so the
    // trigger moves down by that much.
    assert_eq!(budget.recovery.scaled(197_589), 150_000);
    budget.settle();
    assert!(!budget.recovery.force_compaction);
    assert!(budget.recover(Some(GATEWAY), 150_000, "gw|gemini", &s));
    assert!(!budget.recover(Some(GATEWAY), 150_000, "gw|gemini", &s));
}

#[test]
fn other_failures_leave_the_budget_alone() {
    let s = settings();
    let mut budget = ContextBudget::new(200_000);
    assert!(!budget.recover(Some("HTTP 500: upstream error"), 10_000, "k", &s));
    assert!(!budget.recover(None, 10_000, "k", &s));
    assert_eq!(budget.limit, 200_000);
}

#[test]
fn a_named_window_above_the_budget_is_not_learned() {
    let s = settings();
    let mut budget = ContextBudget::new(128_000);
    assert!(budget.recover(Some(GATEWAY), 0, "k", &s));
    assert_eq!(budget.limit, 128_000);
    assert_eq!(budget.recovery.learned, None);
}

#[test]
fn the_scale_only_grows_and_is_capped() {
    let s = settings();
    let r = Recovery::default();
    // Counted ten times the estimate: the scale caps at
    // the named maximum (default 4.0).
    let next = r
        .after(
            Some("prompt is too long: 100000 tokens > 90000 maximum"),
            900_000,
            10_000,
            "k",
            &s,
        )
        .unwrap();
    assert_eq!(next.estimate_scale, 4.0);
    assert_eq!(next.scaled(8000), 2000);
    // A later smaller gap never shrinks the scale.
    let next2 = next
        .after(
            Some("prompt is too long: 11000 tokens > 9000 maximum"),
            900_000,
            10_000,
            "k",
            &s,
        )
        .unwrap();
    assert_eq!(next2.estimate_scale, 4.0);
    // No counted figure, or a counted figure below the
    // estimate, leaves the scale at 1.0.
    let plain = Recovery::default()
        .after(
            Some("Input is too long for requested model."),
            900_000,
            10_000,
            "k",
            &s,
        )
        .unwrap();
    assert_eq!(plain.estimate_scale, 1.0);
}

#[test]
fn notice_strings_match_the_original() {
    let learned = Recovery {
        learned: Some(32768),
        ..Recovery::default()
    };
    assert_eq!(
        learned.notice(),
        "The provider accepts at most 32.8K tokens of context for this model. Compacting earlier messages and sending again."
    );
    let plain = Recovery::default();
    assert_eq!(
        plain.notice(),
        "The provider said the conversation is too long for this model. Compacting earlier messages and sending again."
    );
}

#[test]
fn token_count_formatting_matches_the_original() {
    assert_eq!(format_token_count(0), "0");
    assert_eq!(format_token_count(999), "999");
    assert_eq!(format_token_count(1000), "1K");
    assert_eq!(format_token_count(32768), "32.8K");
    assert_eq!(format_token_count(128_000), "128K");
    assert_eq!(format_token_count(1_500_000), "1.5M");
    assert_eq!(format_token_count(2_000_000_000), "2B");
}

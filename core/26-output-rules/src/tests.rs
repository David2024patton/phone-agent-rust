//! Tests for the output rules, drawn from real slips:
//! model replies and run summaries that reached the
//! phone carrying em dashes in their prose while the
//! code and links inside them were fine as written.
//!
//! The em dash characters below are test inputs, the
//! subject under test, not prose of this file.

use crate::filter::{filter_assistant_text, filter_assistant_text_with_log};
use crate::rules::OutputRules;

/// Both switches on: the shipped defaults.
fn on() -> OutputRules {
    OutputRules::default()
}

#[test]
fn run_summary_prose_dashes_render_clean() {
    // (a) A run summary in the shape of the replies of
    // 2026-12-22: em dashes as clause separators and a
    // double hyphen doing the same job.
    let input = "Explored the workspace — found 3 files — and summarized them -- all done";
    let expected = "Explored the workspace, found 3 files, and summarized them, all done";
    assert_eq!(filter_assistant_text(input, &on()), expected);
}

#[test]
fn spec_example_spaced_dashes_become_commas() {
    let input = "The result — as expected — was clean";
    let expected = "The result, as expected, was clean";
    assert_eq!(filter_assistant_text(input, &on()), expected);
}

#[test]
fn fenced_code_block_is_byte_identical() {
    // (b) The block carries a double hyphen flag and
    // an em dash in a comment; only the prose around
    // it is cleaned.
    let block = "```sh\nrm --force old.log # faster — really\n```";
    let input = format!("Ran the cleanup — carefully.\n\n{block}\n\nDone — all clean");
    let expected = format!("Ran the cleanup, carefully.\n\n{block}\n\nDone, all clean");
    let out = filter_assistant_text(&input, &on());
    assert_eq!(out, expected);
    assert!(out.contains(block));
}

#[test]
fn tilde_fence_block_is_byte_identical() {
    let block = "~~~\nwait -- then go — now\n~~~";
    let input = format!("Before — one.\n\n{block}\n\nAfter — two.");
    let expected = format!("Before, one.\n\n{block}\n\nAfter, two.");
    assert_eq!(filter_assistant_text(&input, &on()), expected);
}

#[test]
fn inline_code_url_and_link_target_are_byte_identical() {
    // (c) Inline code with a double hyphen flag, a URL
    // holding a double hyphen and an em dash in a path
    // segment, and a link target with a double hyphen:
    // all byte-identical while the prose is cleaned.
    let input = "Use `--force` when needed — see https://example.com/a--b/segment—x \
                 and [the guide](https://example.com/g--1) — it helps";
    let expected = "Use `--force` when needed, see https://example.com/a--b/segment—x \
                    and [the guide](https://example.com/g--1), it helps";
    assert_eq!(filter_assistant_text(input, &on()), expected);
}

#[test]
fn double_hyphens_in_prose_become_commas() {
    // (d) Spaced and unspaced double hyphens.
    assert_eq!(
        filter_assistant_text("The build -- finally -- passed", &on()),
        "The build, finally, passed"
    );
    assert_eq!(
        filter_assistant_text("It was a quick fix--the tests passed", &on()),
        "It was a quick fix, the tests passed"
    );
}

#[test]
fn dash_at_end_of_paragraph_becomes_period() {
    // (e) A trailing dash at a paragraph break and at
    // the end of the text.
    assert_eq!(
        filter_assistant_text("He paused —\n\nThen he left.", &on()),
        "He paused.\n\nThen he left."
    );
    assert_eq!(filter_assistant_text("All done —", &on()), "All done.");
    // No second period when the sentence already ends
    // in terminal punctuation.
    assert_eq!(filter_assistant_text("All done. —", &on()), "All done.");
}

#[test]
fn switches_off_return_input_byte_identical() {
    // (f) The master switch off, and the rule switch
    // off with the master on: the pre-phase behavior,
    // byte for byte.
    let input = "Explored the workspace — found 3 files -- all done —";
    let master_off = OutputRules {
        output_rules_enabled: false,
        output_rule_no_em_dash: true,
    };
    assert_eq!(filter_assistant_text(input, &master_off), input);
    let rule_off = OutputRules {
        output_rules_enabled: true,
        output_rule_no_em_dash: false,
    };
    assert_eq!(filter_assistant_text(input, &rule_off), input);
}

#[test]
fn hyphenated_words_and_numbers_are_untouched() {
    // (g) Single hyphens are never the rule's business:
    // hyphenated words, a range, a negative number, and
    // a Unicode minus sign all pass through.
    let input = "A well-known, state-of-the-art result: 3-4 days, -5 degrees, delta −5.";
    assert_eq!(filter_assistant_text(input, &on()), input);
}

#[test]
fn file_paths_in_prose_are_untouched() {
    let input = "Wrote /data/app/settings.json and core/01-config/src/settings.rs — then stopped";
    let expected = "Wrote /data/app/settings.json and core/01-config/src/settings.rs, then stopped";
    assert_eq!(filter_assistant_text(input, &on()), expected);
    let home = "Open ~/notes/today.md — it lists the steps";
    assert_eq!(
        filter_assistant_text(home, &on()),
        "Open ~/notes/today.md, it lists the steps"
    );
}

#[test]
fn rule_line_and_leading_dash_survive_shape() {
    // Three or more hyphens are markdown structure.
    let input = "Above the line\n\n---\n\nBelow — the line";
    let expected = "Above the line\n\n---\n\nBelow, the line";
    assert_eq!(filter_assistant_text(input, &on()), expected);
}

#[test]
fn diagnostics_log_reports_the_rewrite_count() {
    // The log callback is a plain Fn, so the sink is a
    // RefCell, the shape a shared diagnostics log has.
    let lines = std::cell::RefCell::new(Vec::new());
    let out = filter_assistant_text_with_log("One — two -- three", &on(), &|line| {
        lines.borrow_mut().push(line.to_owned())
    });
    assert_eq!(out, "One, two, three");
    let lines = lines.borrow();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains('2'), "log line: {}", lines[0]);
    drop(lines);
    // A clean pass logs nothing.
    let lines = std::cell::RefCell::new(Vec::new());
    let _ = filter_assistant_text_with_log("Clean text.", &on(), &|line| {
        lines.borrow_mut().push(line.to_owned())
    });
    assert!(lines.borrow().is_empty());
}

#[test]
fn empty_and_dash_free_text_pass_through() {
    assert_eq!(filter_assistant_text("", &on()), "");
    assert_eq!(
        filter_assistant_text("Nothing to fix here.", &on()),
        "Nothing to fix here."
    );
}

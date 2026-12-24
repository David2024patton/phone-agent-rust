//! Fuzz-style property tests, hand-rolled and
//! deterministic (a fixed-seed xorshift, no extra
//! dependencies): hostile and random inputs must always
//! come back as a value or a plain refusal, never a
//! panic, and evaluation of anything the parser accepts
//! terminates because the tree is bounded by
//! construction.

use pa_reasoning_cel::evaluate;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const FRAGMENTS: &[&str] = &[
    "reasoningLevel",
    "\"disabled\"",
    "\"high\"",
    "\"on\"",
    "\"a\"",
    "==",
    "!=",
    "?",
    ":",
    "{",
    "}",
    "[",
    "]",
    "(",
    ")",
    ",",
    "1",
    "42",
    "true",
    "false",
    "null",
    "!",
    "in",
    "&&",
    "||",
    "+",
    "-",
    "*",
    "/",
    "%",
    "<",
    ">",
    "dyn(",
    "size(",
    ".",
    "contains(",
    "\"reasoning\"",
    "\"effort\"",
    "b\"x\"",
    "'single'",
    "0x1f",
    "1.5",
    "2u",
    "//comment\n",
    "\\",
    "\u{1f600}",
];

const LEVELS: &[&str] = &[
    "disabled", "minimal", "low", "medium", "high", "xhigh", "max", "ultra", "on", "enabled",
    "turbo", "Off", "X-High", "",
];

#[test]
fn random_token_soup_never_panics() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..3_000 {
        let len = 1 + rng.below(40);
        let mut expr = String::new();
        for _ in 0..len {
            expr.push_str(rng.pick(FRAGMENTS));
            expr.push(' ');
        }
        let level = rng.pick(LEVELS);
        // Ok and Err are both acceptable outcomes; a
        // panic fails the test.
        let _ = evaluate(&expr, level);
    }
}

#[test]
fn random_bytes_never_panic() {
    let mut rng = Rng(0x1234_5678_9abc_def0);
    for _ in 0..500 {
        let len = rng.below(200);
        let bytes: Vec<u8> = (0..len).map(|_| (rng.next() & 0xff) as u8).collect();
        let expr = String::from_utf8_lossy(&bytes).into_owned();
        let _ = evaluate(&expr, "high");
    }
}

#[test]
fn random_nesting_never_panics_and_never_evaluates_unbounded() {
    let mut rng = Rng(0xdead_beef_cafe_f00d);
    for _ in 0..300 {
        // Build a nested structure whose depth is up to
        // twice the parse cap, out of short tokens so it
        // stays inside the length cap.
        let depth = rng.below(130);
        let mut expr = String::new();
        let opener = rng.pick(&["(", "[", "{\"a\": "]);
        for _ in 0..depth {
            expr.push_str(opener);
        }
        expr.push('1');
        let closer = match opener {
            "(" => ")",
            "[" => "]",
            _ => "}",
        };
        for _ in 0..depth {
            expr.push_str(closer);
        }
        if expr.chars().count() > 8_192 {
            continue;
        }
        let out = evaluate(&expr, "high");
        if depth > 64 {
            assert!(out.is_err(), "depth {depth} must be refused");
        }
    }
}

#[test]
fn accepted_expressions_are_deterministic() {
    // The evaluator has no clock, randomness, or external
    // state: the same input gives the same output, cache
    // or no cache.
    let expr = "reasoningLevel in [\"on\", \"enabled\"] ? {\"reasoning\": {\"enabled\": true}} : {\"reasoning\": {\"effort\": reasoningLevel}}";
    let first = evaluate(expr, "high").expect("evaluates");
    for _ in 0..50 {
        assert_eq!(evaluate(expr, "high").expect("evaluates"), first);
    }
}

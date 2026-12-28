//! Level name normalization: the wire form of a reasoning
//! level name.
//!
//! A port of the original's `CustomReasoning.wire`
//! (`agent/CustomReasoning.kt`): trim, lowercase, collapse
//! every run of whitespace, underscore, and hyphen into a
//! single space, then fold the known spellings: `off`,
//! `none`, and `disabled` become `disabled`; the X-High
//! spellings (`x high`, `x highest`, `xhighest`,
//! `extra high`, `extra highest`) become `xhigh`. The
//! evaluator binds `reasoningLevel` to the wire form of the
//! level it is handed, exactly as the original's evaluate
//! does, so a stored pick of `X-High`, `x_high`, or
//! `EXTRA HIGH` all reach the expression as `xhigh`.

/// The wire form of a level name.
pub fn wire_level(level: &str) -> String {
    // Kotlin `trim()` removes leading and trailing chars at
    // or below U+0020; match that rather than Unicode trim.
    let trimmed = level.trim_matches(|c: char| c <= ' ');
    let lowered = trimmed.to_lowercase();
    let mut collapsed = String::with_capacity(lowered.len());
    let mut in_run = false;
    for c in lowered.chars() {
        // The original's run class is the regex `[\s_-]`,
        // where `\s` is the Java set: space, tab, newline,
        // vertical tab, form feed, carriage return.
        if matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '_' | '-') {
            if !in_run {
                collapsed.push(' ');
                in_run = true;
            }
        } else {
            collapsed.push(c);
            in_run = false;
        }
    }
    match collapsed.as_str() {
        "off" | "none" | "disabled" => "disabled".to_string(),
        "x high" | "x highest" | "xhighest" | "extra high" | "extra highest" => "xhigh".to_string(),
        _ => collapsed,
    }
}

#[cfg(test)]
mod tests {
    use super::wire_level;

    #[test]
    fn folds_the_off_spellings() {
        assert_eq!(wire_level("Off"), "disabled");
        assert_eq!(wire_level("off"), "disabled");
        assert_eq!(wire_level("NONE"), "disabled");
        assert_eq!(wire_level(" disabled "), "disabled");
    }

    #[test]
    fn folds_the_xhigh_spellings() {
        assert_eq!(wire_level("X-High"), "xhigh");
        assert_eq!(wire_level("x_high"), "xhigh");
        assert_eq!(wire_level("xhighest"), "xhigh");
        assert_eq!(wire_level("EXTRA HIGH"), "xhigh");
        assert_eq!(wire_level("extra  highest"), "xhigh");
        assert_eq!(wire_level("x high"), "xhigh");
    }

    #[test]
    fn passes_other_names_through_collapsed() {
        assert_eq!(wire_level("High"), "high");
        assert_eq!(wire_level("on"), "on");
        assert_eq!(wire_level("enabled"), "enabled");
        assert_eq!(wire_level("Turbo Mode"), "turbo mode");
        assert_eq!(wire_level("ultra"), "ultra");
    }
}

//! The token count rendering the overflow notice uses:
//! the original's formatTokenCount (ui/common/UiFormat.kt),
//! copied one for one. Below 1000 the plain number; at
//! 1000 and above one decimal with a K, M, or B suffix,
//! with a trailing ".0" dropped ("32K", not "32.0K").
//! The original formats with Java's String.format, which
//! rounds half up; the rounding here matches it instead
//! of Rust's round-half-to-even float formatting.

fn one_decimal(value: f64, suffix: &str) -> String {
    let scaled = (value * 10.0 + 0.5).floor() / 10.0;
    let text = format!("{scaled:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    format!("{text}{suffix}")
}

/// Render a token count the way the original does:
/// 999 stays "999", 1000 becomes "1K", 32768 becomes
/// "32.8K", 1500000 becomes "1.5M".
pub fn format_token_count(tokens: u64) -> String {
    if tokens >= 1_000_000_000 {
        one_decimal(tokens as f64 / 1_000_000_000.0, "B")
    } else if tokens >= 1_000_000 {
        one_decimal(tokens as f64 / 1_000_000.0, "M")
    } else if tokens >= 1_000 {
        one_decimal(tokens as f64 / 1_000.0, "K")
    } else {
        tokens.to_string()
    }
}

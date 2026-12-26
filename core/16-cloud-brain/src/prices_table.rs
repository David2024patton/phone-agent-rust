//! The static rate table of the ModelPrices port
//! (NG15 part 2): rough list prices in USD per 1M tokens
//! for common model families, copied one for one from the
//! original's ModelPrices table (ModelPrices.kt), in the
//! original's order. A row matches when the normalized
//! model name contains the row's normalized prefix, or the
//! prefix contains the name (the original's rule), and the
//! first matching row wins, so row order is part of the
//! data: the specific rows (gpt-4o-mini, claude-sonnet-4.5)
//! stand ahead of their family rows on purpose.
//!
//! Each row: (prefix, input USD per 1M, output USD per
//! 1M, cache-read multiplier against the input price,
//! cache-write multiplier against the input price).

/// One static rate row.
pub(crate) struct RateRow {
    pub(crate) prefix: &'static str,
    pub(crate) input: f64,
    pub(crate) output: f64,
    pub(crate) cache_read: f64,
    pub(crate) cache_write: f64,
}

const fn row(
    prefix: &'static str,
    input: f64,
    output: f64,
    cache_read: f64,
    cache_write: f64,
) -> RateRow {
    RateRow {
        prefix,
        input,
        output,
        cache_read,
        cache_write,
    }
}

/// The original's table, in the original's order.
pub(crate) const RATE_TABLE: &[RateRow] = &[
    row("claude-opus-4", 15.0, 75.0, 0.1, 1.25),
    row("claude-opus", 15.0, 75.0, 0.1, 1.25),
    row("claude-sonnet-4.5", 3.0, 15.0, 0.1, 1.25),
    row("claude-sonnet-4", 3.0, 15.0, 0.1, 1.25),
    row("claude-sonnet", 3.0, 15.0, 0.1, 1.25),
    row("claude-3-7-sonnet", 3.0, 15.0, 0.1, 1.25),
    row("claude-3-5-sonnet", 3.0, 15.0, 0.1, 1.25),
    row("claude-haiku", 0.80, 4.0, 0.1, 1.25),
    row("gpt-4o-mini", 0.15, 0.60, 0.5, 1.0),
    row("gpt-4o", 2.50, 10.0, 0.5, 1.0),
    row("gpt-4.1-mini", 0.40, 1.60, 0.5, 1.0),
    row("gpt-4.1", 2.0, 8.0, 0.5, 1.0),
    row("gpt-5-mini", 0.25, 2.0, 0.25, 1.0),
    row("gpt-5", 1.25, 10.0, 0.25, 1.0),
    row("o1-mini", 1.10, 4.40, 0.5, 1.0),
    row("o1", 15.0, 60.0, 0.5, 1.0),
    row("o3-mini", 1.10, 4.40, 0.5, 1.0),
    row("o3", 10.0, 40.0, 0.5, 1.0),
    row("o4-mini", 1.10, 4.40, 0.5, 1.0),
    row("gemini-2.5-flash", 0.30, 2.50, 0.25, 1.0),
    row("gemini-2.5-pro", 1.25, 10.0, 0.25, 1.0),
    row("gemini-2.0-flash", 0.10, 0.40, 0.25, 1.0),
    row("gemini-1.5-pro", 1.25, 5.0, 0.25, 1.0),
    row("gemini-1.5-flash", 0.075, 0.30, 0.25, 1.0),
    row("deepseek-chat", 0.28, 0.42, 0.25, 1.0),
    row("deepseek-v3", 0.28, 0.42, 0.25, 1.0),
    row("deepseek-r1", 0.55, 2.19, 0.25, 1.0),
    // DeepSeek V4.1 list rates are the peak rates; off-peak
    // is half (see the DeepSeek window in prices.rs).
    row("deepseek-v4.1", 0.30, 1.20, 0.02, 1.0),
    row("llama-3.3-70b", 0.59, 0.79, 0.25, 1.0),
    row("llama-3.1-8b", 0.05, 0.08, 0.25, 1.0),
    row("llama-3.1-70b", 0.59, 0.79, 0.25, 1.0),
    row("llama-3.1-405b", 2.50, 5.0, 0.25, 1.0),
    row("qwen3", 0.30, 1.20, 0.25, 1.0),
    row("qwen-2.5-coder", 0.30, 1.20, 0.25, 1.0),
    row("mistral-large", 2.0, 6.0, 0.25, 1.0),
    row("mistral-small", 0.20, 0.60, 0.25, 1.0),
    row("codestral", 0.30, 0.90, 0.25, 1.0),
    row("grok-2", 2.0, 10.0, 0.25, 1.0),
    row("grok-beta", 5.0, 15.0, 0.25, 1.0),
];

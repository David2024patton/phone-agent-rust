//! ModelPrices (NG15 part 2): the per-model price lookup
//! that turns a step's token usage into an estimated cost
//! in USD, ported one for one from the original's
//! ModelPrices (ModelPrices.kt). This is the price feed
//! the task budget's cost counter was built for in part 1:
//! the agent loop prices every reported step through
//! [`estimate_at`] and adds the result to the shared
//! budget, whose check then pauses the run with the plain
//! "Estimated cost limit reached" reason exactly like the
//! token and time limits.
//!
//! The lookup order is the original's:
//!
//! 1. A local model (the original's LocalModelCatalog
//!    prefix on the model id, or a run the caller marks
//!    local) prices at zero: local inference costs no
//!    per-token money.
//! 2. The models.dev catalog (see `catalog`): the entry's
//!    published input and output prices win, with its
//!    published cache prices turned into multipliers
//!    against the input price, or the named default
//!    multipliers when the entry publishes none.
//! 3. The static rate table (see `prices_table`): the
//!    first row whose normalized prefix the normalized
//!    model name contains, or that contains the name.
//! 4. The name heuristics: free in the name prices at
//!    zero; flash, mini, nano, or 8b price small; opus,
//!    large, max, or 405b price large; pro, sonnet, r1,
//!    or 70b price pro; anything else prices at the
//!    default heuristic rate. The heuristic rates and the
//!    default cache multipliers are named settings in
//!    pa-config (`model_price_*`), never literals here.
//!
//! DeepSeek bills peak hours at double the off-peak rate:
//! [`estimate_at`] halves a DeepSeek estimate outside the
//! peak windows (weekdays 01:00 to 04:00 and 06:00 to
//! 10:00 UTC), and [`estimate_split`] discounts only the
//! off-peak share of an aggregated total. The window math
//! is the original's, computed from the epoch millisecond
//! stamp the caller supplies, so tests pin the clock.
//!
//! Debugging and telemetry from birth: [`cost_for`] also
//! reports which road priced the model, and the agent
//! loop logs the priced step and emits the
//! `task_cost_priced` pulse on the run's pulse channel
//! (Beacon, pulse.itak.live/pulse; event name and counts
//! only, never chat content).

use pa_config::Settings;

use crate::catalog::Catalog;
use crate::prices_table::RATE_TABLE;

/// The original's local model id prefix
/// (LocalModelCatalog.PROVIDER_PREFIX): a model id that
/// starts with it runs on the device and prices at zero.
pub const LOCAL_MODEL_PREFIX: &str = "local-model:";

/// One model's prices: USD per 1M tokens, with the cache
/// prices carried as multipliers against the input price,
/// the original's Cost shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    /// USD per 1M prompt tokens.
    pub input: f64,
    /// USD per 1M completion tokens.
    pub output: f64,
    /// Cache-read multiplier against the input price
    /// (0.1 to 0.5 in the shipped table).
    pub cache_read: f64,
    /// Cache-write multiplier against the input price
    /// (1.0 to 1.25 in the shipped table).
    pub cache_write: f64,
}

impl Cost {
    /// The zero price: local models and free-named models.
    pub const ZERO: Cost = Cost {
        input: 0.0,
        output: 0.0,
        cache_read: 0.0,
        cache_write: 0.0,
    };
}

/// Which road priced a model, named for the diag trail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceRoad {
    /// The model runs on the device: priced zero.
    Local,
    /// The models.dev catalog published the prices.
    Catalog,
    /// The static rate table matched.
    Table,
    /// A name heuristic priced it.
    Heuristic,
}

impl PriceRoad {
    /// The road's short name for log lines.
    pub fn as_str(&self) -> &'static str {
        match self {
            PriceRoad::Local => "local",
            PriceRoad::Catalog => "catalog",
            PriceRoad::Table => "table",
            PriceRoad::Heuristic => "heuristic",
        }
    }
}

/// True when a model id names a local model, the
/// original's LocalModelCatalog.isLocal.
pub fn is_local_model(model: &str) -> bool {
    model.starts_with(LOCAL_MODEL_PREFIX)
}

/// The price of one model, and the road that priced it.
/// `catalog` is the caller's models.dev catalog when it
/// has one loaded; pass `None` and the lookup runs on the
/// static table and the heuristics alone, the original's
/// landing when its catalog cache is empty. `local` is
/// the caller's own local signal (a local brain class or
/// a local provider id), which prices zero ahead of every
/// road, the way the original's provider prefix does.
pub fn cost_for(
    model: &str,
    provider_key: Option<&str>,
    catalog: Option<&Catalog>,
    local: bool,
    settings: &Settings,
) -> (Cost, PriceRoad) {
    if local || is_local_model(model) {
        return (Cost::ZERO, PriceRoad::Local);
    }
    // 1. The live or cached models.dev catalog.
    if let Some(catalog) = catalog {
        if let Some(facts) = catalog.lookup(provider_key.unwrap_or(""), model) {
            if let (Some(input), Some(output)) = (facts.input_price, facts.output_price) {
                let cache_read = match facts.cache_read_price {
                    Some(cr) if input > 0.0 => cr / input,
                    _ => settings.model_price_cache_read_multiplier,
                };
                let cache_write = match facts.cache_write_price {
                    Some(cw) if input > 0.0 => cw / input,
                    _ => settings.model_price_cache_write_multiplier,
                };
                return (
                    Cost {
                        input,
                        output,
                        cache_read,
                        cache_write,
                    },
                    PriceRoad::Catalog,
                );
            }
        }
    }
    // 2. The offline static table.
    let normalized = normalize(model);
    for r in RATE_TABLE {
        let p_norm = normalize(r.prefix);
        if normalized.contains(&p_norm) || p_norm.contains(&normalized) {
            return (
                Cost {
                    input: r.input,
                    output: r.output,
                    cache_read: r.cache_read,
                    cache_write: r.cache_write,
                },
                PriceRoad::Table,
            );
        }
    }
    // 3. The name heuristics, at the named settings rates.
    let cost = if normalized.contains("free") {
        Cost::ZERO
    } else if normalized.contains("flash")
        || normalized.contains("mini")
        || normalized.contains("nano")
        || normalized.contains("8b")
    {
        Cost {
            input: settings.model_price_heur_small_input_usd,
            output: settings.model_price_heur_small_output_usd,
            cache_read: settings.model_price_cache_read_multiplier,
            cache_write: settings.model_price_cache_write_multiplier,
        }
    } else if normalized.contains("opus")
        || normalized.contains("large")
        || normalized.contains("max")
        || normalized.contains("405b")
    {
        Cost {
            input: settings.model_price_heur_large_input_usd,
            output: settings.model_price_heur_large_output_usd,
            cache_read: settings.model_price_cache_read_multiplier,
            cache_write: settings.model_price_cache_write_multiplier,
        }
    } else if normalized.contains("pro")
        || normalized.contains("sonnet")
        || normalized.contains("r1")
        || normalized.contains("70b")
    {
        Cost {
            input: settings.model_price_heur_pro_input_usd,
            output: settings.model_price_heur_pro_output_usd,
            cache_read: settings.model_price_cache_read_multiplier,
            cache_write: settings.model_price_cache_write_multiplier,
        }
    } else {
        Cost {
            input: settings.model_price_heur_default_input_usd,
            output: settings.model_price_heur_default_output_usd,
            cache_read: settings.model_price_cache_read_multiplier,
            cache_write: settings.model_price_cache_write_multiplier,
        }
    };
    (cost, PriceRoad::Heuristic)
}

/// The original's model name normalization for table
/// matching: lower case, ":" and "/" both become "-".
fn normalize(model: &str) -> String {
    model.to_lowercase().replace(':', "-").replace('/', "-")
}

/// Estimated cost in USD of one usage event at the
/// model's prices: uncached input at the input price,
/// cached input at the input price times the cache-read
/// multiplier, cache writes at the input price times the
/// cache-write multiplier, output at the output price.
/// Always returns a number, the original's shape: every
/// model prices somewhere on the four roads, so there is
/// no unknown-price case in this port.
#[allow(clippy::too_many_arguments)]
pub fn estimate(
    model: &str,
    provider_key: Option<&str>,
    catalog: Option<&Catalog>,
    local: bool,
    settings: &Settings,
    total_input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    cache_write_tokens: u64,
) -> f64 {
    let (cost, _) = cost_for(model, provider_key, catalog, local, settings);
    estimate_with(
        &cost,
        total_input_tokens,
        output_tokens,
        cached_tokens,
        cache_write_tokens,
    )
}

/// The estimate math against one already-resolved price.
pub fn estimate_with(
    cost: &Cost,
    total_input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    cache_write_tokens: u64,
) -> f64 {
    let uncached = total_input_tokens
        .saturating_sub(cached_tokens)
        .saturating_sub(cache_write_tokens);
    (uncached as f64 / 1_000_000.0 * cost.input)
        + (cached_tokens as f64 / 1_000_000.0 * cost.input * cost.cache_read)
        + (cache_write_tokens as f64 / 1_000_000.0 * cost.input * cost.cache_write)
        + (output_tokens as f64 / 1_000_000.0 * cost.output)
}

/// True when the model's name names DeepSeek, the
/// original's isDeepSeek.
fn is_deepseek(model: &str) -> bool {
    model.to_lowercase().contains("deepseek")
}

/// DeepSeek bills peak hours at double the off-peak rate.
/// The window is UTC: off-peak is any weekend time, plus
/// weekday time outside 01:00 to 04:00 and 06:00 to 10:00.
/// The original's deepSeekOffPeak, computed from the
/// epoch millisecond stamp with plain calendar math so
/// no date crate rides along.
pub fn deepseek_off_peak(at_millis: i64) -> bool {
    // Days since the epoch (1970-01-01, a Thursday) and
    // the hour of the day, both UTC by construction.
    let days = at_millis.div_euclid(86_400_000);
    let hour = at_millis.rem_euclid(86_400_000) / 3_600_000;
    // Day of week with Monday = 0: day 0 was a Thursday,
    // so (days + 3) mod 7 lands Monday on 0.
    let weekday = (days + 3).rem_euclid(7) < 5;
    !weekday || !(1..=3).contains(&hour) && !(6..=9).contains(&hour)
}

/// Live cost for a request that just happened: the plain
/// estimate, halved for a DeepSeek model priced outside
/// its peak windows. The original's estimateAt.
#[allow(clippy::too_many_arguments)]
pub fn estimate_at(
    model: &str,
    provider_key: Option<&str>,
    catalog: Option<&Catalog>,
    local: bool,
    settings: &Settings,
    total_input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    cache_write_tokens: u64,
    at_millis: i64,
) -> f64 {
    let base = estimate(
        model,
        provider_key,
        catalog,
        local,
        settings,
        total_input_tokens,
        output_tokens,
        cached_tokens,
        cache_write_tokens,
    );
    if is_deepseek(model) && deepseek_off_peak(at_millis) {
        base * 0.5
    } else {
        base
    }
}

/// Cost for tokens aggregated over time. The peak counts
/// are the subsets that fell inside the DeepSeek peak
/// window; the rest are billed at half. Non-DeepSeek
/// models ignore the split and use list prices for
/// everything. The original's estimateSplit.
#[allow(clippy::too_many_arguments)]
pub fn estimate_split(
    model: &str,
    provider_key: Option<&str>,
    catalog: Option<&Catalog>,
    local: bool,
    settings: &Settings,
    total_input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    cache_write_tokens: u64,
    peak_input_tokens: u64,
    peak_output_tokens: u64,
    peak_cached_tokens: u64,
    peak_cache_write_tokens: u64,
) -> f64 {
    let base = estimate(
        model,
        provider_key,
        catalog,
        local,
        settings,
        total_input_tokens,
        output_tokens,
        cached_tokens,
        cache_write_tokens,
    );
    if !is_deepseek(model) {
        return base;
    }
    let off_input = total_input_tokens.saturating_sub(peak_input_tokens);
    let off_output = output_tokens.saturating_sub(peak_output_tokens);
    let off_cached = cached_tokens.saturating_sub(peak_cached_tokens);
    let off_cache_write = cache_write_tokens.saturating_sub(peak_cache_write_tokens);
    if off_input == 0 && off_output == 0 && off_cached == 0 && off_cache_write == 0 {
        return base;
    }
    let off_peak_cost = estimate(
        model,
        provider_key,
        catalog,
        local,
        settings,
        off_input,
        off_output,
        off_cached,
        off_cache_write,
    );
    base - off_peak_cost * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    /// A UTC epoch millisecond stamp for a 2026-10 day and
    /// hour, matching the original test's helper shape
    /// (2026-10-19 is a Monday, 17 a Saturday, 18 a Sunday).
    fn utc(day: u32, hour: u32) -> i64 {
        // Days from 1970-01-01 to 2026-10-01: 20,727 days
        // (56 years with 14 leap days to 2026-01-01, plus
        // the 273 days of Jan to Sep 2026). Then the day
        // and hour ride on top.
        ((20_727 + (day - 1)) as i64) * 86_400_000 + (hour as i64) * 3_600_000
    }

    #[test]
    fn table_rows_match_in_the_originals_order() {
        let s = settings();
        // The specific row beats the family row.
        let (c, road) = cost_for("gpt-4o-mini", None, None, false, &s);
        assert_eq!(road, PriceRoad::Table);
        assert_eq!((c.input, c.output), (0.15, 0.60));
        // The original's reverse-contains rule makes the
        // shorter name match the longer prefix first, so
        // a bare "gpt-4o" also lands on the gpt-4o-mini
        // row. Ported as-is for parity; the catalog road
        // (which wins when the model is published) prices
        // gpt-4o at its real 2.50 / 10.0 list prices.
        let (c, _) = cost_for("gpt-4o", None, None, false, &s);
        assert_eq!((c.input, c.output), (0.15, 0.60));
        let (c, _) = cost_for("claude-sonnet-4.5", None, None, false, &s);
        assert_eq!((c.input, c.output), (3.0, 15.0));
        // A dated DeepSeek id still contains the table
        // prefix, the original's contains rule.
        let (c, _) = cost_for("deepseek-v4.1-flash-1017", None, None, false, &s);
        assert_eq!((c.input, c.output), (0.30, 1.20));
        assert_eq!(c.cache_read, 0.02);
        // Door prefixing normalizes away.
        let (c, _) = cost_for("anthropic/claude-opus-4", None, None, false, &s);
        assert_eq!((c.input, c.output), (15.0, 75.0));
    }

    #[test]
    fn local_models_price_zero_on_both_signals() {
        let s = settings();
        let (c, road) = cost_for("local-model:qwen-3b", None, None, false, &s);
        assert_eq!(road, PriceRoad::Local);
        assert_eq!(c, Cost::ZERO);
        let (c, road) = cost_for("gpt-4o", None, None, true, &s);
        assert_eq!(road, PriceRoad::Local);
        assert_eq!(c, Cost::ZERO);
        assert!(is_local_model("local-model:x"));
        assert!(!is_local_model("gpt-4o"));
    }

    #[test]
    fn heuristics_price_by_name_at_the_settings_rates() {
        let s = settings();
        let (c, road) = cost_for("some-free-model", None, None, false, &s);
        assert_eq!(road, PriceRoad::Heuristic);
        assert_eq!(c, Cost::ZERO);
        let (c, _) = cost_for("acme-nano-2", None, None, false, &s);
        assert_eq!((c.input, c.output), (0.15, 0.60));
        let (c, _) = cost_for("acme-max-9", None, None, false, &s);
        assert_eq!((c.input, c.output), (5.0, 25.0));
        let (c, _) = cost_for("acme-pro-9", None, None, false, &s);
        assert_eq!((c.input, c.output), (1.5, 6.0));
        let (c, _) = cost_for("acme-plain-9", None, None, false, &s);
        assert_eq!((c.input, c.output), (0.50, 2.0));
    }

    #[test]
    fn catalog_prices_win_over_the_table() {
        let s = settings();
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "openai": {
                "id": "openai", "name": "OpenAI",
                "models": {
                    "gpt-4o": {
                        "id": "gpt-4o", "name": "GPT-4o",
                        "limit": {"context": 128000, "output": 16384},
                        "cost": {"input": 9.0, "output": 9.0,
                                 "cache_read": 4.5, "cache_write": 9.0}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        let (c, road) = cost_for("gpt-4o", Some("openai"), Some(&catalog), false, &s);
        assert_eq!(road, PriceRoad::Catalog);
        assert_eq!((c.input, c.output), (9.0, 9.0));
        // Published cache prices become multipliers.
        assert_eq!(c.cache_read, 0.5);
        assert_eq!(c.cache_write, 1.0);
        // An entry with no published cache prices takes
        // the named default multipliers.
        let catalog = Catalog::from_models_dev_json(
            r#"{
            "openai": {
                "id": "openai", "name": "OpenAI",
                "models": {
                    "gpt-4o": {
                        "id": "gpt-4o", "name": "GPT-4o",
                        "limit": {"context": 128000, "output": 16384},
                        "cost": {"input": 9.0, "output": 9.0}
                    }
                }
            }
        }"#,
        )
        .expect("feed parses");
        let (c, _) = cost_for("gpt-4o", Some("openai"), Some(&catalog), false, &s);
        assert_eq!(c.cache_read, 0.25);
        assert_eq!(c.cache_write, 1.0);
    }

    #[test]
    fn estimate_math_matches_the_original() {
        let s = settings();
        // gemini-2.0-flash: 0.10 in, 0.40 out.
        let v = estimate(
            "gemini-2.0-flash",
            None,
            None,
            false,
            &s,
            1_000_000,
            1_000_000,
            0,
            0,
        );
        assert!((v - 0.50).abs() < 1e-9, "was {v}");
        // Cached input bills at the cache-read multiplier:
        // deepseek-v4.1 cached 1M at 0.30 * 0.02 = 0.006.
        let v = estimate(
            "deepseek-v4.1-flash",
            None,
            None,
            false,
            &s,
            1_000_000,
            0,
            1_000_000,
            0,
        );
        assert!((v - 0.006).abs() < 1e-9, "was {v}");
        // Cache writes bill at the cache-write multiplier
        // and never double count as uncached input:
        // claude-opus-4 writes at 15.0 * 1.25 = 18.75.
        let v = estimate(
            "claude-opus-4",
            None,
            None,
            false,
            &s,
            1_000_000,
            0,
            0,
            1_000_000,
        );
        assert!((v - 18.75).abs() < 1e-9, "was {v}");
    }

    #[test]
    fn deepseek_peak_window_matches_the_original() {
        assert!(deepseek_off_peak(utc(19, 0)));
        assert!(!deepseek_off_peak(utc(19, 1)));
        assert!(!deepseek_off_peak(utc(19, 3)));
        assert!(deepseek_off_peak(utc(19, 4)));
        assert!(deepseek_off_peak(utc(19, 5)));
        assert!(!deepseek_off_peak(utc(19, 6)));
        assert!(!deepseek_off_peak(utc(19, 9)));
        assert!(deepseek_off_peak(utc(19, 10)));
        // Weekends are off-peak all day.
        assert!(deepseek_off_peak(utc(17, 2)));
        assert!(deepseek_off_peak(utc(18, 7)));
    }

    #[test]
    fn deepseek_off_peak_halves_and_split_discounts_only_off_peak() {
        let s = settings();
        let peak = estimate_at(
            "deepseek-v4.1-flash-1017",
            None,
            None,
            false,
            &s,
            1_000_000,
            1_000_000,
            0,
            0,
            utc(19, 2),
        );
        let off = estimate_at(
            "deepseek-v4.1-flash-1017",
            None,
            None,
            false,
            &s,
            1_000_000,
            1_000_000,
            0,
            0,
            utc(19, 12),
        );
        assert!((peak - 1.50).abs() < 1e-9, "was {peak}");
        assert!((off - 0.75).abs() < 1e-9, "was {off}");
        // Split: peak input only, so the output half is
        // discounted: 0.30 + 0.60 = 0.90.
        let v = estimate_split(
            "deepseek-v4.1-flash",
            None,
            None,
            false,
            &s,
            1_000_000,
            1_000_000,
            0,
            0,
            1_000_000,
            0,
            0,
            0,
        );
        assert!((v - 0.90).abs() < 1e-9, "was {v}");
        // Non-DeepSeek ignores the window and the split.
        let full = estimate(
            "gemini-2.0-flash",
            None,
            None,
            false,
            &s,
            1_000_000,
            1_000_000,
            0,
            0,
        );
        let at = estimate_at(
            "gemini-2.0-flash",
            None,
            None,
            false,
            &s,
            1_000_000,
            1_000_000,
            0,
            0,
            utc(19, 2),
        );
        assert!((full - at).abs() < 1e-9);
    }
}

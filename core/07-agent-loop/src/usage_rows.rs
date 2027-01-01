//! Per-request usage rows (0.36.145, the cache
//! surface): one row per model request a run makes,
//! carrying the counts the door reported for that
//! request and the two priced halves the expansion
//! card shows. Rows ride every action the session
//! hands out and the memory checkpoint, so the shell
//! can store them on the run record and a resumed run
//! keeps the rows its earlier life recorded.
//!
//! A row exists only for a request that reported a
//! usage split at all. Whether the door reported
//! cache figures rides as its own flag: an unreported
//! row is not a cache miss, and the surface never
//! invents a number for it.

use serde_json::{json, Value};

/// One model request's reported usage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UsageRow {
    /// Input tokens for the request: the whole prompt,
    /// cache reads and writes included.
    pub input: u64,
    /// Input tokens served from the prompt cache.
    pub cached: u64,
    /// Input tokens written into the prompt cache.
    pub cache_write: u64,
    /// True when the door reported a cache-read figure
    /// for this request, even a zero one.
    pub reported: bool,
    /// Priced cost of the cached reads alone, in USD:
    /// the expansion card's hit figure. `None` when the
    /// request carried no input to price.
    pub read_cost: Option<f64>,
    /// Priced cost of the uncached input plus the cache
    /// writes, in USD: the card's miss figure. `None`
    /// under the same rule as `read_cost`.
    pub input_cost: Option<f64>,
}

impl UsageRow {
    /// The row as it rides the action, the checkpoint,
    /// and the run record. Costs ride only when priced,
    /// so an unpriced row shows no cost keys at all
    /// rather than a zero dressed as a price.
    pub fn to_json(&self) -> Value {
        let mut row = json!({
            "input": self.input,
            "cached": self.cached,
            "cache_write": self.cache_write,
            "reported": self.reported,
        });
        if let Some(cost) = self.read_cost {
            row["cache_read_cost"] = json!(cost);
        }
        if let Some(cost) = self.input_cost {
            row["input_cost"] = json!(cost);
        }
        row
    }

    /// Read one row back from its JSON shape. `None`
    /// when the value is not an object at all.
    pub fn from_json(v: &Value) -> Option<UsageRow> {
        if !v.is_object() {
            return None;
        }
        let count = |key: &str| v.get(key).and_then(|n| n.as_u64()).unwrap_or(0);
        let cost = |key: &str| v.get(key).and_then(|n| n.as_f64());
        Some(UsageRow {
            input: count("input"),
            cached: count("cached"),
            cache_write: count("cache_write"),
            reported: v
                .get("reported")
                .and_then(|b| b.as_bool())
                .unwrap_or(false),
            read_cost: cost("cache_read_cost"),
            input_cost: cost("input_cost"),
        })
    }
}

/// The rows as one JSON array, in request order.
pub fn rows_json(rows: &[UsageRow]) -> Value {
    Value::Array(rows.iter().map(UsageRow::to_json).collect())
}

/// Rows back from a JSON array; a non-array reads as
/// no rows, and a non-object entry is skipped rather
/// than failing the whole read.
pub fn rows_from_json(v: &Value) -> Vec<UsageRow> {
    v.as_array()
        .map(|arr| arr.iter().filter_map(UsageRow::from_json).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> UsageRow {
        UsageRow {
            input: 1000,
            cached: 900,
            cache_write: 90,
            reported: true,
            read_cost: Some(0.00135),
            input_cost: Some(0.0001875),
        }
    }

    #[test]
    fn a_row_round_trips_through_json() {
        let back = UsageRow::from_json(&row().to_json()).expect("row");
        assert_eq!(back, row());
    }

    #[test]
    fn an_unpriced_row_carries_no_cost_keys() {
        let mut r = row();
        r.read_cost = None;
        r.input_cost = None;
        let j = r.to_json();
        assert!(j.get("cache_read_cost").is_none());
        assert!(j.get("input_cost").is_none());
        let back = UsageRow::from_json(&j).expect("row");
        assert_eq!(back.read_cost, None);
        assert_eq!(back.input_cost, None);
    }

    #[test]
    fn rows_read_skips_bad_entries_and_non_arrays() {
        let v = json!([row().to_json(), 7, {"input": 5}]);
        let rows = rows_from_json(&v);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].input, 5);
        assert!(!rows[1].reported);
        assert!(rows_from_json(&json!({"input": 1})).is_empty());
        assert!(rows_from_json(&Value::Null).is_empty());
    }
}

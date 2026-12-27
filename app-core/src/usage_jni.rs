//! The Usage and stats screen `Core` JNI export (KG44):
//! the native method declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! aggregating the figures behind the Settings Usage
//! row.
//!
//! The wire is thin, like `crate::brief_jni`: the shell
//! gathers the facts (the thread records from its
//! ChatStore, reduced to identity fields plus message
//! roles and timestamps, never message text, and the
//! run records array exactly as its RunStore holds it)
//! and passes them in as one JSON document; the
//! aggregation itself lives in pa-usage-stats
//! (core/30-usage-stats).
//!
//! Input document shape: `{nowMs, tzOffsetMinutes,
//! period, threads, records}` where `period` is one of
//! today, week, month, lifetime (an unknown key reads
//! as the original's default, 1 week). The period
//! lengths and the by-model cap come from the named
//! settings in core/01-config.
//!
//! The wire fails closed and quiet: bad input answers
//! an empty report document with a plain words note,
//! and every problem lands on the diag channel. No
//! figure ever rides a telemetry pulse; the shell
//! pulses event names only.

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_usage_stats::{summarize, Period, UsageConfig, UsageInput};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The usage slice of the live settings.
fn usage_config() -> UsageConfig {
    let settings = state::settings_or_default();
    UsageConfig {
        today_days: settings.usage_stats_today_days,
        week_days: settings.usage_stats_week_days,
        month_days: settings.usage_stats_month_days,
        max_model_rows: settings.usage_stats_max_model_rows as usize,
    }
}

/// One array field of the input document, or empty.
fn field_array(doc: &Value, name: &str) -> Vec<Value> {
    doc.get(name)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Aggregate one input document into the report JSON
/// the shell renders. A document that does not parse
/// answers an empty report with a note, never a panic.
fn usage_response(input: &str) -> String {
    let doc: Value = match serde_json::from_str(input) {
        Ok(v) => v,
        Err(e) => {
            state::diag_log(&format!("usage stats: input did not parse ({e})"));
            return json!({"hasData": false, "models": [], "gaps": [],
                          "note": "The usage figures could not be read."})
            .to_string();
        }
    };
    let period = Period::from_key(doc.get("period").and_then(Value::as_str).unwrap_or(""));
    let usage_input = UsageInput {
        now_ms: doc.get("nowMs").and_then(Value::as_i64).unwrap_or(0),
        tz_offset_minutes: doc
            .get("tzOffsetMinutes")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        threads: field_array(&doc, "threads"),
        records: field_array(&doc, "records"),
    };
    let report = summarize(&usage_input, period, &usage_config());
    state::diag_log(&format!(
        "usage stats: {} period aggregated (data present: {})",
        report.period, report.has_data
    ));
    report.to_json().to_string()
}

/// `nativeUsageStatsJson(String inputJson)`: the Usage
/// screen's figures for one period, aggregated from the
/// records the shell gathered. See the module docs for
/// the input and output shapes.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeUsageStatsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input_json: JString<'local>,
) -> JString<'local> {
    let input = jstring_to_string(&mut env, &input_json);
    string_to_jstring(&mut env, &usage_response(&input))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_input_answers_an_empty_report_with_a_note() {
        let out: Value = serde_json::from_str(&usage_response("not json")).unwrap();
        assert_eq!(out["hasData"], false);
        assert!(out["note"]
            .as_str()
            .unwrap_or("")
            .contains("could not be read"));
    }

    #[test]
    fn a_gathered_document_aggregates() {
        let now = 1_798_000_000_000_i64;
        let doc = json!({
            "nowMs": now, "tzOffsetMinutes": 0, "period": "week",
            "threads": [{"id": "t1", "providerId": "p", "modelId": "m",
                         "messages": [{"role": "user", "tsMs": now}]}],
            "records": [{"runId": "r1", "threadId": "t1", "startedMs": now,
                         "stepsUsed": 2, "durationMs": 100,
                         "taskBudget": {"used_tokens": 42, "used_cost_usd": 0.01}}]
        });
        let out: Value = serde_json::from_str(&usage_response(&doc.to_string())).unwrap();
        assert_eq!(out["hasData"], true);
        assert_eq!(out["sessions"], 1);
        assert_eq!(out["tokens"], 42);
        assert_eq!(out["tokensKnown"], true);
    }
}

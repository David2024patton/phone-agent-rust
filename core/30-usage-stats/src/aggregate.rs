//! The one read path: every figure on the Usage screen
//! computed from the gathered thread and run records
//! for one period. Nothing is estimated and nothing is
//! counted twice: a message counts in the window its
//! own timestamp falls in, a run counts in the window
//! its start falls in, and a run's budget tokens and
//! cost count only when the record carries a task
//! budget at all.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::{ModelRow, UsageConfig, UsageInput, UsageReport};
use crate::window::{window_for, Period};

/// The figures our records do not carry, named in the
/// output so the screen states each gap plainly instead
/// of dressing an absence as a zero.
pub const GAPS: [&str; 4] = [
    "Input and output token split: run records carry one combined token total, so the split is unavailable.",
    "Cache reads, cache writes, and the cache hit rate: run records carry per-request cache rows since 0.36.145 and each reply shows its own on its cache card, but this screen does not total them yet, so they are unavailable here.",
    "Provider request counts for plain chats: plain chat turns record no usage, so this screen counts turns and agent runs instead.",
    "AI code changes: tool records carry no line counts, so lines added and removed are not recorded.",
];

fn i64_field(v: &Value, name: &str) -> i64 {
    v.get(name).and_then(Value::as_i64).unwrap_or(0)
}

fn u64_field(v: &Value, name: &str) -> u64 {
    v.get(name).and_then(Value::as_u64).unwrap_or(0)
}

fn str_field<'a>(v: &'a Value, name: &str) -> &'a str {
    v.get(name).and_then(Value::as_str).unwrap_or("")
}

/// The provider and model labels for one thread record:
/// the provider id or a plain Local, the model id when
/// the thread names one, else the local model file,
/// else a plain unspecified label.
fn thread_identity(thread: &Value) -> (String, String) {
    let provider = str_field(thread, "providerId");
    let provider = if provider.is_empty() {
        "Local".to_owned()
    } else {
        provider.to_owned()
    };
    let model_id = str_field(thread, "modelId");
    let model_file = str_field(thread, "modelFile");
    let model = if !model_id.is_empty() {
        model_id.to_owned()
    } else if !model_file.is_empty() {
        model_file.to_owned()
    } else {
        "Unspecified model".to_owned()
    };
    (provider, model)
}

#[derive(Default)]
struct Group {
    provider: String,
    model: String,
    sessions: u64,
    turns: u64,
    messages: u64,
    runs: u64,
    tokens: u64,
    cost_usd: f64,
    tokens_known: bool,
}

/// Aggregate the gathered records for `period`.
pub fn summarize(input: &UsageInput, period: Period, cfg: &UsageConfig) -> UsageReport {
    let window = window_for(period, input.now_ms, input.tz_offset_minutes, cfg);
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut thread_group: BTreeMap<String, String> = BTreeMap::new();
    let mut sessions = 0u64;
    let mut turns = 0u64;
    let mut messages = 0u64;

    for thread in &input.threads {
        let (provider, model) = thread_identity(thread);
        let key = format!("{provider}\u{1f}{model}");
        thread_group.insert(str_field(thread, "id").to_owned(), key.clone());
        let group = groups.entry(key).or_insert_with(|| Group {
            provider: provider.clone(),
            model: model.clone(),
            ..Group::default()
        });
        let mut thread_messages = 0u64;
        let mut thread_turns = 0u64;
        if let Some(list) = thread.get("messages").and_then(Value::as_array) {
            for msg in list {
                if !window.contains(i64_field(msg, "tsMs")) {
                    continue;
                }
                thread_messages += 1;
                if str_field(msg, "role") == "user" {
                    thread_turns += 1;
                }
            }
        }
        if thread_messages > 0 {
            group.sessions += 1;
            sessions += 1;
        }
        group.messages += thread_messages;
        group.turns += thread_turns;
        messages += thread_messages;
        turns += thread_turns;
    }

    let mut runs = 0u64;
    let mut steps = 0u64;
    let mut run_time_ms = 0u64;
    let mut tokens = 0u64;
    let mut cost_usd = 0.0f64;
    let mut tokens_known = false;

    for record in &input.records {
        if !window.contains(i64_field(record, "startedMs")) {
            continue;
        }
        runs += 1;
        steps += u64_field(record, "stepsUsed");
        run_time_ms += u64_field(record, "durationMs");
        let budget = record.get("taskBudget");
        let (run_tokens, run_cost, run_known) = match budget {
            Some(b) => (
                u64_field(b, "used_tokens"),
                b.get("used_cost_usd")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                true,
            ),
            None => (0, 0.0, false),
        };
        tokens += run_tokens;
        cost_usd += run_cost;
        tokens_known = tokens_known || run_known;
        let tid = str_field(record, "threadId");
        if let Some(key) = thread_group.get(tid) {
            if let Some(group) = groups.get_mut(key) {
                group.runs += 1;
                group.tokens += run_tokens;
                group.cost_usd += run_cost;
                group.tokens_known = group.tokens_known || run_known;
            }
        }
    }

    let mut rows: Vec<ModelRow> = groups
        .into_values()
        .filter(|g| g.messages > 0 || g.runs > 0)
        .map(|g| ModelRow {
            provider: g.provider,
            model: g.model,
            sessions: g.sessions,
            turns: g.turns,
            messages: g.messages,
            runs: g.runs,
            tokens: g.tokens,
            cost_usd: g.cost_usd,
            tokens_known: g.tokens_known,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.tokens
            .cmp(&a.tokens)
            .then(b.messages.cmp(&a.messages))
            .then(a.model.cmp(&b.model))
    });
    let cap = if cfg.max_model_rows >= 1 {
        cfg.max_model_rows
    } else {
        20
    };
    let models_omitted = (rows.len() as u64).saturating_sub(cap as u64);
    rows.truncate(cap);

    UsageReport {
        period: period.key().to_owned(),
        period_label: period.label().to_owned(),
        since_ms: window.since_ms,
        until_ms: window.until_ms,
        has_data: sessions > 0 || runs > 0,
        sessions,
        turns,
        messages,
        runs,
        steps,
        run_time_ms,
        tokens,
        tokens_known,
        cost_usd,
        cost_known: tokens_known,
        models: rows,
        models_omitted,
        gaps: GAPS.iter().map(|s| s.to_string()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_798_000_000_000; // 2026-12-27, mid-day UTC

    fn thread(id: &str, provider: &str, model: &str, msgs: Vec<Value>) -> Value {
        json!({"id": id, "providerId": provider, "modelId": model,
               "modelFile": "", "messages": msgs})
    }

    fn msg(role: &str, ts: i64) -> Value {
        json!({"role": role, "tsMs": ts})
    }

    fn run(tid: &str, started: i64, tokens: Option<u64>, cost: Option<f64>) -> Value {
        let mut r = json!({"runId": "r1", "threadId": tid, "startedMs": started,
                           "stepsUsed": 3, "durationMs": 5000});
        if let (Some(t), Some(c)) = (tokens, cost) {
            r["taskBudget"] = json!({"used_tokens": t, "used_cost_usd": c});
        }
        r
    }

    fn input(threads: Vec<Value>, records: Vec<Value>) -> UsageInput {
        UsageInput {
            now_ms: NOW,
            tz_offset_minutes: 0,
            threads,
            records,
        }
    }

    #[test]
    fn empty_history_is_honest() {
        let r = summarize(
            &input(vec![], vec![]),
            Period::Week,
            &UsageConfig::default(),
        );
        assert!(!r.has_data);
        assert_eq!(r.sessions, 0);
        assert!(!r.tokens_known);
        assert!(!r.cost_known);
        assert_eq!(r.gaps.len(), 4);
    }

    #[test]
    fn counts_messages_and_turns_in_the_window_only() {
        let old = NOW - 40 * 86_400_000;
        let t = thread(
            "t1",
            "prov-a",
            "model-a",
            vec![msg("user", NOW), msg("assistant", NOW), msg("user", old)],
        );
        let r = summarize(
            &input(vec![t], vec![]),
            Period::Week,
            &UsageConfig::default(),
        );
        assert!(r.has_data);
        assert_eq!(r.sessions, 1);
        assert_eq!(r.messages, 2);
        assert_eq!(r.turns, 1);
        let life = summarize(
            &input(
                vec![thread(
                    "t1",
                    "prov-a",
                    "model-a",
                    vec![msg("user", NOW), msg("user", old)],
                )],
                vec![],
            ),
            Period::Lifetime,
            &UsageConfig::default(),
        );
        assert_eq!(life.messages, 2);
        assert_eq!(life.turns, 2);
    }

    #[test]
    fn run_tokens_and_cost_come_from_the_task_budget_only() {
        let t = thread("t1", "prov-a", "model-a", vec![msg("user", NOW)]);
        let with = run("t1", NOW, Some(1200), Some(0.03));
        let without = run("t1", NOW, None, None);
        let r = summarize(
            &input(vec![t], vec![with, without]),
            Period::Week,
            &UsageConfig::default(),
        );
        assert_eq!(r.runs, 2);
        assert_eq!(r.steps, 6);
        assert_eq!(r.run_time_ms, 10_000);
        assert_eq!(r.tokens, 1200);
        assert!(r.tokens_known);
        assert!((r.cost_usd - 0.03).abs() < 1e-9);
        assert_eq!(r.models.len(), 1);
        assert_eq!(r.models[0].tokens, 1200);
        assert_eq!(r.models[0].runs, 2);
    }

    #[test]
    fn runs_without_any_budget_leave_tokens_unknown_not_zero() {
        let r = summarize(
            &input(vec![], vec![run("t9", NOW, None, None)]),
            Period::Week,
            &UsageConfig::default(),
        );
        assert!(r.has_data);
        assert!(!r.tokens_known);
        assert_eq!(r.tokens, 0);
    }

    #[test]
    fn model_identity_falls_back_to_model_file_then_unspecified() {
        let a = json!({"id": "a", "providerId": "", "modelId": "",
                       "modelFile": "qwen.gguf",
                       "messages": [msg("user", NOW)]});
        let b = json!({"id": "b", "messages": [msg("user", NOW)]});
        let r = summarize(
            &input(vec![a, b], vec![]),
            Period::Week,
            &UsageConfig::default(),
        );
        assert_eq!(r.models.len(), 2);
        let labels: Vec<&str> = r.models.iter().map(|m| m.model.as_str()).collect();
        assert!(labels.contains(&"qwen.gguf"));
        assert!(labels.contains(&"Unspecified model"));
        assert!(r.models.iter().all(|m| m.provider == "Local"));
    }

    #[test]
    fn model_rows_are_capped_with_a_counted_remainder() {
        let threads: Vec<Value> = (0..5)
            .map(|i| {
                thread(
                    &format!("t{i}"),
                    "p",
                    &format!("m{i}"),
                    vec![msg("user", NOW)],
                )
            })
            .collect();
        let cfg = UsageConfig {
            max_model_rows: 2,
            ..UsageConfig::default()
        };
        let r = summarize(&input(threads, vec![]), Period::Week, &cfg);
        assert_eq!(r.models.len(), 2);
        assert_eq!(r.models_omitted, 3);
    }

    #[test]
    fn undated_messages_count_only_in_lifetime() {
        let t = thread("t1", "p", "m", vec![msg("user", 0)]);
        let week = summarize(
            &input(vec![t.clone()], vec![]),
            Period::Week,
            &UsageConfig::default(),
        );
        assert!(!week.has_data);
        let life = summarize(
            &input(vec![t], vec![]),
            Period::Lifetime,
            &UsageConfig::default(),
        );
        assert_eq!(life.messages, 1);
    }
}

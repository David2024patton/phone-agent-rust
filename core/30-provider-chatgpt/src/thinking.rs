//! Reasoning levels for plan models, copied from the
//! original's ChatGptThinking: account metadata wins,
//! and the fallbacks are the exact model families the
//! original documents. Levels are ranks 0..7 matching
//! the original ThinkingLevel order (off, minimal, low,
//! medium, high, xhigh, max, ultra).

use crate::models::ModelEntry;

/// Level words by rank.
const WIRE_NAMES: [&str; 8] = [
    "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
];

/// Rank of one wire word, when it is a level word.
fn rank(word: &str) -> Option<usize> {
    WIRE_NAMES.iter().position(|w| *w == word)
}

const STANDARD: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn with_none() -> Vec<&'static str> {
    let mut v = vec!["none"];
    v.extend(STANDARD);
    v
}

/// The documented effort lists by model id, word for
/// word the original's table.
fn documented(id: &str) -> Option<Vec<&'static str>> {
    match id {
        "gpt-6.1-sol" | "gpt-6-astra" => Some(STANDARD.to_vec()),
        "gpt-6-sol" | "gpt-6-luna" | "gpt-5.6" | "gpt-5.6-sol" | "gpt-5.6-terra"
        | "gpt-5.6-luna" => Some(with_none()),
        "gpt-5.5" | "gpt-5.4" | "gpt-5.2" => Some(vec!["none", "low", "medium", "high", "xhigh"]),
        "gpt-5.3-codex" | "gpt-5.2-codex" => Some(vec!["low", "medium", "high", "xhigh"]),
        "gpt-5.1" => Some(vec!["none", "low", "medium", "high"]),
        "gpt-5" => Some(vec!["minimal", "low", "medium", "high"]),
        _ => None,
    }
}

/// The documented list for a model id, allowing a
/// dated suffix form (id-YYYY-MM-DD) as the original
/// does.
fn documented_for(id: &str) -> Option<Vec<&'static str>> {
    if let Some(list) = documented(id) {
        return Some(list);
    }
    // Try stripping a trailing -YYYY-MM-DD.
    let bytes = id.as_bytes();
    if bytes.len() > 11 {
        let suffix = &id[id.len() - 11..];
        let parts: Vec<&str> = suffix.split('-').collect();
        if suffix.starts_with('-')
            && parts.len() == 4
            && parts[1].len() == 4
            && parts[2].len() == 2
            && parts[3].len() == 2
            && suffix.chars().all(|c| c.is_ascii_digit() || c == '-')
        {
            return documented(&id[..id.len() - 11]);
        }
    }
    None
}

/// The thinking level ranks a model supports. Empty
/// when the model does not reason.
pub fn levels_for(model: &ModelEntry) -> Vec<usize> {
    if model.reasoning == Some(false) {
        return Vec::new();
    }
    let efforts: Vec<String> = match &model.reasoning_efforts {
        Some(list) => list.clone(),
        None => documented_for(&model.id)
            .map(|list| list.iter().map(|s| s.to_string()).collect())
            .unwrap_or_default(),
    };
    let mut ranks: Vec<usize> = efforts.iter().filter_map(|w| rank(w)).collect();
    ranks.sort_unstable();
    ranks.dedup();
    ranks
}

/// The level a request resolves to: the requested rank
/// when offered; for off, the model's default effort,
/// else medium, else the first level; otherwise the
/// highest offered level at or below the request, else
/// the first level. None when the model offers none.
pub fn selected(model: &ModelEntry, requested: usize) -> Option<usize> {
    let levels = levels_for(model);
    if levels.contains(&requested) {
        return Some(requested);
    }
    if requested == 0 {
        if let Some(default) = model
            .default_reasoning_effort
            .as_deref()
            .and_then(rank)
            .filter(|r| levels.contains(r))
        {
            return Some(default);
        }
        if levels.contains(&3) {
            return Some(3);
        }
        return levels.first().copied();
    }
    levels
        .iter()
        .filter(|r| **r <= requested)
        .max()
        .copied()
        .or_else(|| levels.first().copied())
}

/// The wire effort word for a request, when the model
/// reasons at all.
pub fn effort_for(model: &ModelEntry, requested: usize) -> Option<String> {
    selected(model, requested).map(|r| WIRE_NAMES[r].to_owned())
}

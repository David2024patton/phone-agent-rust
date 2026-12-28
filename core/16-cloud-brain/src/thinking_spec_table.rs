//! The thinking spec table (NG10): the family DATA the
//! resolver in `thinking_specs` reads.
//!
//! Per the plan's section 5, the built-in family table is
//! the fallback layer under user custom configs (R5) and
//! catalog data: one home for the level sets, budget
//! numbers, output defaults, host lists, and model tables
//! the family rules use, so the resolver code itself holds
//! no level sets, budget numbers, or output defaults as
//! literals. The matcher functions at the bottom are
//! behavior (hand-rolled equivalents of the original's
//! regexes, since this workspace carries no regex crate);
//! the dispatch order lives in `thinking_specs`, as it
//! does in the original's ThinkingSpecs.kt.
//!
//! Every value here is copied from the original's
//! ThinkingSpecs.kt, ChatGptThinking.kt, and ModelsDev.kt
//! at the lines the plan cites.

use crate::thinking::ThinkingLevel;

/// Hosts that receive the structured reasoning object
/// instead of per-family fields (ThinkingSpecs.kt:99-103).
pub const ROUTER_HOSTS: [&str; 3] = ["openrouter.ai", "api.kilo.ai", "ai-gateway.kilo.ai"];

/// The graded effort set most families offer
/// (ThinkingSpecs.kt:67).
pub const EFFORT_LEVELS: [ThinkingLevel; 3] = [
    ThinkingLevel::Low,
    ThinkingLevel::Medium,
    ThinkingLevel::High,
];

/// The full budget ladder a budget spec deduplicates by
/// computed budget value (ThinkingSpecs.kt:68-69).
pub const BUDGET_LEVELS: [ThinkingLevel; 7] = [
    ThinkingLevel::Off,
    ThinkingLevel::Minimal,
    ThinkingLevel::Low,
    ThinkingLevel::Medium,
    ThinkingLevel::High,
    ThinkingLevel::XHigh,
    ThinkingLevel::Max,
];

// ---- Anthropic family numbers (ThinkingSpecs.kt:208-228) ----

/// Output default for a pre-reasoning Claude (the NONE
/// branch), when the catalog names none.
pub const ANTHROPIC_NONE_OUTPUT_DEFAULT: u64 = 4_096;
/// Output default for an adaptive Claude.
pub const ANTHROPIC_ADAPTIVE_OUTPUT_DEFAULT: u64 = 128_000;
/// Output default for a manual-budget "-4-5" Claude.
pub const ANTHROPIC_MANUAL_OUTPUT_45_DEFAULT: u64 = 64_000;
/// Output default for other manual-budget Claudes.
pub const ANTHROPIC_MANUAL_OUTPUT_DEFAULT: u64 = 32_000;
/// Budget floor for the manual-budget Claude families.
pub const ANTHROPIC_MANUAL_BUDGET_MIN: u64 = 1_024;

// ---- Gemini family numbers (ThinkingSpecs.kt:230-245) ----

/// Gemini 2.5 Pro budget floor.
pub const GEMINI_25_PRO_BUDGET_MIN: u64 = 128;
/// Gemini 2.5 Pro budget ceiling.
pub const GEMINI_25_PRO_BUDGET_MAX: u64 = 32_768;
/// Gemini 2.5 non-Pro budget floor.
pub const GEMINI_25_BUDGET_MIN: u64 = 512;
/// Gemini 2.5 non-Pro budget ceiling.
pub const GEMINI_25_BUDGET_MAX: u64 = 24_576;
/// Gemini output default across the 2.5 and 3/4 families.
pub const GEMINI_OUTPUT_DEFAULT: u64 = 65_536;

/// The ChatGPT family's standard wire set
/// (ChatGptThinking.kt:14), kept as named data for the
/// documented table's tests.
#[allow(dead_code)]
pub const CHATGPT_STANDARD_WIRE: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The documented ChatGPT model table (ChatGptThinking.kt:
/// 15-31): model id to the wire names it offers. An
/// account-reported vocabulary wins over this table; a
/// dated variant (`<id>-YYYY-MM-DD`) matches its base id's
/// row. The standard rows are written out in full so the
/// table stays plain data.
pub const CHATGPT_DOCUMENTED: [(&str, &[&str]); 15] = [
    ("gpt-6.1-sol", &["low", "medium", "high", "xhigh", "max"]),
    ("gpt-6-astra", &["low", "medium", "high", "xhigh", "max"]),
    (
        "gpt-6-sol",
        &["none", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "gpt-6-luna",
        &["none", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "gpt-5.6",
        &["none", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "gpt-5.6-sol",
        &["none", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "gpt-5.6-terra",
        &["none", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "gpt-5.6-luna",
        &["none", "low", "medium", "high", "xhigh", "max"],
    ),
    ("gpt-5.5", &["none", "low", "medium", "high", "xhigh"]),
    ("gpt-5.4", &["none", "low", "medium", "high", "xhigh"]),
    ("gpt-5.3-codex", &["low", "medium", "high", "xhigh"]),
    ("gpt-5.2-codex", &["low", "medium", "high", "xhigh"]),
    ("gpt-5.2", &["none", "low", "medium", "high", "xhigh"]),
    ("gpt-5.1", &["none", "low", "medium", "high"]),
    ("gpt-5", &["minimal", "low", "medium", "high"]),
];

/// The models.dev provider key for a base URL, ported from
/// ModelsDev.providerKeyFor's known-host table. Returns
/// `None` for an unmapped host. The original also refines
/// by matching the catalog's per-provider api URLs (most
/// specific endpoint wins); our catalog does not carry
/// provider api URLs, so the known-host table is the whole
/// rule here, and the catalog lookup's any-provider
/// fallback covers the rest. Path-sensitive rows (the
/// bigmodel and z.ai coding-plan keys, the opencode zen/go
/// split) are honored from the URL path.
pub fn provider_key_for_url(base_url: &str) -> Option<String> {
    let (host, path) = split_host_path(base_url)?;
    let key = match host.as_str() {
        "openrouter.ai" => "openrouter",
        "api.kilo.ai" | "ai-gateway.kilo.ai" => "kilo",
        "api.openai.com" => "openai",
        "api.anthropic.com" => "anthropic",
        "generativelanguage.googleapis.com" => "google",
        "api.deepseek.com" => "deepseek",
        "api.groq.com" => "groq",
        "api.mistral.ai" => "mistral",
        "api.moonshot.ai" => "moonshotai",
        "api.moonshot.cn" => "moonshotai-cn",
        "api.kimi.com" => "kimi-code-plan-cn",
        "api.kimi.ai" => "kimi-code-plan-global",
        "open.bigmodel.cn" => {
            if path.contains("/coding/") {
                "zhipuai-coding-plan"
            } else {
                "zhipuai"
            }
        }
        "api.z.ai" => {
            if path.contains("/coding/") {
                "zai-coding-plan"
            } else {
                "zai"
            }
        }
        "dashscope.aliyuncs.com" | "dashscope-intl.aliyuncs.com" => "alibaba",
        "api.together.xyz" | "api.together.ai" => "togetherai",
        "api.x.ai" => "xai",
        "opencode.ai" => {
            if path.starts_with("/zen/go") || path.starts_with("/inference/go") {
                "opencode-go"
            } else if path.starts_with("/zen") || path.starts_with("/inference") {
                "opencode"
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(key.to_owned())
}

/// Split a base URL into (lowercased host, path with any
/// trailing slash kept as written). `None` when the URL
/// has no host to speak of. Deliberately small: the same
/// strip the original's URI parse achieves for the URLs
/// the provider store holds.
fn split_host_path(base_url: &str) -> Option<(String, String)> {
    let after_scheme = base_url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(base_url);
    let (authority, path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, ""),
    };
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    if host.is_empty() {
        return None;
    }
    Some((host, path.to_owned()))
}

/// The host of a base URL, lowercased, or `None`.
pub fn host_of(base_url: &str) -> Option<String> {
    split_host_path(base_url).map(|(host, _)| host)
}

/// True when a base URL names a bare-local server
/// (llama.cpp, Ollama, LM Studio) that rejects unknown
/// fields: localhost, 0.0.0.0, 127.*, or a private LAN
/// range (OpenAiCompatProvider.isLocalHost).
pub fn is_local_host(base_url: &str) -> bool {
    let Some(host) = host_of(base_url) else {
        return false;
    };
    if host == "localhost" || host == "0.0.0.0" || host.starts_with("127.") {
        return true;
    }
    if host.starts_with("192.168.") || host.starts_with("10.") {
        return true;
    }
    // 172.16.0.0 to 172.31.255.255.
    if let Some(second) = host
        .strip_prefix("172.")
        .and_then(|rest| rest.split('.').next())
    {
        if let Ok(n) = second.parse::<u32>() {
            return (16..=31).contains(&n);
        }
    }
    false
}

// ---- The family matchers (the original's regexes) ----

/// `^claude-(2|instant|3[-.](?:[0-6]|haiku|opus|sonnet))`:
/// the pre-reasoning Claudes. Prefix match; the rest of the
/// id is unconstrained, as in the original.
pub fn anthropic_none_family(model: &str) -> bool {
    let Some(rest) = model.strip_prefix("claude-") else {
        return false;
    };
    if rest.starts_with('2') || rest.starts_with("instant") {
        return true;
    }
    let Some(after3) = rest.strip_prefix('3') else {
        return false;
    };
    let Some(after_sep) = after3
        .strip_prefix('-')
        .or_else(|| after3.strip_prefix('.'))
    else {
        return false;
    };
    after_sep.starts_with(|c: char| ('0'..='6').contains(&c))
        || after_sep.starts_with("haiku")
        || after_sep.starts_with("opus")
        || after_sep.starts_with("sonnet")
}

/// `claude-(opus|sonnet)-4-[6-9]|claude-(opus|sonnet|haiku)-5|claude-(mythos|fable)`
/// anywhere in the id: the adaptive Claudes.
pub fn anthropic_adaptive_family(model: &str) -> bool {
    for name in ["opus", "sonnet"] {
        let needle = format!("claude-{name}-4-");
        if let Some(idx) = model.find(&needle) {
            let after = &model[idx + needle.len()..];
            if after.starts_with(|c: char| ('6'..='9').contains(&c)) {
                return true;
            }
        }
    }
    for name in ["opus", "sonnet", "haiku"] {
        if model.contains(&format!("claude-{name}-5")) {
            return true;
        }
    }
    model.contains("claude-mythos") || model.contains("claude-fable")
}

/// `^claude-(opus|sonnet|haiku)-4(?:-[015](?:-|$)|-[0-9]{8}$|$)`:
/// the manual-budget Claudes.
pub fn anthropic_manual_family(model: &str) -> bool {
    let Some(rest) = model.strip_prefix("claude-") else {
        return false;
    };
    let Some(after) = ["opus", "sonnet", "haiku"]
        .iter()
        .find_map(|name| rest.strip_prefix(&format!("{name}-4")))
    else {
        return false;
    };
    if after.is_empty() {
        return true;
    }
    let Some(tail) = after.strip_prefix('-') else {
        return false;
    };
    // -[0-9]{8} exactly to the end.
    if tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    // -[015] followed by - or the end.
    let mut chars = tail.chars();
    match chars.next() {
        Some(c) if c == '0' || c == '1' || c == '5' => {
            let rest = chars.as_str();
            rest.is_empty() || rest.starts_with('-')
        }
        _ => false,
    }
}

/// `^o[134]([-.]|$)`: the OpenAI o-series.
pub fn o_series_family(model: &str) -> bool {
    let mut chars = model.chars();
    if chars.next() != Some('o') {
        return false;
    }
    match chars.next() {
        Some('1') | Some('3') | Some('4') => {}
        _ => return false,
    }
    matches!(chars.next(), None | Some('-') | Some('.'))
}

/// The ChatGPT documented levels for a model id: the
/// account-reported vocabulary is not this function's
/// business (the caller checks it first). An exact id
/// match wins; a dated variant (`<id>-YYYY-MM-DD`) matches
/// its base id's row (ChatGptThinking.levels).
pub fn chatgpt_documented_levels(model_id: &str) -> Option<&'static [&'static str]> {
    for (id, levels) in CHATGPT_DOCUMENTED {
        if model_id == id {
            return Some(levels);
        }
        if let Some(tail) = model_id
            .strip_prefix(id)
            .and_then(|rest| rest.strip_prefix('-'))
        {
            if is_date_tail(tail) {
                return Some(levels);
            }
        }
    }
    None
}

/// `YYYY-MM-DD` exactly: 4 digits, dash, 2 digits, dash,
/// 2 digits, nothing after.
fn is_date_tail(tail: &str) -> bool {
    let bytes = tail.as_bytes();
    if bytes.len() != 10 {
        return false;
    }
    bytes.iter().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 {
            *b == b'-'
        } else {
            b.is_ascii_digit()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_keys_follow_the_host_table() {
        assert_eq!(
            provider_key_for_url("https://api.deepseek.com/v1"),
            Some("deepseek".to_owned())
        );
        assert_eq!(
            provider_key_for_url("https://api.moonshot.cn"),
            Some("moonshotai-cn".to_owned())
        );
        assert_eq!(
            provider_key_for_url("https://open.bigmodel.cn/api/coding/paas/v4"),
            Some("zhipuai-coding-plan".to_owned())
        );
        assert_eq!(
            provider_key_for_url("https://api.z.ai/api/paas/v4"),
            Some("zai".to_owned())
        );
        assert_eq!(
            provider_key_for_url("https://opencode.ai/zen/v1"),
            Some("opencode".to_owned())
        );
        assert_eq!(
            provider_key_for_url("https://opencode.ai/zen/go/v1"),
            Some("opencode-go".to_owned())
        );
        assert_eq!(provider_key_for_url("https://example.com/v1"), None);
        assert_eq!(provider_key_for_url(""), None);
    }

    #[test]
    fn local_hosts_are_the_lan_shapes() {
        assert!(is_local_host("http://localhost:11434"));
        assert!(is_local_host("http://127.0.0.1:8080"));
        assert!(is_local_host("http://192.168.1.10:1234"));
        assert!(is_local_host("http://10.0.0.5"));
        assert!(is_local_host("http://172.16.0.2:8080"));
        assert!(is_local_host("http://172.31.255.1"));
        assert!(!is_local_host("http://172.32.0.1"));
        assert!(!is_local_host("https://api.openai.com"));
    }

    #[test]
    fn anthropic_none_family_boundaries() {
        assert!(anthropic_none_family("claude-2"));
        assert!(anthropic_none_family("claude-2.1"));
        assert!(anthropic_none_family("claude-instant-1.2"));
        assert!(anthropic_none_family("claude-3-opus-20240229"));
        assert!(anthropic_none_family("claude-3-5-sonnet"));
        assert!(anthropic_none_family("claude-3.5-sonnet"));
        assert!(anthropic_none_family("claude-3-haiku"));
        // 3-7 and 3.7 are the manual-budget family, not NONE:
        // the digit after the separator is 7, outside [0-6].
        assert!(!anthropic_none_family("claude-3-7-sonnet"));
        assert!(!anthropic_none_family("claude-3.7-sonnet"));
        assert!(!anthropic_none_family("claude-4-opus"));
        assert!(!anthropic_none_family("gpt-5"));
    }

    #[test]
    fn anthropic_adaptive_family_boundaries() {
        assert!(anthropic_adaptive_family("claude-opus-4-6"));
        assert!(anthropic_adaptive_family("claude-sonnet-4-9"));
        assert!(anthropic_adaptive_family("claude-opus-5"));
        assert!(anthropic_adaptive_family("claude-haiku-5-1"));
        assert!(anthropic_adaptive_family("claude-mythos-preview"));
        assert!(anthropic_adaptive_family("claude-fable-5"));
        assert!(!anthropic_adaptive_family("claude-opus-4-5"));
        assert!(!anthropic_adaptive_family("claude-sonnet-4-0"));
        assert!(!anthropic_adaptive_family("claude-3-5-sonnet"));
    }

    #[test]
    fn anthropic_manual_family_boundaries() {
        assert!(anthropic_manual_family("claude-opus-4"));
        assert!(anthropic_manual_family("claude-opus-4-0"));
        assert!(anthropic_manual_family("claude-opus-4-1-20250805"));
        assert!(anthropic_manual_family("claude-sonnet-4-20250514"));
        assert!(anthropic_manual_family("claude-sonnet-4-5"));
        assert!(anthropic_manual_family("claude-sonnet-4-5-20250929"));
        assert!(anthropic_manual_family("claude-haiku-4-5"));
        assert!(!anthropic_manual_family("claude-opus-4-6"));
        assert!(!anthropic_manual_family("claude-opus-4-2"));
        assert!(!anthropic_manual_family("claude-opus-4-55"));
        assert!(!anthropic_manual_family("claude-3-7-sonnet"));
    }

    #[test]
    fn o_series_boundaries() {
        assert!(o_series_family("o1"));
        assert!(o_series_family("o3-mini"));
        assert!(o_series_family("o4"));
        assert!(o_series_family("o1.5"));
        assert!(!o_series_family("o2"));
        assert!(!o_series_family("o10"));
        assert!(!o_series_family("gpt-4o"));
    }

    #[test]
    fn chatgpt_documented_rows_and_dated_variants() {
        assert_eq!(
            chatgpt_documented_levels("gpt-5"),
            Some(&["minimal", "low", "medium", "high"][..])
        );
        assert_eq!(
            chatgpt_documented_levels("gpt-5.5-2026-01-15"),
            Some(&["none", "low", "medium", "high", "xhigh"][..])
        );
        assert_eq!(
            chatgpt_documented_levels("gpt-6.1-sol"),
            Some(&CHATGPT_STANDARD_WIRE[..])
        );
        assert_eq!(chatgpt_documented_levels("gpt-4o"), None);
        assert_eq!(chatgpt_documented_levels("gpt-5x"), None);
        assert_eq!(chatgpt_documented_levels("gpt-5-2026-1-15"), None);
    }
}

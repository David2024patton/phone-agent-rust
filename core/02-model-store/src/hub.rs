//! Hugging Face hub search for local models (NG12).
//!
//! A one-for-one port of the original's `HuggingFaceSearch.kt`:
//! the query building, the response parsing, the gated and
//! private filtering, the parameter sourcing, the safetensors
//! download estimate, the Q4 fit estimate, and the compact
//! count rendering. The HTTP call itself lives in the shell,
//! which rides its own HTTP stack the way the local download
//! code already does; everything that decides what the request
//! says and what the answer means lives here.
//!
//! This fit estimate is a search-result estimate only. It does
//! not replace `fit.rs`, which classifies catalog entries by
//! their exact byte counts. The two rules stay visibly
//! separate: `classify` in `fit.rs` for known sizes, and
//! `likely_fits` here for parameter-count estimates.
//!
//! Diagnostics: this module is pure and logs nothing itself;
//! the JNI wire in app-core records each search, its result
//! count, and each refusal through the app diagnostic log,
//! and the shell mirrors the panel's searches the same way.
//! Telemetry rides the app heartbeat to our own collector
//! (Beacon at pulse.itak.live), never a vendor cloud; a hub
//! search adds no new pulse fields, by design, so no query
//! text ever leaves the phone in a pulse.

use pa_config::Settings;

/// The repository page base the result URL is built from, a
/// protocol constant of the hub, as in the original.
const REPO_BASE: &str = "https://huggingface.co";

/// The expand fields every search asks for, in the original's
/// order. A protocol constant, not a setting.
const EXPAND_FIELDS: [&str; 6] = [
    "downloads",
    "likes",
    "gated",
    "private",
    "lastModified",
    "safetensors",
];

/// Which weight format a hub search looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubFormat {
    /// GGUF weights, the format the local engine loads today.
    Gguf,
    /// Safetensors weights.
    Safetensors,
}

impl HubFormat {
    /// The wire word the shell and the JNI use for this format.
    pub fn wire(self) -> &'static str {
        match self {
            HubFormat::Gguf => "gguf",
            HubFormat::Safetensors => "safetensors",
        }
    }

    /// Parse the wire word; an unknown word is no format.
    pub fn from_wire(word: &str) -> Option<HubFormat> {
        match word {
            "gguf" => Some(HubFormat::Gguf),
            "safetensors" => Some(HubFormat::Safetensors),
            _ => None,
        }
    }
}

/// The hub's sort orders, with the wire value each one sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubSort {
    /// Most downloads first. The panel's default.
    Popular,
    /// Trending first.
    Trending,
    /// Newest first.
    Newest,
    /// Most liked first.
    Liked,
}

impl HubSort {
    /// The `sort` parameter value this order sends.
    pub fn parameter(self) -> &'static str {
        match self {
            HubSort::Popular => "downloads",
            HubSort::Trending => "trendingScore",
            HubSort::Newest => "lastModified",
            HubSort::Liked => "likes",
        }
    }

    /// The wire word the shell and the JNI use for this order.
    pub fn wire(self) -> &'static str {
        match self {
            HubSort::Popular => "popular",
            HubSort::Trending => "trending",
            HubSort::Newest => "newest",
            HubSort::Liked => "liked",
        }
    }

    /// Parse the wire word; an unknown word is no order.
    pub fn from_wire(word: &str) -> Option<HubSort> {
        match word {
            "popular" => Some(HubSort::Popular),
            "trending" => Some(HubSort::Trending),
            "newest" => Some(HubSort::Newest),
            "liked" => Some(HubSort::Liked),
            _ => None,
        }
    }
}

/// One repository from a Hugging Face search. Sizes are
/// estimates until the files are listed.
#[derive(Debug, Clone, PartialEq)]
pub struct HubModel {
    /// Full `author/name` repository id.
    pub repository: String,
    /// Download count the hub reports.
    pub downloads: u64,
    /// Like count the hub reports.
    pub likes: u64,
    /// Parameter count when the hub or the name names one.
    pub parameters: Option<u64>,
    /// Weight download size for safetensors, from the
    /// parameter counts and dtypes. Always `None` for GGUF.
    pub download_bytes: Option<u64>,
    /// The `lastModified` string, when the hub sent one.
    pub updated: Option<String>,
    /// The format this result was searched under.
    pub format: HubFormat,
}

impl HubModel {
    /// The part before the slash.
    pub fn author(&self) -> &str {
        self.repository.split('/').next().unwrap_or("")
    }

    /// The part after the slash.
    pub fn name(&self) -> &str {
        self.repository.split('/').nth(1).unwrap_or("")
    }

    /// The repository page URL.
    pub fn url(&self) -> String {
        format!("{REPO_BASE}/{}", self.repository)
    }

    /// Rough size of the Q4 GGUF the local engine would
    /// load, from the parameter count.
    pub fn estimated_q4_bytes(&self, settings: &Settings) -> Option<u64> {
        self.parameters
            .map(|p| (p as f64 * settings.hub_fit_q4_bytes_per_parameter) as u64)
    }

    /// True when the estimate fits this phone, or when the
    /// size is unknown. An unsupported device fits nothing.
    /// Separate from `fit::classify` on purpose: that rule
    /// judges exact file sizes, this one judges estimates.
    pub fn likely_fits(&self, supported: bool, total_ram: u64, settings: &Settings) -> bool {
        let Some(size) = self.estimated_q4_bytes(settings) else {
            return supported;
        };
        supported
            && (size + settings.hub_fit_runtime_overhead_bytes) as f64
                <= total_ram as f64 * settings.hub_fit_ram_fraction
    }
}

/// Whether the device can run local models at all, from its
/// primary ABI: `arm64-v8a` or `x86_64`, as in the original's
/// device profile.
pub fn device_supported(abi: &str) -> bool {
    abi == "arm64-v8a" || abi == "x86_64"
}

/// The plain-words refusal for a non-success hub status, in
/// the original's exact wording.
pub fn error_for_status(status: u32) -> String {
    if status == 429 {
        "Hugging Face is busy. Try again in a moment.".to_string()
    } else {
        format!("Hugging Face returned HTTP {status}.")
    }
}

/// The refusal for an oversized hub response, in the
/// original's exact wording.
pub fn too_large_error() -> &'static str {
    "Hugging Face sent more data than expected."
}

/// Percent-encode one query value the way a URL builder does:
/// unreserved characters pass, everything else is `%XX`.
fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Build the search URL exactly as the original builds it:
/// the trimmed query capped at the named character limit and
/// omitted when blank, the format's filter parameters, the
/// sort, direction -1, the limit clamped to 1..=the named
/// maximum, and the six expand fields in order.
pub fn build_url(
    query: &str,
    format: HubFormat,
    sort: HubSort,
    limit: u32,
    settings: &Settings,
) -> String {
    let mut url = settings.hub_search_base_url.clone();
    let mut params: Vec<(String, String)> = Vec::new();
    let trimmed = query.trim();
    if !trimmed.is_empty() {
        let capped: String = trimmed
            .chars()
            .take(settings.hub_search_query_max_chars as usize)
            .collect();
        params.push(("search".to_string(), capped));
    }
    match format {
        HubFormat::Gguf => {
            params.push(("filter".to_string(), "gguf".to_string()));
            params.push(("filter".to_string(), "text-generation".to_string()));
        }
        HubFormat::Safetensors => {
            params.push(("filter".to_string(), "safetensors".to_string()));
            params.push(("pipeline_tag".to_string(), "text-generation".to_string()));
        }
    }
    params.push(("sort".to_string(), sort.parameter().to_string()));
    params.push(("direction".to_string(), "-1".to_string()));
    let clamped = limit.clamp(1, settings.hub_search_limit_max.max(1));
    params.push(("limit".to_string(), clamped.to_string()));
    for field in EXPAND_FIELDS {
        params.push(("expand[]".to_string(), field.to_string()));
    }
    let query_string = params
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    url.push('?');
    url.push_str(&query_string);
    url
}

/// The repository id rule, matching the original's regex
/// `[A-Za-z0-9_.-]{1,96}/[A-Za-z0-9_.-]{1,96}` as a full match.
fn valid_repository(id: &str) -> bool {
    let mut parts = id.split('/');
    let (Some(author), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    [author, name].iter().all(|part| {
        !part.is_empty()
            && part.chars().count() <= 96
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
    })
}

/// Bytes per value for a safetensors dtype name, the
/// original's table: 8 for the 64-bit kinds, 4 for the
/// 32-bit kinds, 1 for the small kinds, 2 for everything
/// else including F16 and BF16.
pub fn dtype_bytes(dtype: &str) -> u64 {
    match dtype.to_ascii_uppercase().as_str() {
        "F64" | "I64" | "U64" => 8,
        "F32" | "I32" | "U32" => 4,
        "BOOL" | "I8" | "U8" | "F8_E4M3" | "F8_E5M2" => 1,
        _ => 2,
    }
}

/// Reads "7B", "1.5B" or "135M" from a repository name.
/// Returns null when the name carries no size. A port of
/// the original's regex
/// `(?<![A-Za-z0-9.])(\d+(?:\.\d+)?)([BbMm])(?![A-Za-z])`.
pub fn parse_parameter_count(name: &str) -> Option<u64> {
    let chars: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // The lookbehind: the character before the number
        // must not be a letter, a digit, or a dot.
        if i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '.') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i < chars.len() && chars[i] == '.' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 {
                i = j;
            }
        }
        if i >= chars.len() || !matches!(chars[i], 'B' | 'b' | 'M' | 'm') {
            continue;
        }
        // The lookahead: the character after the unit must
        // not be a letter.
        if i + 1 < chars.len() && chars[i + 1].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let number: String = chars[start..i].iter().collect();
        let value: f64 = number.parse().ok()?;
        let unit = if chars[i].eq_ignore_ascii_case(&'b') {
            1_000_000_000.0
        } else {
            1_000_000.0
        };
        let count = (value * unit) as u64;
        return if count > 0 { Some(count) } else { None };
    }
    None
}

/// Parse a hub response body into result rows, in the
/// original's shape: invalid ids, gated repositories, and
/// private repositories are dropped silently. A body over
/// the named response cap is refused whole with the
/// original's message.
pub fn parse_response(
    text: &str,
    format: HubFormat,
    settings: &Settings,
) -> Result<Vec<HubModel>, String> {
    if text.len() as u64 > settings.hub_search_response_max_bytes {
        return Err(too_large_error().to_string());
    }
    let root: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("Hugging Face sent unreadable data: {e}"))?;
    let Some(items) = root.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let Some(id) = obj.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        if !valid_repository(id) {
            continue;
        }
        // Gated repositories ("auto" or "manual") and private
        // ones need a login this app never asks for.
        let gated = matches!(
            obj.get("gated"),
            Some(serde_json::Value::Bool(true)) | Some(serde_json::Value::String(_))
        );
        let private = matches!(obj.get("private"), Some(serde_json::Value::Bool(true)));
        if gated || private {
            continue;
        }
        let weights = obj.get("safetensors").and_then(|v| v.as_object());
        let total = weights
            .and_then(|w| w.get("total"))
            .and_then(|v| v.as_u64());
        let parameters = if format == HubFormat::Safetensors {
            total
        } else {
            total.or_else(|| parse_parameter_count(id.split('/').nth(1).unwrap_or("")))
        };
        let download_bytes = if format == HubFormat::Safetensors {
            weights
                .and_then(|w| w.get("parameters"))
                .and_then(|v| v.as_object())
                .map(|map| {
                    map.iter().fold(0u128, |acc, (dtype, count)| {
                        acc + (count.as_u64().unwrap_or(0) as u128) * dtype_bytes(dtype) as u128
                    })
                })
                .filter(|sum| *sum > 0)
                .map(|sum| sum.min(u64::MAX as u128) as u64)
        } else {
            None
        };
        out.push(HubModel {
            repository: id.to_string(),
            downloads: obj.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
            likes: obj.get("likes").and_then(|v| v.as_u64()).unwrap_or(0),
            parameters,
            download_bytes,
            updated: obj
                .get("lastModified")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            format,
        });
    }
    Ok(out)
}

/// 1_234 renders "1.2K", 3_400_000 renders "3.4M".
pub fn compact_count(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.1}B", value as f64 / 1e9)
    } else if value >= 1_000_000 {
        format!("{:.1}M", value as f64 / 1e6)
    } else if value >= 1_000 {
        format!("{:.1}K", value as f64 / 1e3)
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn url_gguf_matches_the_original_shape() {
        let url = build_url("qwen", HubFormat::Gguf, HubSort::Popular, 25, &settings());
        assert_eq!(
            url,
            "https://huggingface.co/api/models?search=qwen&filter=gguf\
             &filter=text-generation&sort=downloads&direction=-1&limit=25\
             &expand%5B%5D=downloads&expand%5B%5D=likes&expand%5B%5D=gated\
             &expand%5B%5D=private&expand%5B%5D=lastModified&expand%5B%5D=safetensors"
        );
    }

    #[test]
    fn url_safetensors_uses_pipeline_tag_and_sort_values() {
        let s = settings();
        for (sort, wire) in [
            (HubSort::Popular, "downloads"),
            (HubSort::Trending, "trendingScore"),
            (HubSort::Newest, "lastModified"),
            (HubSort::Liked, "likes"),
        ] {
            let url = build_url("", HubFormat::Safetensors, sort, 25, &s);
            assert!(url.contains("filter=safetensors"), "{url}");
            assert!(url.contains("pipeline_tag=text-generation"), "{url}");
            assert!(url.contains(&format!("sort={wire}")), "{url}");
            assert!(!url.contains("search="), "blank query is omitted: {url}");
        }
    }

    #[test]
    fn url_caps_the_query_and_clamps_the_limit() {
        let s = settings();
        let long = "a".repeat(130);
        let url = build_url(&long, HubFormat::Gguf, HubSort::Popular, 500, &s);
        let sent = url
            .split("search=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .unwrap_or("");
        assert_eq!(sent.chars().count(), 120);
        assert!(url.contains("limit=100"), "{url}");
        let low = build_url("x", HubFormat::Gguf, HubSort::Popular, 0, &s);
        assert!(low.contains("limit=1"), "{low}");
    }

    #[test]
    fn parse_drops_gated_private_and_invalid() {
        let body = r#"[
            {"id":"fixture/Tiny-135M-GGUF","downloads":1234,"likes":34},
            {"id":"fixture/Gated-GGUF","gated":"auto"},
            {"id":"fixture/GatedBool-GGUF","gated":true},
            {"id":"fixture/Private-GGUF","private":true},
            {"id":"bad id with spaces","downloads":1},
            {"id":"noslash","downloads":1}
        ]"#;
        let rows = parse_response(body, HubFormat::Gguf, &settings()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].repository, "fixture/Tiny-135M-GGUF");
        assert_eq!(rows[0].author(), "fixture");
        assert_eq!(rows[0].name(), "Tiny-135M-GGUF");
        assert_eq!(
            rows[0].url(),
            "https://huggingface.co/fixture/Tiny-135M-GGUF"
        );
        assert_eq!(rows[0].parameters, Some(135_000_000));
        assert_eq!(rows[0].download_bytes, None);
    }

    #[test]
    fn parse_gguf_prefers_the_safetensors_total() {
        let body = r#"[{"id":"fixture/Model-7B-GGUF","safetensors":{"total":8000000000}}]"#;
        let rows = parse_response(body, HubFormat::Gguf, &settings()).unwrap();
        assert_eq!(rows[0].parameters, Some(8_000_000_000));
    }

    #[test]
    fn parse_safetensors_computes_download_bytes() {
        // F16 is 2 bytes: 1e9 params at F16 is 2,000,000,000 bytes.
        let body = r#"[{"id":"fixture/Weights","downloads":5,"likes":2,
            "safetensors":{"total":1000000000,"parameters":{"F16":1000000000}}}]"#;
        let rows = parse_response(body, HubFormat::Safetensors, &settings()).unwrap();
        assert_eq!(rows[0].parameters, Some(1_000_000_000));
        assert_eq!(rows[0].download_bytes, Some(2_000_000_000));
    }

    #[test]
    fn parse_safetensors_zero_total_gives_no_estimate() {
        let body = r#"[{"id":"fixture/Empty","safetensors":{"total":0,"parameters":{}}}]"#;
        let rows = parse_response(body, HubFormat::Safetensors, &settings()).unwrap();
        assert_eq!(rows[0].download_bytes, None);
    }

    #[test]
    fn parse_refuses_an_oversized_body() {
        let mut s = settings();
        s.hub_search_response_max_bytes = 8;
        let err = parse_response("[{\"id\":\"a/b\"}]", HubFormat::Gguf, &s).unwrap_err();
        assert_eq!(err, "Hugging Face sent more data than expected.");
    }

    #[test]
    fn status_errors_match_the_original_wording() {
        assert_eq!(
            error_for_status(429),
            "Hugging Face is busy. Try again in a moment."
        );
        assert_eq!(error_for_status(503), "Hugging Face returned HTTP 503.");
    }

    #[test]
    fn parameter_count_reads_name_tokens() {
        assert_eq!(parse_parameter_count("Tiny-135M-GGUF"), Some(135_000_000));
        assert_eq!(parse_parameter_count("Model-7B"), Some(7_000_000_000));
        assert_eq!(parse_parameter_count("Model-1.5B-Q4"), Some(1_500_000_000));
        assert_eq!(parse_parameter_count("PlainName"), None);
        // A size glued to a letter is not a token.
        assert_eq!(parse_parameter_count("X7B"), None);
        // A unit followed by a letter is not a token.
        assert_eq!(parse_parameter_count("Model-7Billion"), None);
    }

    #[test]
    fn dtype_table_matches_the_original() {
        assert_eq!(dtype_bytes("F64"), 8);
        assert_eq!(dtype_bytes("I32"), 4);
        assert_eq!(dtype_bytes("BOOL"), 1);
        assert_eq!(dtype_bytes("F8_E4M3"), 1);
        assert_eq!(dtype_bytes("F16"), 2);
        assert_eq!(dtype_bytes("BF16"), 2);
        assert_eq!(dtype_bytes("SOMETHING_NEW"), 2);
    }

    #[test]
    fn fit_estimate_uses_q4_overhead_and_the_ram_fraction() {
        let s = settings();
        let ram = 8_000_000_000u64;
        let tiny = HubModel {
            repository: "fixture/Tiny-135M-GGUF".into(),
            downloads: 0,
            likes: 0,
            parameters: Some(135_000_000),
            download_bytes: None,
            updated: None,
            format: HubFormat::Gguf,
        };
        assert!(tiny.likely_fits(true, ram, &s));
        let huge = HubModel {
            parameters: Some(70_000_000_000),
            ..tiny.clone()
        };
        assert!(!huge.likely_fits(true, ram, &s));
        // Unknown size fits on a supported device only.
        let unknown = HubModel {
            parameters: None,
            ..tiny.clone()
        };
        assert!(unknown.likely_fits(true, ram, &s));
        assert!(!unknown.likely_fits(false, ram, &s));
        assert!(!tiny.likely_fits(false, ram, &s));
    }

    #[test]
    fn supported_abis_match_the_original() {
        assert!(device_supported("arm64-v8a"));
        assert!(device_supported("x86_64"));
        assert!(!device_supported("armeabi-v7a"));
    }

    #[test]
    fn compact_counts_match_the_original() {
        assert_eq!(compact_count(999), "999");
        assert_eq!(compact_count(1_234), "1.2K");
        assert_eq!(compact_count(3_400_000), "3.4M");
        assert_eq!(compact_count(2_500_000_000), "2.5B");
    }
}

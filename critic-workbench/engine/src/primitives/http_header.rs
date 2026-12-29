//! The `http_header` primitive (spec section 3): policy
//! checks over a URL target's captured response headers and
//! cookies. A rule names one header and one check:
//!
//! - `present`: fire when the header is absent.
//! - `absent`: fire for every value present.
//! - `value_matches`: fire when the header is absent or no
//!   value matches the rule's regex.
//! - `value_not_matches`: fire for every value that matches
//!   the rule's regex.
//! - `cookie_flags`: Set-Cookie only; fire for every cookie
//!   missing one of the required flags (a flag is a name
//!   like `HttpOnly` or a name=value pair like
//!   `SameSite=Lax`, compared case-insensitively).
//!
//! A snapshot with no http capture has nothing to check:
//! the rule evaluates to no findings, never a refusal (URL
//! header capture is an upstream snapshot concern).

use serde::Deserialize;

use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, compile_regex, finding};

#[derive(Debug, Deserialize)]
struct HttpHeaderSpec {
    header: String,
    check: String,
    #[serde(default)]
    pattern: Option<String>,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    message: String,
}

const CHECKS: &[&str] = &[
    "absent",
    "cookie_flags",
    "present",
    "value_matches",
    "value_not_matches",
];

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: HttpHeaderSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid http_header spec: {e}"),
            });
            return;
        }
    };
    if !CHECKS.contains(&spec.check.as_str()) {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: format!("unknown http_header check {}", spec.check),
        });
        return;
    }
    let want_pattern = spec.check == "value_matches" || spec.check == "value_not_matches";
    let pattern = if want_pattern {
        let pat = match &spec.pattern {
            Some(p) => p,
            None => {
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason: format!("http_header check {} requires a pattern", spec.check),
                });
                return;
            }
        };
        match compile_regex(pat, cfg) {
            Ok(r) => Some(r),
            Err(e) => {
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason: format!("pattern: {e}"),
                });
                return;
            }
        }
    } else {
        None
    };
    let is_cookie = spec.header.eq_ignore_ascii_case("set-cookie");
    if spec.check == "cookie_flags" && !is_cookie {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: "cookie_flags applies to the Set-Cookie header only".to_string(),
        });
        return;
    }
    if spec.check == "cookie_flags" && spec.flags.is_empty() {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: "cookie_flags requires at least one required flag".to_string(),
        });
        return;
    }

    let http = match &snap.http {
        Some(h) => h,
        None => return,
    };
    let path = if http.final_url.is_empty() {
        "http-response".to_string()
    } else {
        http.final_url.clone()
    };
    // Values for the named header, in recorded order. The
    // set_cookies list joins the Set-Cookie header values.
    let mut values: Vec<String> = Vec::new();
    for (name, vals) in &http.headers {
        if name.eq_ignore_ascii_case(&spec.header) {
            values.extend(vals.iter().cloned());
        }
    }
    if is_cookie {
        values.extend(http.set_cookies.iter().cloned());
    }

    let (per_file_cap, total_cap) = caps(rule, cfg);
    let cap = per_file_cap.min(total_cap);
    let mut emitted = 0usize;
    let mut push = |line: usize, quote: String, findings: &mut Vec<EngineFinding>| {
        if emitted < cap {
            findings.push(finding(rule, &path, line, quote, &spec.message));
            emitted += 1;
        }
    };

    match spec.check.as_str() {
        "present" => {
            if values.is_empty() {
                push(0, String::new(), findings);
            }
        }
        "absent" => {
            for (i, v) in values.iter().enumerate() {
                push(i + 1, cap_quote(v), findings);
            }
        }
        "value_matches" => {
            let re = pattern.as_ref().expect("pattern checked above");
            if values.is_empty() {
                push(0, String::new(), findings);
            } else if !values.iter().any(|v| re.is_match(v)) {
                push(1, cap_quote(&values[0]), findings);
            }
        }
        "value_not_matches" => {
            let re = pattern.as_ref().expect("pattern checked above");
            for (i, v) in values.iter().enumerate() {
                if re.is_match(v) {
                    push(i + 1, cap_quote(v), findings);
                }
            }
        }
        "cookie_flags" => {
            if values.is_empty() {
                push(0, String::new(), findings);
            } else {
                for (i, v) in values.iter().enumerate() {
                    if !cookie_has_flags(v, &spec.flags) {
                        push(i + 1, cap_quote(v), findings);
                    }
                }
            }
        }
        _ => unreachable!("check validated above"),
    }
}

/// A finding quote: the value trimmed and capped, the same
/// shape line_of produces for file findings.
fn cap_quote(value: &str) -> String {
    value.trim().chars().take(300).collect()
}

/// Whether one Set-Cookie value carries every required
/// flag. Cookie attributes are the `;`-separated parts
/// after the cookie pair; names and values compare
/// case-insensitively.
fn cookie_has_flags(cookie: &str, required: &[String]) -> bool {
    let parts: Vec<&str> = cookie.split(';').collect();
    let attrs: Vec<(&str, Option<&str>)> = parts[1..]
        .iter()
        .map(|p| {
            let p = p.trim();
            match p.split_once('=') {
                Some((n, v)) => (n.trim(), Some(v.trim())),
                None => (p, None),
            }
        })
        .collect();
    required.iter().all(|req| {
        let (name, want_val) = match req.split_once('=') {
            Some((n, v)) => (n.trim(), Some(v.trim())),
            None => (req.trim(), None),
        };
        attrs.iter().any(|(n, v)| {
            n.eq_ignore_ascii_case(name)
                && match (want_val, v) {
                    (None, _) => true,
                    (Some(w), Some(got)) => got.eq_ignore_ascii_case(w),
                    (Some(_), None) => false,
                }
        })
    })
}

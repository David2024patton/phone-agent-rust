//! The `html_dom` primitive (spec section 3): element and
//! attribute hygiene over HTML content. The tag scanner is a
//! small deterministic tokenizer, not a full HTML parser: it
//! finds opening tags, parses their attributes (quoted or
//! bare), and skips comments and closing tags. That is the
//! whole surface the seed rules need (img alt hygiene,
//! anchor href shape), and it keeps the engine dependency
//! light and its behavior easy to pin in tests.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::glob::file_selected;
use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, compile_regex, finding, line_of};

#[derive(Debug, Deserialize)]
struct HtmlDomSpec {
    #[serde(default)]
    file_globs: Vec<String>,
    #[serde(default)]
    exclude_globs: Vec<String>,
    element: String,
    /// Fire when this attribute is absent or empty.
    #[serde(default)]
    require_attr_nonempty: Option<String>,
    /// The element is only in scope when this attribute is
    /// present and non-empty (a content img needs a src).
    #[serde(default)]
    require_attr_present: Option<String>,
    /// Fire when this attribute's value matches the pattern.
    #[serde(default)]
    attr_pattern: Option<AttrPattern>,
    /// Elements carrying any of these attribute values are
    /// exempt (decorative markers such as aria-hidden).
    #[serde(default)]
    exclude_if_attr: BTreeMap<String, Vec<String>>,
    /// Skip the element when its src contains any of these
    /// (case-insensitive): tracking pixels and spacers.
    #[serde(default)]
    src_exclude_substrings: Vec<String>,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
struct AttrPattern {
    attr: String,
    pattern: String,
}

struct Tag {
    attrs: Vec<(String, String)>,
    start: usize,
    raw: String,
}

impl Tag {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Scan content for opening tags named `want` (case-insensitive).
fn scan_tags(content: &str, want: &str) -> Vec<Tag> {
    let bytes = content.as_bytes();
    let mut tags = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if content[i..].starts_with("<!--") {
            match content[i + 4..].find("-->") {
                Some(off) => {
                    i += 4 + off + 3;
                    continue;
                }
                None => break,
            }
        }
        let mut j = i + 1;
        if j < bytes.len() && bytes[j] == b'/' {
            i += 1;
            continue; // closing tag
        }
        let name_start = j;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-') {
            j += 1;
        }
        if j == name_start {
            i += 1;
            continue;
        }
        let name = content[name_start..j].to_ascii_lowercase();
        if name != want {
            i = j.max(i + 1);
            continue;
        }
        // Parse attributes until '>'.
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut k = j;
        while k < bytes.len() && bytes[k] != b'>' {
            while k < bytes.len() && (bytes[k].is_ascii_whitespace() || bytes[k] == b'/') {
                k += 1;
            }
            if k >= bytes.len() || bytes[k] == b'>' {
                break;
            }
            let a_start = k;
            while k < bytes.len()
                && !bytes[k].is_ascii_whitespace()
                && bytes[k] != b'='
                && bytes[k] != b'>'
                && bytes[k] != b'/'
            {
                k += 1;
            }
            let a_name = content[a_start..k].to_ascii_lowercase();
            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            let mut a_val = String::new();
            if k < bytes.len() && bytes[k] == b'=' {
                k += 1;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && (bytes[k] == b'"' || bytes[k] == b'\'') {
                    let q = bytes[k];
                    k += 1;
                    let v_start = k;
                    while k < bytes.len() && bytes[k] != q {
                        k += 1;
                    }
                    a_val = content[v_start..k].to_string();
                    if k < bytes.len() {
                        k += 1;
                    }
                } else {
                    let v_start = k;
                    while k < bytes.len() && !bytes[k].is_ascii_whitespace() && bytes[k] != b'>' {
                        k += 1;
                    }
                    a_val = content[v_start..k].to_string();
                }
            }
            if !a_name.is_empty() {
                attrs.push((a_name, a_val));
            }
        }
        let end = if k < bytes.len() { k + 1 } else { k };
        tags.push(Tag {
            attrs,
            start: i,
            raw: content[i..end].to_string(),
        });
        i = end.max(i + 1);
    }
    tags
}

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: HtmlDomSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid html_dom spec: {e}"),
            });
            return;
        }
    };
    let element = spec.element.to_ascii_lowercase();
    let attr_re = match &spec.attr_pattern {
        Some(ap) => match compile_regex(&ap.pattern, cfg) {
            Ok(r) => Some(r),
            Err(e) => {
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason: format!("attr_pattern: {e}"),
                });
                return;
            }
        },
        None => None,
    };
    let globs: Vec<String> = if spec.file_globs.is_empty() {
        vec!["**/*.html".to_string(), "**/*.htm".to_string()]
    } else {
        spec.file_globs.clone()
    };
    let (per_file_cap, total_cap) = caps(rule, cfg);
    let mut total = 0usize;
    for file in &snap.files {
        if total >= total_cap {
            break;
        }
        if !file_selected(&globs, &spec.exclude_globs, &file.path) {
            continue;
        }
        let mut in_file = 0usize;
        for tag in scan_tags(&file.content, &element) {
            if in_file >= per_file_cap || total >= total_cap {
                break;
            }
            if exempt(&spec, &tag) {
                continue;
            }
            if let Some(req) = &spec.require_attr_present {
                match tag.attr(req) {
                    Some(v) if !v.trim().is_empty() => {}
                    _ => continue,
                }
            }
            let mut fire = false;
            if let Some(req) = &spec.require_attr_nonempty {
                match tag.attr(req) {
                    Some(v) if !v.trim().is_empty() => {}
                    _ => fire = true,
                }
            }
            if let (Some(ap), Some(re)) = (&spec.attr_pattern, &attr_re) {
                if let Some(v) = tag.attr(&ap.attr) {
                    if re.is_match(v) {
                        fire = true;
                    }
                }
            }
            if !fire {
                continue;
            }
            let (line, _q) = line_of(&file.content, tag.start);
            let quote: String = tag.raw.trim().chars().take(300).collect();
            findings.push(finding(rule, &file.path, line, quote, &spec.message));
            in_file += 1;
            total += 1;
        }
    }
}

fn exempt(spec: &HtmlDomSpec, tag: &Tag) -> bool {
    for (name, values) in &spec.exclude_if_attr {
        if let Some(v) = tag.attr(name) {
            if values.iter().any(|x| x.eq_ignore_ascii_case(v.trim())) {
                return true;
            }
        }
    }
    if !spec.src_exclude_substrings.is_empty() {
        if let Some(src) = tag.attr("src") {
            let lower = src.to_ascii_lowercase();
            if spec
                .src_exclude_substrings
                .iter()
                .any(|s| lower.contains(&s.to_ascii_lowercase()))
            {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::scan_tags;

    #[test]
    fn scanner_reads_quoted_and_bare_attrs() {
        let html = "<p>x</p><img src=\"hero.png\" alt=''><img src=spacer.gif alt=\"dot\">";
        let tags = scan_tags(html, "img");
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].attr("src"), Some("hero.png"));
        assert_eq!(tags[0].attr("alt"), Some(""));
        assert_eq!(tags[1].attr("src"), Some("spacer.gif"));
    }

    #[test]
    fn scanner_skips_comments_and_closing_tags() {
        let html = "<!-- <img src=\"hidden.png\"> --></img><img src=\"shown.png\">";
        let tags = scan_tags(html, "img");
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].attr("src"), Some("shown.png"));
    }
}

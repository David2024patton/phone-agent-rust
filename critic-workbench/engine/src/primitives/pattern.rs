//! The `pattern` primitive (spec section 3): a linear-time
//! regex search over file contents, with context guards.
//! Guards are evaluated against the primary match's own text:
//! every must_also_match regex must match inside it, and no
//! must_not_match regex may. That makes a guard a property of
//! the matched construct (one fetch call, one comparison),
//! not of the whole file.

use serde::Deserialize;

use crate::glob::file_selected;
use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, compile_regex, finding, line_of};

#[derive(Debug, Deserialize)]
struct PatternSpec {
    pattern: String,
    #[serde(default)]
    file_globs: Vec<String>,
    #[serde(default)]
    exclude_globs: Vec<String>,
    #[serde(default)]
    must_also_match: Option<OneOrMany>,
    #[serde(default)]
    must_not_match: Option<OneOrMany>,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    fn list(&self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: PatternSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid pattern spec: {e}"),
            });
            return;
        }
    };
    let main = match compile_regex(&spec.pattern, cfg) {
        Ok(r) => r,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("pattern: {e}"),
            });
            return;
        }
    };
    let mut guards: Vec<(bool, regex::Regex)> = Vec::new();
    for (must, group) in [
        (true, &spec.must_also_match),
        (false, &spec.must_not_match),
    ] {
        if let Some(g) = group {
            for pat in g.list() {
                match compile_regex(&pat, cfg) {
                    Ok(r) => guards.push((must, r)),
                    Err(e) => {
                        refusals.push(Refusal {
                            rule_id: rule.id.clone(),
                            primitive: rule.primitive.clone(),
                            reason: format!("guard pattern: {e}"),
                        });
                        return;
                    }
                }
            }
        }
    }
    let (per_file_cap, total_cap) = caps(rule, cfg);
    let mut total = 0usize;
    for file in &snap.files {
        if total >= total_cap {
            break;
        }
        if !file_selected(&spec.file_globs, &spec.exclude_globs, &file.path) {
            continue;
        }
        let mut in_file = 0usize;
        for m in main.find_iter(&file.content) {
            if in_file >= per_file_cap || total >= total_cap {
                break;
            }
            let text = m.as_str();
            let mut ok = true;
            for (must, re) in &guards {
                if re.is_match(text) != *must {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let (line, quote) = line_of(&file.content, m.start());
            findings.push(finding(rule, &file.path, line, quote, &spec.message));
            in_file += 1;
            total += 1;
        }
    }
}

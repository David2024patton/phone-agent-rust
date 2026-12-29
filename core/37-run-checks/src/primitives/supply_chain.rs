//! The `supply_chain` primitive (spec section 3): checks
//! over dependency manifests and lockfiles. Sources are the
//! snapshot's manifest sources (types::Snapshot::
//! manifest_sources), so a manifest counts wherever the
//! repo keeps it. One check per rule:
//!
//! - `lifecycle_hook`: package.json carries a preinstall,
//!   install or postinstall script. With `hook_pattern`,
//!   only scripts whose text matches the regex fire.
//! - `floating_dep`: a dependency spec that does not pin an
//!   exact version: `*`, `latest`, an empty spec, a range
//!   operator (`^`, `~`, `>=`, `>`, `<=`, `<`), a git or
//!   URL spec with no 40-char commit pin, or a Cargo.toml
//!   wildcard (`*`, `1.*`). Local specs (file:, link:,
//!   workspace:, portal:) never fire. Cargo bare versions
//!   are caret ranges by the ecosystem's own design and are
//!   not flagged; npm's operators are flagged because the
//!   spec names `^` a floating form.
//! - `blocklist`: an exact compromised name+version pair
//!   from the rule's `blocked` list, found in package.json
//!   specs (one leading range operator trimmed), in
//!   package-lock resolved versions, in Cargo.lock, in
//!   go.mod requires, in Python manifests (requirements
//!   files and pyproject.toml `==` pins, names normalized
//!   the PyPI way), or as a container image tag in
//!   Dockerfiles and compose files (the image's last path
//!   segment is the package name).
//! - `version_range`: a dependency whose resolved version
//!   falls inside one of the rule's vulnerable ranges for
//!   its package. A range entry carries any of `below`,
//!   `at_or_below`, `at_or_above`, `above`, `exact`; every
//!   present bound must hold, and entries for one package
//!   union. Sources are the same manifests the blocklist
//!   reads, plus Cargo.toml dependency entries. Versions
//!   compare as dotted numbers (a leading `v` and any
//!   pre-release or build suffix are ignored); a version
//!   that does not parse never matches.
//! - `missing_lockfile`: a package.json with no npm
//!   lockfile in the snapshot, or a Cargo.toml with no
//!   Cargo.lock.
//!
//! A manifest that does not parse is skipped, never a
//! refusal: a broken manifest is a different finding class
//! than any of these checks.

use serde::Deserialize;
use serde_json::Value;

use crate::glob::file_selected;
use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, compile_regex, finding, line_of};

#[derive(Debug, Deserialize)]
struct SupplyChainSpec {
    check: String,
    #[serde(default)]
    file_globs: Vec<String>,
    #[serde(default)]
    exclude_globs: Vec<String>,
    #[serde(default)]
    hook_pattern: Option<String>,
    #[serde(default)]
    blocked: Vec<BlockedPkg>,
    #[serde(default)]
    ranges: Vec<VersionRange>,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
struct BlockedPkg {
    name: String,
    version: String,
}

/// One vulnerable-version range for a package (see the
/// module comment). Every present bound must hold for the
/// range to match; bounds are dotted version strings.
#[derive(Debug, Deserialize)]
struct VersionRange {
    name: String,
    #[serde(default)]
    below: Option<String>,
    #[serde(default)]
    at_or_below: Option<String>,
    #[serde(default)]
    at_or_above: Option<String>,
    #[serde(default)]
    above: Option<String>,
    #[serde(default)]
    exact: Option<String>,
}

const CHECKS: &[&str] = &[
    "blocklist",
    "floating_dep",
    "lifecycle_hook",
    "missing_lockfile",
    "version_range",
];

const HOOKS: &[&str] = &["preinstall", "install", "postinstall"];
const NPM_LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
];
const DEP_SECTIONS: &[&str] = &[
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Line and quote for the first occurrence of `needle`.
fn at(content: &str, needle: &str) -> (usize, String) {
    match content.find(needle) {
        Some(off) => line_of(content, off),
        None => (1, String::new()),
    }
}

struct Emitter<'a> {
    rule: &'a Rule,
    message: &'a str,
    per_file: usize,
    total_cap: usize,
    total: usize,
    in_file: usize,
}

impl<'a> Emitter<'a> {
    fn new(rule: &'a Rule, message: &'a str, cfg: &ResolvedConfig) -> Emitter<'a> {
        let (per_file, total_cap) = caps(rule, cfg);
        Emitter {
            rule,
            message,
            per_file,
            total_cap,
            total: 0,
            in_file: 0,
        }
    }
    fn next_file(&mut self) {
        self.in_file = 0;
    }
    fn done(&self) -> bool {
        self.total >= self.total_cap
    }
    fn push(&mut self, findings: &mut Vec<EngineFinding>, path: &str, line: usize, quote: String) {
        if self.in_file >= self.per_file || self.total >= self.total_cap {
            return;
        }
        findings.push(finding(self.rule, path, line, quote, self.message));
        self.in_file += 1;
        self.total += 1;
    }
}

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: SupplyChainSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid supply_chain spec: {e}"),
            });
            return;
        }
    };
    if !CHECKS.contains(&spec.check.as_str()) {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: format!("unknown supply_chain check {}", spec.check),
        });
        return;
    }
    if spec.check == "blocklist" && spec.blocked.is_empty() {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: "blocklist check requires a non-empty blocked list".to_string(),
        });
        return;
    }
    if spec.check == "version_range" {
        if spec.ranges.is_empty() {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: "version_range check requires a non-empty ranges list".to_string(),
            });
            return;
        }
        for r in &spec.ranges {
            let bounds = [&r.below, &r.at_or_below, &r.at_or_above, &r.above, &r.exact];
            if bounds.iter().all(|b| b.is_none()) {
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason: format!("version_range entry for {} carries no bound", r.name),
                });
                return;
            }
            for b in bounds.into_iter().flatten() {
                if parse_version(b).is_none() {
                    refusals.push(Refusal {
                        rule_id: rule.id.clone(),
                        primitive: rule.primitive.clone(),
                        reason: format!(
                            "version_range entry for {} has an unparsable bound {b}",
                            r.name
                        ),
                    });
                    return;
                }
            }
        }
    }
    let hook_re = match &spec.hook_pattern {
        Some(p) => match compile_regex(p, cfg) {
            Ok(r) => Some(r),
            Err(e) => {
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason: format!("hook_pattern: {e}"),
                });
                return;
            }
        },
        None => None,
    };

    let sources: Vec<(String, String)> = snap
        .manifest_sources()
        .into_iter()
        .filter(|(path, _)| {
            spec.file_globs.is_empty() || file_selected(&spec.file_globs, &spec.exclude_globs, path)
        })
        .collect();
    let mut em = Emitter::new(rule, &spec.message, cfg);

    match spec.check.as_str() {
        "lifecycle_hook" => {
            for (path, content) in &sources {
                if em.done() {
                    break;
                }
                if base(path) != "package.json" {
                    continue;
                }
                em.next_file();
                let doc: Value = match serde_json::from_str(content) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let scripts = match doc.get("scripts").and_then(|s| s.as_object()) {
                    Some(s) => s,
                    None => continue,
                };
                for hook in HOOKS {
                    let text = match scripts.get(*hook).and_then(|v| v.as_str()) {
                        Some(t) => t,
                        None => continue,
                    };
                    if let Some(re) = &hook_re {
                        if !re.is_match(text) {
                            continue;
                        }
                    }
                    let (line, quote) = at(content, &format!("\"{hook}\""));
                    em.push(findings, path, line, quote);
                }
            }
        }
        "floating_dep" => {
            for (path, content) in &sources {
                if em.done() {
                    break;
                }
                em.next_file();
                match base(path) {
                    "package.json" => {
                        let doc: Value = match serde_json::from_str(content) {
                            Ok(v) => v,
                            Err(_) => continue,
                        };
                        for (name, ver) in npm_deps(&doc) {
                            if is_floating_npm(&ver) {
                                let (line, quote) = at(content, &format!("\"{name}\""));
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    "Cargo.toml" => {
                        for (name, ver, line, quote) in cargo_deps(content) {
                            let _ = name;
                            if ver == "*" || ver.contains('*') {
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        "blocklist" => {
            for (path, content) in &sources {
                if em.done() {
                    break;
                }
                em.next_file();
                match base(path) {
                    "package.json" => {
                        let doc: Value = match serde_json::from_str(content) {
                            Ok(v) => v,
                            Err(_) => continue,
                        };
                        for (name, ver) in npm_deps(&doc) {
                            let resolved = trim_range_op(&ver);
                            if spec
                                .blocked
                                .iter()
                                .any(|b| b.name == name && b.version == resolved)
                            {
                                let (line, quote) = at(content, &format!("\"{name}\""));
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    "package-lock.json" => {
                        let doc: Value = match serde_json::from_str(content) {
                            Ok(v) => v,
                            Err(_) => continue,
                        };
                        for (name, ver) in lock_versions(&doc) {
                            if spec
                                .blocked
                                .iter()
                                .any(|b| b.name == name && b.version == ver)
                            {
                                let (line, quote) =
                                    at(content, &format!("\"node_modules/{name}\""));
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    "Cargo.lock" => {
                        for (name, ver, line, quote) in cargo_lock_pkgs(content) {
                            if spec
                                .blocked
                                .iter()
                                .any(|b| b.name == name && b.version == ver)
                            {
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    "go.mod" => {
                        for (name, ver, line, quote) in go_requires(content) {
                            let resolved = ver.strip_prefix('v').unwrap_or(&ver);
                            if spec.blocked.iter().any(|b| {
                                b.name == name
                                    && b.version.strip_prefix('v').unwrap_or(&b.version) == resolved
                            }) {
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    _ if is_python_manifest(base(path)) => {
                        for (name, ver, line, quote) in python_reqs(content) {
                            if spec
                                .blocked
                                .iter()
                                .any(|b| normalize_pkg(&b.name) == name && b.version == ver)
                            {
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    _ if base(path) == "pyproject.toml" => {
                        for (name, ver, line, quote) in pyproject_reqs(content) {
                            if spec
                                .blocked
                                .iter()
                                .any(|b| normalize_pkg(&b.name) == name && b.version == ver)
                            {
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    _ if is_image_source(path) => {
                        for (name, ver, line, quote) in image_refs(path, content) {
                            if spec
                                .blocked
                                .iter()
                                .any(|b| b.name == name && b.version == ver)
                            {
                                em.push(findings, path, line, quote);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        "version_range" => {
            for (path, content) in &sources {
                if em.done() {
                    break;
                }
                em.next_file();
                for (name, ver, line, quote) in version_pairs(path, content) {
                    let parsed = match parse_version(&ver) {
                        Some(v) => v,
                        None => continue,
                    };
                    let hit = spec
                        .ranges
                        .iter()
                        .filter(|r| r.name == name)
                        .any(|r| range_matches(r, &parsed));
                    if hit {
                        em.push(findings, path, line, quote);
                    }
                }
            }
        }
        "missing_lockfile" => {
            let names: Vec<&str> = sources.iter().map(|(p, _)| base(p)).collect();
            let has_npm_lock = names.iter().any(|n| NPM_LOCKFILES.contains(n));
            let has_cargo_lock = names.contains(&"Cargo.lock");
            for (path, _) in &sources {
                if em.done() {
                    break;
                }
                em.next_file();
                match base(path) {
                    "package.json" if !has_npm_lock => {
                        em.push(findings, path, 1, String::new());
                    }
                    "Cargo.toml" if !has_cargo_lock => {
                        em.push(findings, path, 1, String::new());
                    }
                    _ => {}
                }
            }
        }
        _ => unreachable!("check validated above"),
    }
}

/// All (name, spec) dependency pairs in a package.json,
/// across the dependency sections. serde_json's default
/// map is a BTreeMap, so keys iterate in sorted order:
/// deterministic across builds and hosts.
fn npm_deps(doc: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for section in DEP_SECTIONS {
        if let Some(deps) = doc.get(section).and_then(|s| s.as_object()) {
            for (name, ver) in deps {
                if let Some(v) = ver.as_str() {
                    out.push((name.clone(), v.to_string()));
                }
            }
        }
    }
    out
}

/// Whether an npm dependency spec fails to pin an exact
/// version (see the module comment for the exact rules).
fn is_floating_npm(spec: &str) -> bool {
    let s = spec.trim();
    if s.is_empty() || s == "*" || s.eq_ignore_ascii_case("latest") || s == "x" || s == "X" {
        return true;
    }
    if s.starts_with("file:")
        || s.starts_with("link:")
        || s.starts_with("workspace:")
        || s.starts_with("portal:")
    {
        return false;
    }
    if s.contains("://") || s.starts_with("git+") || s.starts_with("git:") {
        // A URL or git spec pins only with a 40-char commit
        // fragment after '#'.
        return match s.rsplit_once('#') {
            Some((_, frag)) => !is_commit_sha(frag),
            None => true,
        };
    }
    matches!(s.chars().next(), Some('^' | '~' | '>' | '<'))
}

/// Trim one leading range operator from a spec, for exact
/// blocklist comparison.
fn trim_range_op(spec: &str) -> String {
    let s = spec.trim();
    match s.chars().next() {
        Some('^' | '~' | '=') => s[1..].trim().to_string(),
        _ => s.to_string(),
    }
}

fn is_commit_sha(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// (name, version, line, quote) for Cargo.toml dependency
/// entries in the dependency sections, string and inline
/// table forms.
fn cargo_deps(content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    let mut in_deps = false;
    for (i, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_deps = matches!(
                line,
                "[dependencies]" | "[dev-dependencies]" | "[build-dependencies]"
            ) || line.starts_with("[dependencies.")
                || line.starts_with("[dev-dependencies.")
                || line.starts_with("[build-dependencies.");
            continue;
        }
        if !in_deps || line.is_empty() || line.starts_with('#') {
            continue;
        }
        // name = "ver"  or  name = { version = "ver", ... }
        let (name, rest) = match line.split_once('=') {
            Some(pair) => pair,
            None => continue,
        };
        let name = name.trim().trim_matches('"').to_string();
        let rest = rest.trim();
        let ver = if let Some(v) = rest.strip_prefix('"') {
            v.split('"').next().unwrap_or("").to_string()
        } else if rest.starts_with('{') {
            match rest.find("version") {
                Some(at) => {
                    let tail = &rest[at..];
                    match tail.split('"').nth(1) {
                        Some(v) => v.to_string(),
                        None => continue,
                    }
                }
                None => continue,
            }
        } else {
            continue;
        };
        out.push((name, ver, i + 1, raw.trim().chars().take(300).collect()));
    }
    out
}

/// (name, version) pairs resolved by a package-lock:
/// the v2/v3 "packages" map (name from the node_modules
/// path suffix) plus the legacy "dependencies" tree.
fn lock_versions(doc: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(pkgs) = doc.get("packages").and_then(|p| p.as_object()) {
        for (key, val) in pkgs {
            if key.is_empty() {
                continue;
            }
            let name = key
                .rsplit("node_modules/")
                .next()
                .unwrap_or(key)
                .to_string();
            if let Some(v) = val.get("version").and_then(|v| v.as_str()) {
                out.push((name, v.to_string()));
            }
        }
    }
    fn walk(deps: &Value, out: &mut Vec<(String, String)>) {
        if let Some(map) = deps.as_object() {
            for (name, val) in map {
                if let Some(v) = val.get("version").and_then(|v| v.as_str()) {
                    out.push((name.clone(), v.to_string()));
                }
                if let Some(nested) = val.get("dependencies") {
                    walk(nested, out);
                }
            }
        }
    }
    if let Some(deps) = doc.get("dependencies") {
        walk(deps, &mut out);
    }
    out
}

/// (name, version, line, quote) for Cargo.lock [[package]]
/// blocks.
fn cargo_lock_pkgs(content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, usize, String)> = None;
    for (i, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line == "[[package]]" {
            cur = None;
            continue;
        }
        if line.starts_with("name = ") {
            let name = line
                .trim_start_matches("name = ")
                .trim_matches('"')
                .to_string();
            cur = Some((name, i + 1, raw.trim().chars().take(300).collect()));
        } else if line.starts_with("version = ") {
            if let Some((name, _, _)) = cur.take() {
                let ver = line
                    .trim_start_matches("version = ")
                    .trim_matches('"')
                    .to_string();
                out.push((name, ver, i + 1, raw.trim().chars().take(300).collect()));
            }
        }
    }
    out
}

/// (name, version, line, quote) for go.mod require lines,
/// single-line and block forms. Comment lines are skipped.
fn go_requires(content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    let mut in_block = false;
    for (i, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("//") || line.is_empty() {
            continue;
        }
        if line == "require (" {
            in_block = true;
            continue;
        }
        if in_block && line == ")" {
            in_block = false;
            continue;
        }
        let body = if in_block {
            line
        } else if let Some(rest) = line.strip_prefix("require ") {
            rest
        } else {
            continue;
        };
        let mut parts = body.split_whitespace();
        if let (Some(name), Some(ver)) = (parts.next(), parts.next()) {
            if ver.starts_with('v') {
                out.push((
                    name.to_string(),
                    ver.to_string(),
                    i + 1,
                    raw.trim().chars().take(300).collect(),
                ));
            }
        }
    }
    out
}

/// Parse a dotted version into numeric components. A
/// leading `v` and any pre-release or build suffix (after
/// `-` or `+`) are ignored. Anything else unparseable
/// yields None, and None never matches a range.
fn parse_version(s: &str) -> Option<Vec<u64>> {
    let s = s.trim().trim_start_matches('v');
    let core = s.split(['-', '+']).next().unwrap_or("");
    if core.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in core.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push(part.parse::<u64>().ok()?);
    }
    Some(out)
}

fn cmp_version(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => continue,
            o => return o,
        }
    }
    Ordering::Equal
}

/// Whether version `v` satisfies every bound the range
/// entry carries. Bounds were validated parseable when the
/// rule was accepted, so an unparseable bound here simply
/// fails closed (no match).
fn range_matches(r: &VersionRange, v: &[u64]) -> bool {
    use std::cmp::Ordering;
    let bound = |s: &str| parse_version(s);
    if let Some(b) = &r.below {
        match bound(b) {
            Some(bv) if cmp_version(v, &bv) == Ordering::Less => {}
            _ => return false,
        }
    }
    if let Some(b) = &r.at_or_below {
        match bound(b) {
            Some(bv) if cmp_version(v, &bv) != Ordering::Greater => {}
            _ => return false,
        }
    }
    if let Some(b) = &r.at_or_above {
        match bound(b) {
            Some(bv) if cmp_version(v, &bv) != Ordering::Less => {}
            _ => return false,
        }
    }
    if let Some(b) = &r.above {
        match bound(b) {
            Some(bv) if cmp_version(v, &bv) == Ordering::Greater => {}
            _ => return false,
        }
    }
    if let Some(b) = &r.exact {
        match bound(b) {
            Some(bv) if cmp_version(v, &bv) == Ordering::Equal => {}
            _ => return false,
        }
    }
    true
}

/// (name, version, line, quote) pairs for the
/// version_range check: the blocklist's manifest sources
/// plus Cargo.toml dependency entries.
fn version_pairs(path: &str, content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    match base(path) {
        "package.json" => {
            if let Ok(doc) = serde_json::from_str::<Value>(content) {
                for (name, ver) in npm_deps(&doc) {
                    let (line, quote) = at(content, &format!("\"{name}\""));
                    out.push((name, trim_range_op(&ver), line, quote));
                }
            }
        }
        "package-lock.json" => {
            if let Ok(doc) = serde_json::from_str::<Value>(content) {
                for (name, ver) in lock_versions(&doc) {
                    let (line, quote) = at(content, &format!("\"node_modules/{name}\""));
                    out.push((name, ver, line, quote));
                }
            }
        }
        "Cargo.lock" => out.extend(cargo_lock_pkgs(content)),
        "Cargo.toml" => out.extend(cargo_deps(content)),
        "go.mod" => out.extend(go_requires(content)),
        _ => {}
    }
    out
}

/// PyPI name normalization (PEP 503): lowercase, and runs
/// of `-`, `_`, `.` collapse to a single `-`.
fn normalize_pkg(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in name.trim().chars() {
        if c == '-' || c == '_' || c == '.' {
            if !last_dash {
                out.push('-');
            }
            last_dash = true;
        } else {
            out.extend(c.to_lowercase());
            last_dash = false;
        }
    }
    out
}

fn is_python_manifest(base_name: &str) -> bool {
    base_name == "requirements.txt"
        || base_name == "Pipfile"
        || (base_name.starts_with("requirements") && base_name.ends_with(".txt"))
}

/// (normalized name, version, line, quote) for one
/// requirement line of the form `name[extras]==version`,
/// with environment markers and comments stripped.
fn parse_requirement(text: &str) -> Option<(String, String)> {
    let text = text.split(';').next().unwrap_or("").trim();
    let (name_part, ver) = text.split_once("==")?;
    let name = name_part.split('[').next().unwrap_or("").trim();
    let ver = ver.trim().trim_matches('"').trim_matches('\'');
    if name.is_empty() || ver.is_empty() || ver.contains(char::is_whitespace) {
        return None;
    }
    Some((normalize_pkg(name), ver.to_string()))
}

fn python_reqs(content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    for (i, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
            continue;
        }
        let line = line.split(" #").next().unwrap_or(line).trim();
        if let Some((name, ver)) = parse_requirement(line) {
            out.push((name, ver, i + 1, raw.trim().chars().take(300).collect()));
        }
    }
    out
}

/// (normalized name, version, line, quote) for a
/// pyproject.toml: `==` pins inside quoted dependency
/// strings (PEP 508 form), plus the simple Poetry form
/// `name = "version"`.
fn pyproject_reqs(content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    for (i, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let quote: String = raw.trim().chars().take(300).collect();
        // Quoted spans, parsed as PEP 508 requirements.
        let bytes = line.as_bytes();
        let mut j = 0usize;
        while j < bytes.len() {
            if bytes[j] == b'"' || bytes[j] == b'\'' {
                let q = bytes[j];
                let start = j + 1;
                let mut end = start;
                while end < bytes.len() && bytes[end] != q {
                    end += 1;
                }
                if let Some(pair) = parse_requirement(&line[start..end]) {
                    out.push((pair.0, pair.1, i + 1, quote.clone()));
                }
                j = end + 1;
            } else {
                j += 1;
            }
        }
        // Poetry simple form: name = "1.2.3" with no operator.
        if let Some((lhs, rhs)) = line.split_once('=') {
            let name = lhs.trim().trim_matches('"').trim_matches('\'');
            let rhs = rhs.trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
                && rhs.starts_with('"')
                && !rhs.contains("==")
            {
                let ver = rhs.trim_matches('"');
                if parse_version(ver).is_some() {
                    out.push((normalize_pkg(name), ver.to_string(), i + 1, quote.clone()));
                }
            }
        }
    }
    out
}

fn is_image_source(path: &str) -> bool {
    let b = base(path);
    b.starts_with("Dockerfile")
        || matches!(
            b,
            "docker-compose.yml" | "docker-compose.yaml" | "compose.yml" | "compose.yaml"
        )
}

/// (package name, tag, line, quote) for container image
/// references: FROM lines in Dockerfiles and `image:` keys
/// in compose files. The package name is the reference's
/// last path segment; the tag is what follows its last
/// colon, and a digest pin leaves no tag to match.
fn image_refs(path: &str, content: &str) -> Vec<(String, String, usize, String)> {
    let mut out = Vec::new();
    let is_dockerfile = base(path).starts_with("Dockerfile");
    for (i, raw) in content.lines().enumerate() {
        let line = raw.trim();
        let image = if is_dockerfile {
            let mut tokens = line.split_whitespace();
            match tokens.next() {
                Some(t) if t.eq_ignore_ascii_case("from") => tokens
                    .find(|t| !t.starts_with("--"))
                    .map(|t| t.trim_matches('"').trim_matches('\'').to_string()),
                _ => None,
            }
        } else {
            line.strip_prefix("image:")
                .map(|rest| rest.trim().trim_matches('"').trim_matches('\'').to_string())
        };
        let image = match image {
            Some(s) if !s.is_empty() => s,
            _ => continue,
        };
        let no_digest = image.split('@').next().unwrap_or("");
        let segment = no_digest.rsplit('/').next().unwrap_or("");
        if let Some((name, tag)) = segment.rsplit_once(':') {
            if !name.is_empty() && !tag.is_empty() {
                out.push((
                    name.to_string(),
                    tag.to_string(),
                    i + 1,
                    raw.trim().chars().take(300).collect(),
                ));
            }
        }
    }
    out
}

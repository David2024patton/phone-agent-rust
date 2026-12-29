//! Wire types for the rule engine, schema_version "1.0"
//! (spec sections 2.2 and 3.1). The Go host and the Rust core
//! exchange exactly these JSON shapes; field names are the
//! contract and change only with a schema version bump.

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: &str = "1.0";

/// The full eval input: one target snapshot, the rules to run,
/// and optional host supplied engine limits.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EvalRequest {
    pub schema_version: String,
    pub snapshot: Snapshot,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub config: Option<EngineConfig>,
}

/// Host supplied engine limits. Every limit has a spec default
/// (section 6.2) so a missing field never means "unbounded".
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EngineConfig {
    #[serde(default)]
    pub regex_size_limit_bytes: Option<usize>,
    #[serde(default)]
    pub max_matches_per_rule: Option<usize>,
    #[serde(default)]
    pub max_matches_per_file: Option<usize>,
    /// Node visit budget per file for the ast_taint
    /// primitive (T-I.14): a file whose parse tree exceeds
    /// it is refused with a named reason instead of being
    /// walked without bound.
    #[serde(default)]
    pub max_ast_nodes_per_file: Option<usize>,
}

/// EngineConfig with every default resolved.
#[derive(Debug, Clone, Copy)]
pub struct ResolvedConfig {
    pub regex_size_limit_bytes: usize,
    pub max_matches_per_rule: usize,
    pub max_matches_per_file: usize,
    pub max_ast_nodes_per_file: usize,
}

impl EngineConfig {
    pub fn resolved(&self) -> ResolvedConfig {
        ResolvedConfig {
            regex_size_limit_bytes: self.regex_size_limit_bytes.unwrap_or(64 * 1024),
            max_matches_per_rule: self.max_matches_per_rule.unwrap_or(20),
            max_matches_per_file: self.max_matches_per_file.unwrap_or(5),
            max_ast_nodes_per_file: self.max_ast_nodes_per_file.unwrap_or(200_000),
        }
    }
}

/// One normalized target (spec 2.2). The primitives read
/// `files`; http_header reads `http`; supply_chain and
/// ci_workflow read manifest sources merged from `files` and
/// `manifests` (see manifest_sources). `dom` and `viewports`
/// remain later items and are not modeled yet.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Snapshot {
    #[serde(default)]
    pub schema_version: String,
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub target_kind: String,
    #[serde(default)]
    pub files: Vec<SnapFile>,
    #[serde(default)]
    pub http: Option<HttpCapture>,
    #[serde(default)]
    pub manifests: Option<Manifests>,
}

/// The live HTTP capture of a URL target (spec 2.2): the
/// final response's status and headers. Header names keep
/// the case the host recorded; lookups are case-insensitive.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct HttpCapture {
    #[serde(default)]
    pub final_url: String,
    #[serde(default)]
    pub status_code: u32,
    #[serde(default)]
    pub headers: std::collections::BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub set_cookies: Vec<String>,
    /// Dual-viewport diffs from the walker's mobile pass
    /// (TODO T-I.17): one entry per money route the crawl
    /// fetched under both a desktop and a mobile
    /// presentation. Read by the walker_diff primitive.
    #[serde(default)]
    pub walker_diffs: Vec<WalkerDiff>,
}

/// One money route's dual-viewport divergence: the script
/// surface items the mobile presentation received that the
/// desktop presentation did not.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct WalkerDiff {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub mobile_only: Vec<DiffItem>,
    #[serde(default)]
    pub desktop_items: usize,
    #[serde(default)]
    pub mobile_items: usize,
}

/// One script-surface item: an external script src, an
/// inline script body (keyed by content hash), or an iframe
/// src. Quote is the raw tag text, the finding's evidence.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DiffItem {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub quote: String,
}

/// Parsed or raw manifest material (spec 2.2): dependency
/// manifests, lockfiles, CI workflows and Dockerfiles,
/// lifted out of the file list so supply chain and CI rules
/// do not depend on where a repo keeps them.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Manifests {
    #[serde(default)]
    pub package_json: Option<String>,
    #[serde(default)]
    pub package_lock: Option<String>,
    #[serde(default)]
    pub cargo_toml: Option<String>,
    #[serde(default)]
    pub cargo_lock: Option<String>,
    #[serde(default)]
    pub go_mod: Option<String>,
    #[serde(default)]
    pub pubspec_yaml: Option<String>,
    #[serde(default)]
    pub workflows: Vec<ManifestFile>,
    #[serde(default)]
    pub dockerfiles: Vec<ManifestFile>,
}

/// One named manifest document inside the manifests block.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ManifestFile {
    pub path: String,
    #[serde(default)]
    pub content: String,
}

impl Snapshot {
    /// Manifest-shaped sources for the supply_chain and
    /// ci_workflow primitives: snapshot files whose path
    /// names a manifest, a lockfile, a CI workflow or a
    /// Dockerfile, merged with the manifests block (the
    /// block wins on a path collision). Sorted by path, so
    /// evaluation order is deterministic.
    pub fn manifest_sources(&self) -> Vec<(String, String)> {
        let mut by_path: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for f in &self.files {
            if is_manifest_path(&f.path) {
                by_path.insert(f.path.clone(), f.content.clone());
            }
        }
        if let Some(m) = &self.manifests {
            for (path, body) in [
                ("package.json", &m.package_json),
                ("package-lock.json", &m.package_lock),
                ("Cargo.toml", &m.cargo_toml),
                ("Cargo.lock", &m.cargo_lock),
                ("go.mod", &m.go_mod),
                ("pubspec.yaml", &m.pubspec_yaml),
            ] {
                if let Some(content) = body {
                    by_path.insert(path.to_string(), content.clone());
                }
            }
            for w in &m.workflows {
                by_path.insert(w.path.clone(), w.content.clone());
            }
            for d in &m.dockerfiles {
                by_path.insert(d.path.clone(), d.content.clone());
            }
        }
        by_path.into_iter().collect()
    }
}

/// Whether a snapshot path names manifest material.
pub fn is_manifest_path(path: &str) -> bool {
    let base = path.rsplit('/').next().unwrap_or(path);
    matches!(
        base,
        "package.json"
            | "package-lock.json"
            | "npm-shrinkwrap.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "Cargo.toml"
            | "Cargo.lock"
            | "go.mod"
            | "go.sum"
            | "pubspec.yaml"
            | ".gitlab-ci.yml"
            | "pyproject.toml"
            | "Pipfile"
            | "docker-compose.yml"
            | "docker-compose.yaml"
            | "compose.yml"
            | "compose.yaml"
    ) || (base.starts_with("requirements") && base.ends_with(".txt"))
        || path.contains(".github/workflows/")
        || base.starts_with("Dockerfile")
}

/// One file inside a snapshot.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SnapFile {
    pub path: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub size_bytes: usize,
    #[serde(default)]
    pub content: String,
}

/// One declarative rule (spec 3.1). The `spec` body is
/// primitive specific and stays untyped here; each primitive
/// parses it into its own struct and refuses the rule when
/// the body does not fit.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rule {
    #[serde(default)]
    pub schema_version: String,
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub lens: String,
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub checklist_id: String,
    pub primitive: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub limits: RuleLimits,
    #[serde(default)]
    pub spec: serde_json::Value,
}

/// Per rule match caps (spec 3.1).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RuleLimits {
    #[serde(default)]
    pub max_matches_per_file: Option<usize>,
    #[serde(default)]
    pub max_total_matches: Option<usize>,
    #[serde(default)]
    pub max_false_positive_rate: Option<f64>,
}

/// One deterministic finding emitted by the engine.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineFinding {
    pub rule_id: String,
    pub checklist_id: String,
    pub lens: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub path: String,
    pub line: usize,
    pub quote: String,
}

/// A rule the engine declined to evaluate, with the reason.
/// Refusals are data, not silence: the host logs each one
/// through its diagnostic channel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Refusal {
    pub rule_id: String,
    pub primitive: String,
    pub reason: String,
}

/// Deterministic run statistics (no timings: the result must
/// be byte identical between the native and wasm builds).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stats {
    pub rules_evaluated: usize,
    pub rules_refused: usize,
    pub rules_skipped_inactive: usize,
    pub files_scanned: usize,
}

/// The eval output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineResult {
    pub schema_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub findings: Vec<EngineFinding>,
    #[serde(default)]
    pub refusals: Vec<Refusal>,
    pub stats: Stats,
}

impl EngineResult {
    pub fn error(message: String) -> EngineResult {
        EngineResult {
            schema_version: SCHEMA_VERSION.to_string(),
            error: Some(message),
            findings: Vec::new(),
            refusals: Vec::new(),
            stats: Stats::default(),
        }
    }
}

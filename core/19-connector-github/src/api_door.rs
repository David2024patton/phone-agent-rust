//! The generic GitHub API door and GitHub search
//! (0.36.95, KG38).
//!
//! Two tools, family `github`:
//!
//! - `github_api`: the generic door. One call names a
//!   method, an API path, and an optional JSON body. The
//!   call shape and the reply shaping are the original's
//!   (its GitHubTools.kt): a path beginning with `/` or a
//!   full URL on the API host, the reply pretty printed
//!   and capped with a truncation note.
//! - `github_search`: the original's search tool, with
//!   its five kinds (repositories, code, issues, commits,
//!   users) and its compact per-kind result lines.
//!
//! The fences, which win over the original's wider door
//! wherever they differ (recorded in DRIFT-0.36.95):
//!
//! - The original's door is GET-only. Ours accepts the
//!   write methods named in the `github_api_allowed_methods`
//!   setting, but a write runs only when the GitHub write
//!   tools switch (`github_write_tools_enabled`) is on AND
//!   an approval grant matches this exact call, the same
//!   grant rule as the fenced write tools in
//!   `write_tools`: payload fingerprint, stage checked,
//!   grant consumed by the run. A write with no grant
//!   makes no HTTP call at all.
//! - DELETE is refused outright, always, even when a
//!   settings edit lists it as allowed: agents never
//!   hard-delete anything, on any door.
//! - GET is a read: it rides the stored credential with
//!   no grant, like the read tools. Unlike the original,
//!   which allows anonymous public reads, this door
//!   requires the stored credential, like every other
//!   GitHub tool in this tree.
//! - The method list, the output cap, the body cap, and
//!   the search kinds and limits all arrive in
//!   `ApiDoorConfig`, built by the caller from pa-config
//!   settings. Nothing about them is a literal here.
//!
//! The token arrives as a parameter and is only ever
//! handed to the `Http` seam as the bearer value. It is
//! never written into a result, a grant, or a diagnostic
//! this module produces (this module produces none: the
//! registry logs event names and outcome words only).

use std::collections::HashMap;

use pa_approvals::{payload_fingerprint, ApprovalRecord, Decision};
use serde_json::{json, Value};

use crate::errors::plain_http_error;
use crate::http::Http;
use crate::tools::NOT_CONNECTED_TEXT;
use crate::write_tools::{NOT_ENABLED_TEXT, NO_APPROVAL_TEXT};

/// The tool family the door tools register under.
pub const API_TOOL_FAMILY: &str = "github";

/// Approval stage for a `github_api` write: the single
/// stage, the same number the comment write tool uses.
pub const API_WRITE_STAGE: u8 = 0;

/// The names of the two door tools.
pub const API_TOOL_NAMES: [&str; 2] = ["github_api", "github_search"];

/// Said when the door is asked to DELETE. The call did
/// not run and nothing was sent to GitHub.
pub const DELETE_REFUSED_TEXT: &str = "The github_api door never sends DELETE calls, so this call did not run and nothing was sent to GitHub. Agents do not hard-delete anything through this app. Use a fenced tool for the change you want, or do the delete yourself on GitHub.";

/// Said when a door write is attempted while the door
/// itself is switched off in settings.
pub const DOOR_OFF_TEXT: &str = "The GitHub generic door is switched off in settings (github_api_door_enabled is false), so this call could not run.";

/// The door's rules, built by the caller from pa-config
/// settings (`github_api_allowed_methods`,
/// `github_api_max_output_chars`,
/// `github_api_max_body_chars`,
/// `github_search_default_results`,
/// `github_search_max_results`, `github_search_kinds`).
/// The `Default` values are the original's, and exist so
/// tests and fixture doors can build a config without a
/// settings file; the app always passes settings values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiDoorConfig {
    /// The HTTP methods the door may send, upper case.
    pub allowed_methods: Vec<String>,
    /// Cap on reply characters handed to the model.
    pub max_output_chars: usize,
    /// Cap on request body characters, counted on the
    /// body's JSON text.
    pub max_body_chars: usize,
    /// Results a search returns when the call names no
    /// limit.
    pub search_default_results: u32,
    /// The most results one search may ask for.
    pub search_max_results: u32,
    /// The search kinds the search tool may run.
    pub search_kinds: Vec<String>,
}

impl Default for ApiDoorConfig {
    fn default() -> Self {
        ApiDoorConfig {
            allowed_methods: vec![
                "GET".to_string(),
                "POST".to_string(),
                "PUT".to_string(),
                "PATCH".to_string(),
            ],
            max_output_chars: 24_000,
            max_body_chars: 60_000,
            search_default_results: 10,
            search_max_results: 30,
            search_kinds: vec![
                "repositories".to_string(),
                "code".to_string(),
                "issues".to_string(),
                "commits".to_string(),
                "users".to_string(),
            ],
        }
    }
}

/// The outcome of running one door tool. The `proof`
/// word matches the agent loop's executed-action ledger
/// vocabulary: "executed" for a call that ran, "refused"
/// for a call the fences stopped, "error" for a failure.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ApiToolOutcome {
    /// Compact plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// The ledger proof word for this outcome.
    pub proof: String,
}

impl ApiToolOutcome {
    fn ok(text: String) -> Self {
        ApiToolOutcome {
            text,
            is_error: false,
            proof: "executed".to_string(),
        }
    }

    fn refused(text: String) -> Self {
        ApiToolOutcome {
            text,
            is_error: true,
            proof: "refused".to_string(),
        }
    }

    fn error(text: String) -> Self {
        ApiToolOutcome {
            text,
            is_error: true,
            proof: "error".to_string(),
        }
    }
}

/// True when `name` is one of this module's tools.
pub fn is_github_api_tool(name: &str) -> bool {
    API_TOOL_NAMES.contains(&name)
}

/// The OpenAI-style tools array for the two door tools.
pub fn api_tool_definitions() -> Value {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": description,
                "parameters": {
                    "type": "object",
                    "properties": properties,
                    "required": required
                }
            }
        })
    };
    json!([
        tool(
            "github_api",
            "Generic GitHub REST door through the connected account. GET reads any api.github.com path (repositories, issues, pull requests, comments, commits, releases, branches, users, notifications). POST, PUT, and PATCH are writes: each one runs only with the GitHub write tools switch on and an approval for that exact call. DELETE is never sent. The reply is shaped and capped.",
            json!({
                "method": {
                    "type": "string",
                    "description": "The HTTP method: GET (default), POST, PUT, or PATCH. DELETE is refused."
                },
                "path": {
                    "type": "string",
                    "description": "GitHub API path beginning with /, for example /repos/owner/repository/issues?state=open&per_page=20. A full URL on the API host also works."
                },
                "body": {
                    "description": "Optional JSON body for a write method. A GET call carries no body."
                }
            }),
            &["path"]
        ),
        tool(
            "github_search",
            "Search GitHub and return compact results with URLs. Kinds: repositories (default), code, issues (includes pull requests), commits, users. Supports GitHub qualifiers such as repo:owner/name, is:issue, state:open, language:rust, org:name. Code search requires a connected GitHub account.",
            json!({
                "query": {
                    "type": "string",
                    "description": "Search text and optional GitHub qualifiers."
                },
                "kind": {
                    "type": "string",
                    "description": "repositories (default), code, issues, commits, or users."
                },
                "limit": {
                    "type": "integer",
                    "description": "Results to return, clamped to the search limit in settings."
                }
            }),
            &["query"]
        ),
    ])
}

/// The registry-facing door runner: the door config, the
/// writes-enabled switch, and the approval grants, in
/// one struct the registry builder holds for the life of
/// a run.
pub struct GithubApiDoor {
    config: ApiDoorConfig,
    door_enabled: bool,
    writes_enabled: bool,
    grants: HashMap<String, ApprovalRecord>,
}

impl GithubApiDoor {
    /// A door with no grants. `door_enabled` is the value
    /// of the `github_api_door_enabled` setting and
    /// `writes_enabled` the value of
    /// `github_write_tools_enabled`, both passed in by
    /// the registry builder, with the door's rules in
    /// `config` from the same settings.
    pub fn new(config: ApiDoorConfig, door_enabled: bool, writes_enabled: bool) -> Self {
        GithubApiDoor {
            config,
            door_enabled,
            writes_enabled,
            grants: HashMap::new(),
        }
    }

    /// Whether the door itself is switched on.
    pub fn door_enabled(&self) -> bool {
        self.door_enabled
    }

    /// Record an approval. An Allow record becomes a
    /// grant keyed by its payload hash, good for exactly
    /// one matching execution. A Deny record is not a
    /// grant and is dropped. Same rule as the write tools.
    pub fn note_approval(&mut self, record: ApprovalRecord) {
        if record.decision == Decision::Allow {
            self.grants.insert(record.payload_hash.clone(), record);
        }
    }

    /// Find the grant for one write call: a stored record
    /// whose payload hash equals this call's payload
    /// fingerprint, whose tool matches, and whose stage
    /// is the door's write stage. None means the write
    /// must refuse and make no HTTP call.
    fn find_grant(&self, args: &Value) -> Option<&ApprovalRecord> {
        let (hash, _recipient) = payload_fingerprint("github_api", args);
        match self.grants.get(&hash) {
            Some(record) if record.tool == "github_api" && record.stage == API_WRITE_STAGE => {
                Some(record)
            }
            _ => None,
        }
    }

    /// Remove the grant a record represents, so it cannot
    /// buy a second execution.
    fn consume_grant(&mut self, record: &ApprovalRecord) {
        self.grants.remove(&record.payload_hash);
    }

    /// Run one door tool by name.
    ///
    /// `api_base` is the API root, for example
    /// "https://api.github.com". `token` is the signed-in
    /// token.
    pub fn run(
        &mut self,
        http: &dyn Http,
        api_base: &str,
        token: &str,
        name: &str,
        args: &Value,
    ) -> ApiToolOutcome {
        if !is_github_api_tool(name) {
            return ApiToolOutcome::error(format!(
                "Unknown GitHub door tool: {name}. This runner only runs the GitHub door tools."
            ));
        }
        if !self.door_enabled {
            return ApiToolOutcome::refused(DOOR_OFF_TEXT.to_string());
        }
        if token.trim().is_empty() {
            return ApiToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
        }
        let base = api_base.trim_end_matches('/');
        match name {
            "github_api" => self.run_api(http, base, token, args),
            "github_search" => self.run_search(http, base, token, args),
            _ => ApiToolOutcome::error(format!("Unknown GitHub door tool: {name}.")),
        }
    }

    /// `github_api`: the generic door. Every fence check
    /// runs before any call leaves the device.
    fn run_api(
        &mut self,
        http: &dyn Http,
        base: &str,
        token: &str,
        args: &Value,
    ) -> ApiToolOutcome {
        let method = args
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET")
            .trim()
            .to_uppercase();
        // The hard-delete fence runs first, before the
        // method list is even consulted: a settings edit
        // that lists DELETE cannot widen this door.
        if method == "DELETE" {
            return ApiToolOutcome::refused(DELETE_REFUSED_TEXT.to_string());
        }
        if !self
            .config
            .allowed_methods
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&method))
        {
            return ApiToolOutcome::refused(format!(
                "The github_api door does not send {method} calls: the allowed methods are set in the github_api_allowed_methods setting ({}), so this call did not run and nothing was sent to GitHub.",
                self.config.allowed_methods.join(", ")
            ));
        }
        let raw_path = match args.get("path").and_then(Value::as_str) {
            Some(text) if !text.trim().is_empty() => text.to_string(),
            _ => {
                return ApiToolOutcome::error(
                    "Missing argument: path is needed for this GitHub call.".to_string(),
                )
            }
        };
        let path = match normalize_api_path(base, &raw_path) {
            Ok(path) => path,
            Err(text) => return ApiToolOutcome::refused(text),
        };
        let body = args.get("body").filter(|body| !body.is_null());
        if method == "GET" && body.is_some() {
            return ApiToolOutcome::error(
                "A GET call carries no body, so this call did not run. Send the body with a write method, with its approval."
                    .to_string(),
            );
        }
        if let Some(body) = body {
            let body_chars = body.to_string().chars().count();
            if body_chars > self.config.max_body_chars {
                return ApiToolOutcome::refused(format!(
                    "The request body is {body_chars} characters, over the github_api_max_body_chars setting ({}), so this call did not run and nothing was sent to GitHub.",
                    self.config.max_body_chars
                ));
            }
        }
        let is_write = method != "GET";
        if is_write {
            if !self.writes_enabled {
                return ApiToolOutcome::refused(NOT_ENABLED_TEXT.to_string());
            }
            let record = match self.find_grant(args) {
                Some(record) => record.clone(),
                None => return ApiToolOutcome::refused(NO_APPROVAL_TEXT.to_string()),
            };
            self.consume_grant(&record);
        }
        let url = format!("{base}{path}");
        let reply = match http.request_json(&method, &url, Some(token), body) {
            Ok(reply) => reply,
            Err(err) => return ApiToolOutcome::error(plain_http_error(&err)),
        };
        ApiToolOutcome::ok(format_api_reply(
            &method,
            &path,
            &reply,
            self.config.max_output_chars,
        ))
    }

    /// `github_search`: the original's five search kinds,
    /// scoped by the kinds named in settings.
    fn run_search(&self, http: &dyn Http, base: &str, token: &str, args: &Value) -> ApiToolOutcome {
        let query = match args.get("query").and_then(Value::as_str) {
            Some(text) if !text.trim().is_empty() => text.trim().to_string(),
            _ => {
                return ApiToolOutcome::error("Enter a GitHub search query.".to_string());
            }
        };
        let kind = args
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("repositories")
            .trim()
            .to_lowercase();
        let kind = if kind.is_empty() {
            "repositories".to_string()
        } else {
            kind
        };
        if !self.config.search_kinds.iter().any(|known| known == &kind) {
            return ApiToolOutcome::error(format!(
                "Use kind {}.",
                join_kinds(&self.config.search_kinds)
            ));
        }
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map(|value| value as u32)
            .unwrap_or(self.config.search_default_results)
            .clamp(1, self.config.search_max_results.max(1));
        let url = format!(
            "{base}/search/{kind}?q={}&per_page={limit}",
            percent_encode(&query)
        );
        let reply = match http.get(&url, Some(token)) {
            Ok(reply) => reply,
            Err(err) => return ApiToolOutcome::error(plain_http_error(&err)),
        };
        let value: Value = match serde_json::from_str(&reply) {
            Ok(value) => value,
            Err(_) => {
                return ApiToolOutcome::error(
                    "GitHub returned an unreadable search response. Try again.".to_string(),
                );
            }
        };
        ApiToolOutcome::ok(format_search_reply(
            &kind,
            &query,
            &value,
            self.config.max_output_chars,
        ))
    }
}

/// Join search kinds the way the original's refusal
/// lists them: "repositories, code, issues, commits, or
/// users" for the shipped set.
fn join_kinds(kinds: &[String]) -> String {
    match kinds.len() {
        0 => "repositories".to_string(),
        1 => kinds[0].clone(),
        _ => format!(
            "{}, or {}",
            kinds[..kinds.len() - 1].join(", "),
            kinds[kinds.len() - 1]
        ),
    }
}

/// Normalize a door path, ported from the original's
/// `normalizeGitHubApiPath`, with the host check derived
/// from the named API base instead of a literal host, so
/// a fixture door named in settings can stand in for
/// GitHub. Accepts a path beginning with `/`, a bare path
/// (a leading `/` is added), or a full URL whose scheme,
/// host, and port equal the API base's. Returns the
/// encoded path plus query.
pub fn normalize_api_path(api_base: &str, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().replace(' ', "%20");
    if trimmed.is_empty() {
        return Err("Enter a GitHub API path such as /repos/owner/repository.".to_string());
    }
    let (base_scheme, base_authority) = split_authority(api_base).ok_or_else(|| {
        "The GitHub API base in settings could not be read, so this call did not run.".to_string()
    })?;
    let path = if let Some(rest) = strip_scheme(&trimmed) {
        // A full URL: its scheme and authority must equal
        // the API base's, and it must carry no userinfo.
        let (scheme, after_scheme) = rest;
        let (authority, tail) = match after_scheme.find('/') {
            Some(index) => (&after_scheme[..index], &after_scheme[index..]),
            None => (after_scheme, "/"),
        };
        if scheme != base_scheme || authority != base_authority || authority.contains('@') {
            return Err(format!(
                "Only {base_scheme}://{base_authority} requests are allowed through the github_api door."
            ));
        }
        tail.to_string()
    } else if trimmed.starts_with('/') {
        trimmed.clone()
    } else {
        format!("/{trimmed}")
    };
    let path_only = path.split(['?', '#']).next().unwrap_or("");
    for segment in path_only.split('/') {
        let decoded = segment.replace("%2e", ".").replace("%2E", ".");
        if decoded == "." || decoded == ".." {
            return Err(
                "The github_api door does not send paths with dot segments, so this call did not run."
                    .to_string(),
            );
        }
    }
    Ok(path)
}

/// Split a URL into (scheme, rest after "://"), or None
/// when it carries no scheme separator.
fn strip_scheme(url: &str) -> Option<(&str, &str)> {
    url.split_once("://")
}

/// Split a base URL into its scheme and authority (host
/// plus port when present).
fn split_authority(base: &str) -> Option<(String, String)> {
    let (scheme, rest) = strip_scheme(base.trim())?;
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    Some((scheme.to_string(), authority.to_string()))
}

/// Percent-encode a search query: everything outside the
/// unreserved set is encoded, so qualifiers and spaces
/// survive the trip as data, never as URL structure.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Shape a door reply the original's way: a header line
/// naming the method and path, then the JSON pretty
/// printed (or the raw body when it is not JSON), capped
/// at `max_output_chars` with the original's truncation
/// note. Header differences from the original are in
/// DRIFT-0.36.95: our Http seam returns bodies only, so
/// the next-page and rate-remaining notes the original
/// reads from reply headers are not carried.
fn format_api_reply(method: &str, path: &str, body: &str, max_output_chars: usize) -> String {
    let formatted = match serde_json::from_str::<Value>(body) {
        Ok(value) => serde_json::to_string_pretty(&value).unwrap_or_else(|_| body.to_string()),
        Err(_) => body.to_string(),
    };
    let body_text = if formatted.trim().is_empty() {
        "(empty response)".to_string()
    } else if formatted.chars().count() > max_output_chars {
        let kept: String = formatted.chars().take(max_output_chars).collect();
        format!("{kept}\n[truncated at {max_output_chars} characters]")
    } else {
        formatted
    };
    format!("GitHub API {method} {path} (connected account)\n{body_text}")
}

/// Shape a search reply the original's way: a total
/// line, then one compact numbered line per item, shaped
/// by kind, the whole reply capped at
/// `max_output_chars`.
fn format_search_reply(kind: &str, query: &str, value: &Value, max_output_chars: usize) -> String {
    let total = value.get("total_count").and_then(Value::as_u64);
    let items = value
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        return format!("No GitHub {kind} matched \"{query}\".");
    }
    let mut lines: Vec<String> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let line = match kind {
            "repositories" => repo_line(index, item),
            "code" => code_line(index, item),
            "issues" => issue_line(index, item),
            "commits" => commit_line(index, item),
            _ => user_line(index, item),
        };
        lines.push(line);
    }
    let head = match total {
        Some(total) => format!("{total} results"),
        None => format!("{} results", items.len()),
    };
    let text = format!(
        "{head} for \"{query}\" ({kind}, showing {}):\n{}",
        lines.len(),
        lines.join("\n")
    );
    if text.chars().count() > max_output_chars {
        let kept: String = text.chars().take(max_output_chars).collect();
        format!("{kept}\n[truncated at {max_output_chars} characters]")
    } else {
        text
    }
}

/// A short field reader: the string at `key`, or an
/// empty string.
fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn repo_line(index: usize, item: &Value) -> String {
    let mut line = format!("{}. {}", index + 1, {
        let name = text(item, "full_name");
        if name.is_empty() {
            "repository".to_string()
        } else {
            name
        }
    });
    if item.get("private").and_then(Value::as_bool) == Some(true) {
        line.push_str(" (private)");
    }
    if item.get("archived").and_then(Value::as_bool) == Some(true) {
        line.push_str(" (archived)");
    }
    if let Some(stars) = item.get("stargazers_count").and_then(Value::as_u64) {
        line.push_str(&format!(" · {stars} stars"));
    }
    let language = text(item, "language");
    if !language.is_empty() {
        line.push_str(&format!(" · {language}"));
    }
    let description = text(item, "description");
    if !description.is_empty() {
        let kept: String = description.chars().take(300).collect();
        line.push_str(&format!("\n   {kept}"));
    }
    let url = text(item, "html_url");
    if !url.is_empty() {
        line.push_str(&format!("\n   {url}"));
    }
    line
}

fn code_line(index: usize, item: &Value) -> String {
    let repo = item
        .get("repository")
        .map(|repo| text(repo, "full_name"))
        .unwrap_or_default();
    let path = text(item, "path");
    let mut line = format!(
        "{}. {}{}",
        index + 1,
        if repo.is_empty() {
            String::new()
        } else {
            format!("{repo}/")
        },
        if path.is_empty() {
            "file".to_string()
        } else {
            path
        }
    );
    let url = text(item, "html_url");
    if !url.is_empty() {
        line.push_str(&format!("\n   {url}"));
    }
    line
}

fn issue_line(index: usize, item: &Value) -> String {
    let repo = text(item, "repository_url")
        .split("/repos/")
        .nth(1)
        .unwrap_or("")
        .to_string();
    let number = item.get("number").and_then(Value::as_u64).unwrap_or(0);
    let mut line = format!("{}. ", index + 1);
    if !repo.is_empty() {
        line.push_str(&format!("{repo}#"));
    }
    line.push_str(&format!("{number}"));
    line.push_str(if item.get("pull_request").is_some() {
        " · pull request"
    } else {
        " · issue"
    });
    let state = text(item, "state");
    if !state.is_empty() {
        line.push_str(&format!(" · {state}"));
    }
    let title = text(item, "title");
    if !title.is_empty() {
        let kept: String = title.chars().take(300).collect();
        line.push_str(&format!("\n   {kept}"));
    }
    let url = text(item, "html_url");
    if !url.is_empty() {
        line.push_str(&format!("\n   {url}"));
    }
    line
}

fn commit_line(index: usize, item: &Value) -> String {
    let repo = item
        .get("repository")
        .map(|repo| text(repo, "full_name"))
        .unwrap_or_default();
    let sha = text(item, "sha");
    let short: String = sha.chars().take(7).collect();
    let mut line = format!("{}. ", index + 1);
    if !repo.is_empty() {
        line.push_str(&format!("{repo} · "));
    }
    line.push_str(if short.is_empty() { "commit" } else { &short });
    let message = item
        .get("commit")
        .map(|commit| text(commit, "message"))
        .unwrap_or_default();
    if let Some(first) = message.lines().next() {
        if !first.is_empty() {
            let kept: String = first.chars().take(200).collect();
            line.push_str(&format!("\n   {kept}"));
        }
    }
    let url = text(item, "html_url");
    if !url.is_empty() {
        line.push_str(&format!("\n   {url}"));
    }
    line
}

fn user_line(index: usize, item: &Value) -> String {
    let login = text(item, "login");
    let mut line = format!(
        "{}. {}",
        index + 1,
        if login.is_empty() {
            "user".to_string()
        } else {
            login
        }
    );
    let kind = text(item, "type");
    if !kind.is_empty() {
        line.push_str(&format!(" · {kind}"));
    }
    let url = text(item, "html_url");
    if !url.is_empty() {
        line.push_str(&format!("\n   {url}"));
    }
    line
}

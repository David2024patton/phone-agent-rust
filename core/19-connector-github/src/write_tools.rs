//! The GitHub write tools, behind approvals.
//!
//! Four tools, family `github`:
//!
//! - `github_prepare_pull_request` (class DraftIntent):
//!   reads the current state of the files it would change,
//!   works out an honest diff summary, and stores the
//!   change set in the prepared store. It makes no network
//!   write of any kind.
//! - `github_push_prepared` (class WorldActing, approval
//!   stage one): pushes a stored change set, one commit
//!   per file through the Contents API.
//! - `github_open_pull_request` (class WorldActing,
//!   approval stage two): opens the pull request for a
//!   pushed change set, as a draft unless the approved
//!   call says otherwise.
//! - `github_comment_issue` (class WorldActing, single
//!   approval stage, stage zero): posts one comment.
//!
//! The grant rule: no executor runs without an approval
//! record. The agent loop calls `note_approval` when the
//! user allows a parked call; this file stores that
//! record as a grant keyed by its payload hash, and an
//! executor runs only when a grant matches its own
//! payload fingerprint and its approval stage. Running
//! consumes the grant, so one approval buys exactly one
//! execution. An executor with no matching grant returns
//! a refusal and makes no HTTP call at all.
//!
//! The `summary` argument on the two prepared executors
//! is the model's copy of the prepare result, carried so
//! the approval prompt can read it back verbatim. It is
//! never the binding: the binding is the prepare id and
//! the stored, immutable change set behind it.
//!
//! The token arrives as a parameter and is only ever
//! handed to the `Http` seam as the bearer value. It is
//! never written into a result, a stored change, or a
//! grant.

use std::collections::HashMap;

use pa_approvals::{payload_fingerprint, ApprovalRecord, Decision};
use serde_json::{json, Value};

use crate::base64;
use crate::errors::{plain_http_error, NOT_FOUND_TEXT};
use crate::http::Http;
use crate::prepared::{change_set_hash, FileChange, PreparedChange, PreparedState, PreparedStore};
use crate::read_tools::run_read_tool;
use crate::tools::{tool_definitions, NOT_CONNECTED_TEXT};

/// The tool family the write tools register under.
pub const WRITE_TOOL_FAMILY: &str = "github";

/// Approval stage for `github_comment_issue`: its single
/// stage.
pub const COMMENT_STAGE: u8 = 0;
/// Approval stage for `github_push_prepared`: stage one
/// of the two-stage pull request approval.
pub const PUSH_STAGE: u8 = 1;
/// Approval stage for `github_open_pull_request`: stage
/// two of the two-stage pull request approval.
pub const OPEN_STAGE: u8 = 2;

/// Said when a write tool is called while the write
/// tools are switched off.
pub const NOT_ENABLED_TEXT: &str = "GitHub write tools are not enabled, so this call could not run. Turn on the github_write_tools_enabled setting to allow prepared GitHub writes, then ask again.";

/// Said when a write executor is called with no matching
/// approval record. The write did not run.
pub const NO_APPROVAL_TEXT: &str = "This write has no approval record, so it did not run and nothing was sent to GitHub. It needs an approval for this exact call first.";

/// The names of the four write tools.
pub const WRITE_TOOL_NAMES: [&str; 4] = [
    "github_prepare_pull_request",
    "github_push_prepared",
    "github_open_pull_request",
    "github_comment_issue",
];

/// How much a write tool can do, in the same words the
/// agent loop's ask policy uses for its tool classes
/// (`draft_intent`, `world_acting`), so the registry
/// builder can map this onto the loop's `ToolInfo`
/// one to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteToolClass {
    /// Prepares something for the human to approve; it
    /// does not act itself.
    DraftIntent,
    /// Changes the world outside the device.
    WorldActing,
}

impl WriteToolClass {
    /// The wire word for the class, matching the agent
    /// loop's `ToolClass::as_str` for the same class.
    pub fn as_str(&self) -> &'static str {
        match self {
            WriteToolClass::DraftIntent => "draft_intent",
            WriteToolClass::WorldActing => "world_acting",
        }
    }
}

/// What the ask policy needs to know about one write
/// tool: its family and its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteToolInfo {
    /// The tool family name.
    pub family: &'static str,
    /// The tool's class, for the ask policy.
    pub class: WriteToolClass,
}

/// The family and class of one write tool, or None when
/// the name is not a write tool.
pub fn write_tool_info(name: &str) -> Option<WriteToolInfo> {
    let class = match name {
        "github_prepare_pull_request" => WriteToolClass::DraftIntent,
        "github_push_prepared" | "github_open_pull_request" | "github_comment_issue" => {
            WriteToolClass::WorldActing
        }
        _ => return None,
    };
    Some(WriteToolInfo {
        family: WRITE_TOOL_FAMILY,
        class,
    })
}

/// True when `name` is one of this connector's write
/// tools.
pub fn is_github_write_tool(name: &str) -> bool {
    WRITE_TOOL_NAMES.contains(&name)
}

/// The outcome of running one write tool. The `proof`
/// word matches the agent loop's executed-action ledger
/// vocabulary: "drafted" for a prepare, "executed" for a
/// write that ran, "refused" for a write that was not
/// allowed to run, "error" for a failure.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WriteToolOutcome {
    /// Compact plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// The ledger proof word for this outcome.
    pub proof: String,
}

impl WriteToolOutcome {
    fn ok(text: String) -> Self {
        WriteToolOutcome {
            text,
            is_error: false,
            proof: "executed".to_string(),
        }
    }

    fn drafted(text: String) -> Self {
        WriteToolOutcome {
            text,
            is_error: false,
            proof: "drafted".to_string(),
        }
    }

    fn refused(text: String) -> Self {
        WriteToolOutcome {
            text,
            is_error: true,
            proof: "refused".to_string(),
        }
    }

    fn error(text: String) -> Self {
        WriteToolOutcome {
            text,
            is_error: true,
            proof: "error".to_string(),
        }
    }
}

/// The OpenAI-style tools array for the four write tools.
pub fn write_tool_definitions() -> Value {
    let owner = json!({
        "type": "string",
        "description": "The GitHub user or organization that owns the repository."
    });
    let repo = json!({
        "type": "string",
        "description": "The repository name."
    });
    let summary = json!({
        "type": "string",
        "description": "The plain-words summary copied from the prepare result: the branch, the files, and the draft state. The approval prompt shows this text to the user."
    });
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
            "github_prepare_pull_request",
            "Prepare a pull request without sending anything to GitHub. Reads the current files, works out a diff summary, and stores the change set under a prepare id for approval. Each change is an object with a path and either the full new content, or delete set to true.",
            json!({
                "owner": owner.clone(),
                "repo": repo.clone(),
                "base": {
                    "type": "string",
                    "description": "The branch the pull request will target, for example main."
                },
                "branch": {
                    "type": "string",
                    "description": "The new branch the changes will be pushed to."
                },
                "title": {
                    "type": "string",
                    "description": "The pull request title."
                },
                "body": {
                    "type": "string",
                    "description": "The pull request body text. May be empty."
                },
                "commit_message": {
                    "type": "string",
                    "description": "The commit message used for each file commit."
                },
                "changes": {
                    "type": "array",
                    "description": "The file changes to prepare.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "path": {
                                "type": "string",
                                "description": "The path inside the repository."
                            },
                            "content": {
                                "type": "string",
                                "description": "The full new content of the file, for a create or update."
                            },
                            "delete": {
                                "type": "boolean",
                                "description": "True to delete the file instead of writing content."
                            }
                        },
                        "required": ["path"]
                    }
                }
            }),
            &["owner", "repo", "base", "branch", "title", "commit_message", "changes"]
        ),
        tool(
            "github_push_prepared",
            "Push a prepared change set to GitHub, one commit per file. Runs only with a stage one approval for this exact call. Nothing else about the change can be given here: what pushes is the stored change set behind the prepare id.",
            json!({
                "prepare_id": {
                    "type": "string",
                    "description": "The prepare id returned by github_prepare_pull_request."
                },
                "summary": summary.clone()
            }),
            &["prepare_id", "summary"]
        ),
        tool(
            "github_open_pull_request",
            "Open the pull request for a pushed change set. Runs only with a stage two approval for this exact call, and only after the push. Opens as a draft unless draft is set to false in the approved call.",
            json!({
                "prepare_id": {
                    "type": "string",
                    "description": "The prepare id returned by github_prepare_pull_request."
                },
                "summary": summary,
                "draft": {
                    "type": "boolean",
                    "description": "Open the pull request as a draft. Defaults to true.",
                    "default": true
                }
            }),
            &["prepare_id", "summary"]
        ),
        tool(
            "github_comment_issue",
            "Post one comment on a GitHub issue. Runs only with an approval for this exact call.",
            json!({
                "owner": owner,
                "repo": repo,
                "number": {
                    "type": "integer",
                    "description": "The issue number."
                },
                "body": {
                    "type": "string",
                    "description": "The comment text."
                }
            }),
            &["owner", "repo", "number", "body"]
        ),
    ])
}

/// The full GitHub family definitions: the read tools
/// always, plus the write tools only when `writes_enabled`
/// is true. When writes are off, the write tools are
/// absent from the schemas entirely.
pub fn tool_definitions_with_writes(writes_enabled: bool) -> Value {
    let mut defs = tool_definitions();
    if writes_enabled {
        if let (Some(all), Some(writes)) =
            (defs.as_array_mut(), write_tool_definitions().as_array())
        {
            all.extend(writes.iter().cloned());
        }
    }
    defs
}

/// The registry-facing write tool runner: the prepared
/// store, the approval grants, and the writes-enabled
/// switch, in one struct the registry builder holds for
/// the life of a run.
pub struct GithubWriteTools {
    writes_enabled: bool,
    store: PreparedStore,
    grants: HashMap<String, ApprovalRecord>,
}

impl GithubWriteTools {
    /// A runner with no prepared changes and no grants.
    /// `writes_enabled` is the value of the
    /// `github_write_tools_enabled` setting, passed in by
    /// the registry builder.
    pub fn new(writes_enabled: bool) -> Self {
        GithubWriteTools {
            writes_enabled,
            store: PreparedStore::new(),
            grants: HashMap::new(),
        }
    }

    /// Whether the write tools are switched on.
    pub fn writes_enabled(&self) -> bool {
        self.writes_enabled
    }

    /// The family definitions this runner offers: read
    /// tools always, write tools only when enabled.
    pub fn definitions(&self) -> Value {
        tool_definitions_with_writes(self.writes_enabled)
    }

    /// Record an approval. An Allow record becomes a
    /// grant keyed by its payload hash, good for exactly
    /// one matching execution. A Deny record is not a
    /// grant and is dropped.
    pub fn note_approval(&mut self, record: ApprovalRecord) {
        if record.decision == Decision::Allow {
            self.grants.insert(record.payload_hash.clone(), record);
        }
    }

    /// Look up a stored prepared change by id.
    pub fn prepared(&self, id: &str) -> Option<&PreparedChange> {
        self.store.get(id)
    }

    /// Run one write tool by name.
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
    ) -> WriteToolOutcome {
        if !is_github_write_tool(name) {
            return WriteToolOutcome::error(format!(
                "Unknown GitHub write tool: {name}. This runner only runs the GitHub write tools."
            ));
        }
        if !self.writes_enabled {
            return WriteToolOutcome::refused(NOT_ENABLED_TEXT.to_string());
        }
        if token.trim().is_empty() {
            return WriteToolOutcome::error(NOT_CONNECTED_TEXT.to_string());
        }
        let base = api_base.trim_end_matches('/');
        match name {
            "github_prepare_pull_request" => self.run_prepare(http, base, token, args),
            "github_push_prepared" => self.run_push(http, base, token, args),
            "github_open_pull_request" => self.run_open(http, base, token, args),
            "github_comment_issue" => self.run_comment(http, base, token, args),
            _ => WriteToolOutcome::error(format!("Unknown GitHub write tool: {name}.")),
        }
    }

    /// Find the grant for one executor call: a stored
    /// record whose payload hash equals this call's
    /// payload fingerprint, whose tool matches, and whose
    /// stage is the stage this executor needs. Returns
    /// None when there is no such grant, in which case
    /// the executor must refuse and make no HTTP call.
    fn find_grant(&self, tool: &str, args: &Value, stage: u8) -> Option<&ApprovalRecord> {
        let (hash, _recipient) = payload_fingerprint(tool, args);
        match self.grants.get(&hash) {
            Some(record) if record.tool == tool && record.stage == stage => Some(record),
            _ => None,
        }
    }

    /// Remove the grant a record represents, so it cannot
    /// buy a second execution.
    fn consume_grant(&mut self, record: &ApprovalRecord) {
        self.grants.remove(&record.payload_hash);
    }

    /// `github_prepare_pull_request`: read the current
    /// state of every changed path through the read path,
    /// build the diff summary, and store the change set.
    /// No network write of any kind happens here.
    fn run_prepare(
        &mut self,
        http: &dyn Http,
        base: &str,
        token: &str,
        args: &Value,
    ) -> WriteToolOutcome {
        let owner = match need_str(args, "owner") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let repo = match need_str(args, "repo") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let base_branch = match need_str(args, "base") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let branch = match need_str(args, "branch") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let title = match need_str(args, "title") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let body = args
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let commit_message = match need_str(args, "commit_message") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let changes = match parse_changes(args) {
            Ok(changes) => changes,
            Err(outcome) => return outcome,
        };
        let mut diff_lines: Vec<String> = Vec::new();
        for change in &changes {
            match diff_line(http, base, token, &owner, &repo, change) {
                Ok(line) => diff_lines.push(line),
                Err(outcome) => return outcome,
            }
        }
        let mut change = PreparedChange {
            id: String::new(),
            owner,
            repo,
            base: base_branch,
            branch,
            title,
            body,
            commit_message,
            changes,
            change_set_hash: String::new(),
            diff_summary: diff_lines.join("\n"),
            state: PreparedState::Prepared,
        };
        change.change_set_hash = change_set_hash(&change);
        let summary = change.summary_text();
        let diff_summary = change.diff_summary.clone();
        let owner = change.owner.clone();
        let repo = change.repo.clone();
        let branch = change.branch.clone();
        let base_branch = change.base.clone();
        let id = self.store.insert(change);
        WriteToolOutcome::drafted(format!(
            "Prepared {id} for {owner}/{repo}. Nothing has been sent to GitHub.\nBranch: {branch}, from {base_branch}.\nFiles:\n{diff_summary}\nSummary for approval: {summary}"
        ))
    }

    /// `github_push_prepared`: stage one. Creates the
    /// branch when absent, then applies each change
    /// through the Contents API, one commit per file.
    fn run_push(
        &mut self,
        http: &dyn Http,
        base: &str,
        token: &str,
        args: &Value,
    ) -> WriteToolOutcome {
        let prepare_id = match need_str(args, "prepare_id") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        if let Err(outcome) = need_str(args, "summary") {
            return outcome;
        }
        let record = match self.find_grant("github_push_prepared", args, PUSH_STAGE) {
            Some(record) => record.clone(),
            None => return WriteToolOutcome::refused(NO_APPROVAL_TEXT.to_string()),
        };
        let change = match self.store.get(&prepare_id) {
            Some(change) => change.clone(),
            None => {
                return WriteToolOutcome::error(format!(
                    "No prepared change with id {prepare_id} is stored. Prepare the change first, and note that a prepared change does not survive the app closing."
                ));
            }
        };
        if change.state != PreparedState::Prepared {
            return WriteToolOutcome::error(format!(
                "Prepared change {prepare_id} is {}, so it cannot be pushed again.",
                change.state.plain_name()
            ));
        }
        self.consume_grant(&record);
        match push_change_set(http, base, token, &change) {
            Ok((head_sha, notes)) => {
                self.store.mark_pushed(&prepare_id, head_sha.clone());
                let mut text = format!(
                    "Pushed branch {} in {}/{} from prepared change {prepare_id}. One commit per file, {} file{}. Head is now {head_sha}. The pull request is not open yet: opening it needs its own stage two approval.",
                    change.branch,
                    change.owner,
                    change.repo,
                    change.changes.len(),
                    if change.changes.len() == 1 { "" } else { "s" },
                );
                if !notes.is_empty() {
                    text.push_str(&format!("\nNotes: {}", notes.join(" ")));
                }
                WriteToolOutcome::ok(text)
            }
            Err(text) => WriteToolOutcome::error(text),
        }
    }

    /// `github_open_pull_request`: stage two. Opens the
    /// pull request for a pushed change set.
    fn run_open(
        &mut self,
        http: &dyn Http,
        base: &str,
        token: &str,
        args: &Value,
    ) -> WriteToolOutcome {
        let prepare_id = match need_str(args, "prepare_id") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        if let Err(outcome) = need_str(args, "summary") {
            return outcome;
        }
        let draft = args.get("draft").and_then(Value::as_bool).unwrap_or(true);
        let record = match self.find_grant("github_open_pull_request", args, OPEN_STAGE) {
            Some(record) => record.clone(),
            None => return WriteToolOutcome::refused(NO_APPROVAL_TEXT.to_string()),
        };
        let change = match self.store.get(&prepare_id) {
            Some(change) => change.clone(),
            None => {
                return WriteToolOutcome::error(format!(
                    "No prepared change with id {prepare_id} is stored. Prepare the change first, and note that a prepared change does not survive the app closing."
                ));
            }
        };
        let branch = match &change.state {
            PreparedState::Pushed { branch, .. } => branch.clone(),
            PreparedState::Prepared => {
                return WriteToolOutcome::error(format!(
                    "Prepared change {prepare_id} has not been pushed yet, so there is nothing to open a pull request from. Push it first with its stage one approval."
                ));
            }
            PreparedState::Opened { pr_url, .. } => {
                return WriteToolOutcome::error(format!(
                    "Prepared change {prepare_id} is already open as a pull request: {pr_url}"
                ));
            }
        };
        self.consume_grant(&record);
        let url = format!("{base}/repos/{}/{}/pulls", change.owner, change.repo);
        let payload = json!({
            "title": change.title,
            "body": change.body,
            "head": branch,
            "base": change.base,
            "draft": draft,
        });
        let reply = match http.post_json(&url, Some(token), &payload) {
            Ok(reply) => reply,
            Err(err) => return WriteToolOutcome::error(plain_http_error(&err)),
        };
        let value = match parse_reply(&reply) {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let pr_url = text_field(&value, "html_url");
        let pr_number = value.get("number").and_then(Value::as_u64).unwrap_or(0);
        if pr_url.is_empty() {
            return WriteToolOutcome::error(
                "GitHub sent a reply in a shape that was not expected.".to_string(),
            );
        }
        self.store
            .mark_opened(&prepare_id, pr_url.clone(), pr_number);
        WriteToolOutcome::ok(format!(
            "Opened pull request #{pr_number} in {}/{}: {pr_url}. It opened {}.",
            change.owner,
            change.repo,
            if draft {
                "as a draft"
            } else {
                "ready for review, not as a draft"
            }
        ))
    }

    /// `github_comment_issue`: single stage. Posts one
    /// comment on one issue.
    fn run_comment(
        &mut self,
        http: &dyn Http,
        base: &str,
        token: &str,
        args: &Value,
    ) -> WriteToolOutcome {
        let owner = match need_str(args, "owner") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let repo = match need_str(args, "repo") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let number = match need_number(args) {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let body = match need_str(args, "body") {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let record = match self.find_grant("github_comment_issue", args, COMMENT_STAGE) {
            Some(record) => record.clone(),
            None => return WriteToolOutcome::refused(NO_APPROVAL_TEXT.to_string()),
        };
        self.consume_grant(&record);
        let url = format!("{base}/repos/{owner}/{repo}/issues/{number}/comments");
        let reply = match http.post_json(&url, Some(token), &json!({ "body": body })) {
            Ok(reply) => reply,
            Err(err) => return WriteToolOutcome::error(plain_http_error(&err)),
        };
        let value = match parse_reply(&reply) {
            Ok(value) => value,
            Err(outcome) => return outcome,
        };
        let comment_url = text_field(&value, "html_url");
        if comment_url.is_empty() {
            return WriteToolOutcome::error(
                "GitHub sent a reply in a shape that was not expected.".to_string(),
            );
        }
        WriteToolOutcome::ok(format!(
            "Comment posted on {owner}/{repo} issue #{number}: {comment_url}"
        ))
    }
}

/// Read a required string argument, or name what is
/// missing.
fn need_str(args: &Value, key: &str) -> Result<String, WriteToolOutcome> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(WriteToolOutcome::error(format!(
            "Missing argument: {key} is needed for this GitHub call."
        ))),
    }
}

/// Read the required `number` argument.
fn need_number(args: &Value) -> Result<u64, WriteToolOutcome> {
    match args.get("number").and_then(Value::as_u64) {
        Some(number) => Ok(number),
        None => Err(WriteToolOutcome::error(
            "Missing argument: number is needed for this GitHub call.".to_string(),
        )),
    }
}

/// Parse the `changes` array of a prepare call into
/// file changes, naming the entry that is wrong.
fn parse_changes(args: &Value) -> Result<Vec<FileChange>, WriteToolOutcome> {
    let Some(items) = args.get("changes").and_then(Value::as_array) else {
        return Err(WriteToolOutcome::error(
            "Missing argument: changes is needed for this GitHub call, as an array of file changes."
                .to_string(),
        ));
    };
    if items.is_empty() {
        return Err(WriteToolOutcome::error(
            "The changes list is empty, so there is nothing to prepare.".to_string(),
        ));
    }
    let mut changes = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(path) = item
            .get("path")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|path| !path.is_empty())
        else {
            return Err(WriteToolOutcome::error(format!(
                "Change {} has no path, so the prepare cannot run.",
                index + 1
            )));
        };
        let delete = item.get("delete").and_then(Value::as_bool).unwrap_or(false);
        if delete {
            changes.push(FileChange {
                path: path.to_string(),
                content: None,
                delete: true,
            });
            continue;
        }
        let Some(content) = item.get("content").and_then(Value::as_str) else {
            return Err(WriteToolOutcome::error(format!(
                "Change {} for {path} has no content and is not marked as a delete, so the prepare cannot run.",
                index + 1
            )));
        };
        changes.push(FileChange {
            path: path.to_string(),
            content: Some(content.to_string()),
            delete: false,
        });
    }
    Ok(changes)
}

/// How many lines a text holds, for diff summaries. An
/// empty text has no lines; a trailing newline does not
/// add a line.
fn line_count(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.lines().count()
    }
}

/// Work out one file's diff summary line by reading its
/// current contents through the existing read path.
///
/// A file the read path truncates is reported as not
/// diffable; the prepare still succeeds. A file that is
/// not there reads as absent. Any other read failure
/// stops the prepare with that failure's plain words,
/// because a summary built on a failed read would not
/// be honest.
fn diff_line(
    http: &dyn Http,
    base: &str,
    token: &str,
    owner: &str,
    repo: &str,
    change: &FileChange,
) -> Result<String, WriteToolOutcome> {
    let outcome = run_read_tool(
        http,
        base,
        token,
        "github_read_file",
        &json!({ "owner": owner, "repo": repo, "path": change.path }),
    );
    if outcome.is_error {
        if outcome.text == NOT_FOUND_TEXT {
            return Ok(match &change.content {
                Some(content) if !change.delete => format!(
                    "- {}: added, {} line{}",
                    change.path,
                    line_count(content),
                    if line_count(content) == 1 { "" } else { "s" }
                ),
                _ => format!(
                    "- {}: delete asked, but the file is not there now, so nothing will be removed",
                    change.path
                ),
            });
        }
        return Err(WriteToolOutcome::error(outcome.text));
    }
    if outcome.text.contains("[Truncated:") {
        return Ok(format!(
            "- {}: not diffable. GitHub cut off the current file before its end, so no line counts are given; pushing will replace the whole file.",
            change.path
        ));
    }
    // The read path answers "File {name}:\n{body}".
    let current = outcome
        .text
        .split_once('\n')
        .map(|(_head, body)| body.to_string())
        .unwrap_or_default();
    if change.delete {
        return Ok(format!(
            "- {}: deleted, {} line{} removed",
            change.path,
            line_count(&current),
            if line_count(&current) == 1 { "" } else { "s" }
        ));
    }
    let new_content = change.content.as_deref().unwrap_or("");
    if current == new_content {
        return Ok(format!(
            "- {}: no change, the file already holds this content",
            change.path
        ));
    }
    Ok(format!(
        "- {}: changed, {} line{} before, {} line{} after",
        change.path,
        line_count(&current),
        if line_count(&current) == 1 { "" } else { "s" },
        line_count(new_content),
        if line_count(new_content) == 1 {
            ""
        } else {
            "s"
        },
    ))
}

/// Execute a push: create the branch when absent, then
/// apply each change through the Contents API, one
/// commit per file. Returns the final head sha and any
/// notes, or a plain-words failure that names the file
/// the sequence stopped at and the files already
/// committed. On failure nothing about the prepared
/// state changes: the change set is still marked
/// prepared, so it can be pushed again once the problem
/// is fixed.
fn push_change_set(
    http: &dyn Http,
    base: &str,
    token: &str,
    change: &PreparedChange,
) -> Result<(String, Vec<String>), String> {
    let mut head_sha = ensure_branch(http, base, token, change)?;
    let mut done: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for file in &change.changes {
        match apply_change(http, base, token, change, file) {
            Ok(Some(sha)) => {
                head_sha = sha;
                done.push(file.path.clone());
            }
            Ok(None) => notes.push(format!(
                "{} was already gone, so its delete needed no commit.",
                file.path
            )),
            Err(err) => {
                let already = if done.is_empty() {
                    "No files were committed.".to_string()
                } else {
                    format!(
                        "Files already committed on branch {}: {}.",
                        change.branch,
                        done.join(", ")
                    )
                };
                return Err(format!(
                    "Pushing stopped at {}: {} {already} The prepared change is still marked not pushed, so it can be pushed again after the problem is fixed.",
                    file.path,
                    plain_http_error(&err)
                ));
            }
        }
    }
    Ok((head_sha, notes))
}

/// Make sure the target branch exists, creating it from
/// the base branch head when absent. Returns the sha the
/// branch head starts from.
fn ensure_branch(
    http: &dyn Http,
    base: &str,
    token: &str,
    change: &PreparedChange,
) -> Result<String, String> {
    let branch_ref_url = format!(
        "{base}/repos/{}/{}/git/ref/heads/{}",
        change.owner, change.repo, change.branch
    );
    match http.get(&branch_ref_url, Some(token)) {
        Ok(reply) => {
            let value = parse_reply_text(&reply)?;
            return Ok(ref_sha(&value));
        }
        Err(err) => {
            if !err.contains("404") {
                return Err(format!("The push did not run: {}", plain_http_error(&err)));
            }
        }
    }
    let base_ref_url = format!(
        "{base}/repos/{}/{}/git/ref/heads/{}",
        change.owner, change.repo, change.base
    );
    let base_reply = http.get(&base_ref_url, Some(token)).map_err(|err| {
        format!(
            "The push did not run: the base branch {} could not be read. {}",
            change.base,
            plain_http_error(&err)
        )
    })?;
    let base_value = parse_reply_text(&base_reply)?;
    let base_sha = ref_sha(&base_value);
    if base_sha.is_empty() {
        return Err(
            "The push did not run: GitHub sent a reply in a shape that was not expected."
                .to_string(),
        );
    }
    let create_url = format!("{base}/repos/{}/{}/git/refs", change.owner, change.repo);
    let payload = json!({
        "ref": format!("refs/heads/{}", change.branch),
        "sha": base_sha,
    });
    http.post_json(&create_url, Some(token), &payload)
        .map_err(|err| {
            format!(
                "The push did not run: branch {} could not be created. {}",
                change.branch,
                plain_http_error(&err)
            )
        })?;
    Ok(base_sha)
}

/// Apply one file change on the target branch. Returns
/// the new head commit sha, or None when there was
/// nothing to commit (a delete of a file that is already
/// gone).
fn apply_change(
    http: &dyn Http,
    base: &str,
    token: &str,
    change: &PreparedChange,
    file: &FileChange,
) -> Result<Option<String>, String> {
    let url = format!(
        "{base}/repos/{}/{}/contents/{}?ref={}",
        change.owner, change.repo, file.path, change.branch
    );
    let current_sha = match http.get(&url, Some(token)) {
        Ok(reply) => {
            let value = parse_reply_text(&reply)?;
            let sha = text_field(&value, "sha");
            if sha.is_empty() {
                None
            } else {
                Some(sha)
            }
        }
        Err(err) => {
            if err.contains("404") {
                None
            } else {
                return Err(err);
            }
        }
    };
    if file.delete {
        let Some(sha) = current_sha else {
            return Ok(None);
        };
        let payload = json!({
            "message": change.commit_message,
            "sha": sha,
            "branch": change.branch,
        });
        let reply = http.delete_json(&url, Some(token), &payload)?;
        let value = parse_reply_text(&reply)?;
        return Ok(Some(commit_sha(&value)));
    }
    let content = file.content.as_deref().unwrap_or("");
    let mut payload = json!({
        "message": change.commit_message,
        "content": base64::encode(content.as_bytes()),
        "branch": change.branch,
    });
    if let Some(sha) = current_sha {
        payload["sha"] = Value::String(sha);
    }
    let reply = http.put_json(&url, Some(token), &payload)?;
    let value = parse_reply_text(&reply)?;
    Ok(Some(commit_sha(&value)))
}

/// Parse a JSON reply body, or the plain-words error
/// outcome for an unreadable reply.
fn parse_reply(body: &str) -> Result<Value, WriteToolOutcome> {
    serde_json::from_str(body).map_err(|_| {
        WriteToolOutcome::error("GitHub sent a reply that could not be read.".to_string())
    })
}

/// Parse a JSON reply body inside the push sequence,
/// where failures travel as plain strings.
fn parse_reply_text(body: &str) -> Result<Value, String> {
    serde_json::from_str(body)
        .map_err(|_| "GitHub sent a reply that could not be read.".to_string())
}

/// The string at `key`, or an empty string.
fn text_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// The sha at `object.sha` in a git ref reply.
fn ref_sha(value: &Value) -> String {
    value
        .get("object")
        .map(|object| text_field(object, "sha"))
        .unwrap_or_default()
}

/// The sha at `commit.sha` in a Contents API reply.
fn commit_sha(value: &Value) -> String {
    value
        .get("commit")
        .map(|commit| text_field(commit, "sha"))
        .unwrap_or_default()
}

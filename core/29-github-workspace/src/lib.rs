//! Module 29-github-workspace: GitHub workspace import,
//! connect, and publish (parity ledger NG28).
//!
//! The original AndroidHarness imports a GitHub repository
//! into its own workspace, connects a plain workspace to a
//! repository, and publishes picked files through commit,
//! push, and a pull request. This crate is that flow, ported
//! one for one in shape:
//!
//! - `url`: what counts as a GitHub repository address, and
//!   the clone address a name resolves to under the
//!   configured clone base.
//! - `git_runner`: the seam between this crate and a git
//!   program. The production runner spawns the configured
//!   git; tests drive a script or a real local fixture.
//! - `changes`: the two git output parsers (porcelain
//!   status and numstat), ported with the original's caps
//!   and its private-path rule.
//! - `repo`: deterministic git operations over one checked
//!   out workspace: inspect, connect, publish (stage picked
//!   files, commit, push, verify), and the read-only pull
//!   request branch comparison. Never force-pushes.
//! - `pr`: the GitHub pull request endpoints (default
//!   branch, branch list, find open, create), through the
//!   GitHub connector's `Http` seam.
//! - `flow`: the surface the shell drives: repository list,
//!   import, the access check, and the two-stage publish
//!   flow. Stage one (commit and push) and stage two (open
//!   the pull request) each run only against a matching
//!   approval grant from pa-approvals, consumed on use,
//!   exactly like the GitHub write tools in
//!   19-connector-github. The publish switch ships off.
//!
//! The token arrives as a parameter and is only ever handed
//! to the `Http` seam as the bearer header. It is never
//! written into a result, a diagnostic, or a grant, and git
//! output is secret-redacted before it can reach a result.

pub mod changes;
pub mod config;
pub mod flow;
pub mod git_runner;
pub mod pr;
pub mod repo;
pub mod url;

pub use changes::{GitChange, PrFile};
pub use config::GhWorkspaceConfig;
pub use flow::{
    prepare_publish, prepare_pull_request, PublishFlow, PublishPreview, NOT_ENABLED_TEXT,
    NO_APPROVAL_TEXT, OPEN_PR_TOOL, PUBLISH_TOOL,
};
pub use git_runner::{GitOutput, GitRunner, ProcessGitRunner};
pub use pr::{PrClient, PrInfo, PrPlan};
pub use repo::{CommitIdentity, OpFailure, PullRequestBranch, RepoClient, RepoState};
pub use url::{canonical_url, clone_url, repository_name, repository_path};

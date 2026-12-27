//! Module 29-github-provision: GitHub token provisioning
//! into the local toolchain (parity item NG29).
//!
//! The signed-in GitHub token's master copy lives in the
//! shell's KeyVault; the connector reads it from there.
//! The workspace Bash and git flows cannot read the vault,
//! so, exactly like the original AndroidHarness
//! `GitHubProvision.kt` plus `LinuxEnvironment.materializeGitHub`,
//! this module materializes disposable toolchain copies
//! under the toolchain prefix on every app start and every
//! sign-in state change:
//!
//! - `<prefix>/home/.gh-token` (0600): the file agents and
//!   shell tools can read for the token.
//! - `<prefix>/home/.config/gh/hosts.yml` (0600): the gh
//!   CLI auth file for the same token.
//! - `<prefix>/etc/gitconfig` (0600): safe.directory, a
//!   default commit identity, main as the default branch,
//!   and an insteadOf rewrite that injects the token into
//!   every `https://github.com/` URL, so git HTTPS flows
//!   authenticate without an interactive credential helper.
//!
//! Sign-out (no token) removes the two auth files and
//! rewrites the gitconfig without the rewrite, so public
//! clones keep working anonymously. Every write is
//! idempotent: a file is rewritten only when its content
//! or mode has drifted.
//!
//! Token handling law for this module: the token value is
//! never logged, never put in a diagnostic note or a
//! telemetry event, and never carried in a report or an
//! error string. Reports carry counts and plain-words
//! notes only. Test tokens in this crate are invented
//! values, never a real credential.

mod bodies;
mod config;
mod provision;
mod write_private;

pub use bodies::{gh_hosts_yaml, git_config_body, has_token, token_file_body};
pub use config::ProvisionConfig;
pub use provision::{check_materialized, paths, provision, ProvisionPaths, ProvisionReport};

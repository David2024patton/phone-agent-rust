//! GitHub's pull request endpoints, ported from the
//! original's GitHubPullRequests.kt. Never merges, closes,
//! or edits an existing pull request.
//!
//! Calls ride the GitHub connector's `Http` seam and its
//! base-URL shape: the seam returns the reply body for both
//! success and HTTP error statuses, so a create that fails
//! is read from its body and mapped through the original's
//! failure words.

use pa_connector_github::Http;
use serde_json::{json, Value};

use crate::repo::{OpFailure, PullRequestBranch};

/// One pull request, as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrInfo {
    /// The pull request number.
    pub number: u64,
    /// The pull request page URL.
    pub url: String,
    /// The pull request title.
    pub title: String,
    /// True when the pull request is a draft.
    pub draft: bool,
    /// The base branch name.
    pub base: String,
    /// The head branch name.
    pub head: String,
}

/// A prepared pull request: the branch comparison, the
/// repository default branch, and an already-open pull
/// request from this branch when one exists (which is
/// returned instead of opening a duplicate).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrPlan {
    /// The branch comparison the pull request would carry.
    pub branch: PullRequestBranch,
    /// The repository's default branch.
    pub default_branch: String,
    /// An open pull request from this branch, when one
    /// already exists.
    pub existing: Option<PrInfo>,
}

/// The pull request client: an `Http` transport, an API
/// base, and the token for its calls. The token is only
/// ever handed to the seam as the bearer header.
pub struct PrClient<'a> {
    http: &'a dyn Http,
    api_base: String,
    bearer: String,
    body_max_chars: usize,
}

impl<'a> PrClient<'a> {
    /// Build a client. `body_max_chars` caps the pull
    /// request body, from the named setting.
    pub fn new(http: &'a dyn Http, api_base: &str, bearer: &str, body_max_chars: usize) -> Self {
        PrClient {
            http,
            api_base: api_base.trim_end_matches('/').to_string(),
            bearer: bearer.to_string(),
            body_max_chars,
        }
    }

    fn get_json(&self, path: &str) -> Result<Value, OpFailure> {
        let url = format!("{}{}", self.api_base, path);
        let body = self
            .http
            .get(&url, Some(&self.bearer))
            .map_err(|detail| OpFailure::plain("GitHub", detail))?;
        serde_json::from_str(&body)
            .map_err(|_| OpFailure::plain("GitHub", "GitHub returned an unreadable reply."))
    }

    /// The repository's default branch.
    pub fn default_branch(&self, repository: &str) -> Result<String, OpFailure> {
        let value = self.get_json(&format!("/repos/{repository}"))?;
        value
            .get("default_branch")
            .and_then(|branch| branch.as_str())
            .filter(|branch| !branch.is_empty())
            .map(|branch| branch.to_string())
            .ok_or_else(|| {
                OpFailure::plain(
                    "GitHub",
                    format!("GitHub did not report a default branch for {repository}."),
                )
            })
    }

    /// The repository access check the publish flow runs
    /// before pushing: the repository must not be archived
    /// and the account must be able to push. Ported from
    /// the original's checkAccess.
    pub fn check_access(&self, repository: &str) -> Result<(), OpFailure> {
        let value = self.get_json(&format!("/repos/{repository}"))?;
        if value
            .get("archived")
            .and_then(|archived| archived.as_bool())
            == Some(true)
        {
            return Err(OpFailure::plain(
                "Publish",
                "This GitHub repository is archived. Unarchive it before publishing.",
            ));
        }
        if let Some(push) = value
            .get("permissions")
            .and_then(|permissions| permissions.get("push"))
            .and_then(|push| push.as_bool())
        {
            if !push {
                return Err(OpFailure::plain(
                    "Publish",
                    format!(
                        "This GitHub account cannot push to {repository}. Ask for write access or connect a repository you can write to."
                    ),
                ));
            }
        }
        Ok(())
    }

    /// The repository's branch names, up to 100.
    pub fn branches(&self, repository: &str) -> Result<Vec<String>, OpFailure> {
        let value = self.get_json(&format!("/repos/{repository}/branches?per_page=100"))?;
        let names = value
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("name").and_then(|name| name.as_str()))
                    .map(|name| name.to_string())
                    .collect()
            })
            .unwrap_or_default();
        Ok(names)
    }

    /// The open pull request from `branch` in `repository`,
    /// when one exists.
    pub fn find_open(&self, repository: &str, branch: &str) -> Result<Option<PrInfo>, OpFailure> {
        let owner = repository.split('/').next().unwrap_or_default();
        let path = format!(
            "/repos/{repository}/pulls?state=open&head={owner}%3A{}&per_page=1",
            url_encode(branch)
        );
        let value = self.get_json(&path)?;
        let found = value
            .as_array()
            .and_then(|items| items.iter().find_map(pr_info_from));
        Ok(found)
    }

    /// Create the pull request. A 422 saying one already
    /// exists returns the existing one, like the original.
    pub fn create(
        &self,
        repository: &str,
        branch: &str,
        base: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<PrInfo, OpFailure> {
        let body_text: String = body.chars().take(self.body_max_chars).collect();
        let payload = json!({
            "title": title.trim(),
            "head": branch,
            "base": base,
            "body": body_text,
            "draft": draft,
            "maintainer_can_modify": true,
        });
        let url = format!("{}/repos/{repository}/pulls", self.api_base);
        let reply = self
            .http
            .post_json(&url, Some(&self.bearer), &payload)
            .map_err(|detail| OpFailure::plain("Pull request", detail))?;
        let value: Value = serde_json::from_str(&reply).map_err(|_| {
            OpFailure::plain(
                "Pull request",
                "GitHub returned an unreadable pull request. Check GitHub before retrying.",
            )
        })?;
        if let Some(info) = pr_info_from(&value) {
            return Ok(info);
        }
        // The reply is an error body: read its words and map
        // them through the original's failure text.
        let message = value
            .get("message")
            .and_then(|message| message.as_str())
            .unwrap_or_default()
            .to_string();
        let mut details = vec![message.clone()];
        if let Some(errors) = value.get("errors").and_then(|errors| errors.as_array()) {
            for error in errors {
                if let Some(text) = error.get("message").and_then(|text| text.as_str()) {
                    details.push(text.to_string());
                }
            }
        }
        let joined = details.join(" ");
        if joined.to_lowercase().contains("already exists") {
            if let Ok(Some(existing)) = self.find_open(repository, branch) {
                return Ok(existing);
            }
        }
        Err(OpFailure::plain(
            "Pull request",
            pull_request_failure(&joined),
        ))
    }
}

/// Read a pull request object into a [`PrInfo`]. The page
/// URL must be a github.com URL, like the original.
pub fn pr_info_from(item: &Value) -> Option<PrInfo> {
    let number = item.get("number")?.as_u64()?;
    let url = item.get("html_url")?.as_str()?;
    if !url.starts_with("https://github.com/") {
        return None;
    }
    Some(PrInfo {
        number,
        url: url.to_string(),
        title: item
            .get("title")
            .and_then(|title| title.as_str())
            .unwrap_or_default()
            .to_string(),
        draft: item
            .get("draft")
            .and_then(|draft| draft.as_bool())
            .unwrap_or(false),
        base: item
            .get("base")
            .and_then(|base| base.get("ref"))
            .and_then(|name| name.as_str())
            .unwrap_or_default()
            .to_string(),
        head: item
            .get("head")
            .and_then(|head| head.get("ref"))
            .and_then(|name| name.as_str())
            .unwrap_or_default()
            .to_string(),
    })
}

/// The original's failure words for a pull request create
/// that GitHub refused.
pub fn pull_request_failure(detail: &str) -> String {
    let lower = detail.to_lowercase();
    if lower.contains("draft") {
        "This repository doesn't support draft pull requests. Turn off Draft and try again."
            .to_string()
    } else if lower.contains("no commits between") {
        "GitHub sees no commits between the branches. Push your latest commits first.".to_string()
    } else if lower.contains("head") && lower.contains("invalid") {
        "GitHub can't find this branch. Push it first, then try again.".to_string()
    } else if lower.contains("base") && lower.contains("invalid") {
        "GitHub can't find the base branch. Choose another base branch.".to_string()
    } else if detail.trim().is_empty() {
        "GitHub couldn't open the pull request.".to_string()
    } else {
        format!("GitHub couldn't open the pull request: {detail}")
    }
}

/// A short title from the branch's only commit, or from
/// the branch name. Ported from the original.
pub fn suggest_title(branch: &PullRequestBranch) -> String {
    if branch.commits.len() == 1 {
        return branch.commits[0].chars().take(120).collect();
    }
    let tail = branch.branch.rsplit('/').next().unwrap_or(&branch.branch);
    let spaced: String = tail
        .chars()
        .map(|c| if c == '-' || c == '_' { ' ' } else { c })
        .collect();
    let spaced = spaced.trim().to_string();
    if spaced.is_empty() {
        return branch.branch.clone();
    }
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => branch.branch.clone(),
    }
}

/// Minimal percent encoding for a query value (branch
/// names in the find-open call).
fn url_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pr_info_reads_the_github_shape() {
        let value = json!({
            "number": 7,
            "html_url": "https://github.com/octocat/alpha/pull/7",
            "title": "Fix x",
            "draft": true,
            "base": {"ref": "main"},
            "head": {"ref": "fix-x"}
        });
        let info = pr_info_from(&value).expect("info");
        assert_eq!(info.number, 7);
        assert!(info.draft);
        assert_eq!(info.base, "main");
        let foreign = json!({"number": 1, "html_url": "https://example.invalid/pr/1"});
        assert!(pr_info_from(&foreign).is_none());
    }

    #[test]
    fn failure_words_match_the_original_cases() {
        assert!(pull_request_failure("No commits between main and fix-x")
            .contains("no commits between"));
        assert!(pull_request_failure("head ref is invalid").contains("can't find this branch"));
    }
}

//! The doctor tool: the original's GitHub check list,
//! including the U12 half (scopes with missing-scope
//! warnings and the rulesets free-plan probe).

use crate::config::EnvDiagConfig;
use crate::github::{first_org_login, first_repo_full_name, json_path, parse_user, GithubApi};
use std::path::Path;

pub const SCOPE_CONSEQUENCES: &[(&str, &str)] = &[
    (
        "delete_repo",
        "the agent cannot delete repos it created via gh (403 on DELETE /repos)",
    ),
    (
        "gist",
        "gist creation and management via gh fails (404/403)",
    ),
    (
        "read:org",
        "org-owned repos and org membership are invisible (404)",
    ),
    (
        "workflow",
        "pushes touching GitHub Actions workflow files are rejected",
    ),
];

pub fn run_doctor(cfg: &EnvDiagConfig, api: &dyn GithubApi, github: bool) -> (String, bool, usize) {
    if !github {
        return (
            "Nothing to check: pass {\"github\": true} (the default).".to_string(),
            false,
            0,
        );
    }
    let mut lines: Vec<String> = Vec::new();
    let token = cfg.github_token.as_deref().filter(|t| !t.trim().is_empty());
    match token {
        None => lines.push("[fail] token: none configured; push, PR, and private repos need a personal access token (Settings, GitHub). Public HTTPS clones still work anonymously.".to_string()),
        Some(token) => {
            check_api_user(cfg, api, token, &mut lines);
            check_token_file(cfg, &mut lines);
        }
    }
    check_git_transport(cfg, &mut lines);
    if let Some(token) = token {
        check_free_plan_trap(cfg, api, token, &mut lines);
    }
    let fails = lines.iter().filter(|l| l.starts_with("[fail]")).count();
    let warns = lines.iter().filter(|l| l.starts_with("[warn]")).count();
    let summary = if fails > 0 {
        format!("{fails} check(s) failed, {warns} warning(s)")
    } else if warns > 0 {
        format!("all reachable checks ran: {warns} warning(s)")
    } else {
        "all checks passed".to_string()
    };
    let n = lines.len();
    (
        format!("GitHub doctor: {summary}\n{}", lines.join("\n")),
        fails > 0,
        n,
    )
}

fn check_api_user(cfg: &EnvDiagConfig, api: &dyn GithubApi, token: &str, lines: &mut Vec<String>) {
    let reply = match api.get(&cfg.github_api_base, "/user", token) {
        Ok(r) => r,
        Err(e) => {
            lines.push(format!("[fail] API ping: request failed ({e})"));
            return;
        }
    };
    match parse_user(&reply) {
        Err(e) => lines.push(format!("[fail] API ping: {e}")),
        Ok(user) => {
            let plan = user
                .plan
                .as_ref()
                .map(|p| format!(", plan: {p}"))
                .unwrap_or_default();
            lines.push(format!(
                "[ok] API: authenticated as {} ({}{})",
                user.login, user.kind, plan
            ));
            match &user.scopes {
                None => lines.push("[warn] scopes: not reported (fine-grained PATs do not list them via this header); verify the token permissions on github.com in the personal access token settings".to_string()),
                Some(granted) => {
                    lines.push(format!("[ok] scopes: {}", granted.join(", ")));
                    for (scope, consequence) in SCOPE_CONSEQUENCES {
                        if !granted.iter().any(|g| g == scope) {
                            lines.push(format!("[warn] scope `{scope}` missing: {consequence} (re-create the token with it)"));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(unix)]
fn file_mode(path: &Path) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(format!("{:o}", meta.permissions().mode() & 0o777))
}
#[cfg(not(unix))]
fn file_mode(_path: &Path) -> Option<String> {
    None
}

fn check_token_file(cfg: &EnvDiagConfig, lines: &mut Vec<String>) {
    let Some(path) = &cfg.github_token_file else {
        lines.push("[warn] token file: no materialized token file is configured in this build, so its permissions were not checked".to_string());
        return;
    };
    match file_mode(path) {
        Some(m) if m == "600" => lines.push(format!("[ok] token file: {} is 0600", path.display())),
        None => lines.push(format!("[warn] token file: {} not readable from here (mode unknown)", path.display())),
        Some(m) => lines.push(format!("[fail] token file: {} is {m}; should be 0600 (re-save the token in Settings, GitHub, to repair)", path.display())),
    }
}

fn check_git_transport(cfg: &EnvDiagConfig, lines: &mut Vec<String>) {
    let shell = std::process::Command::new("git")
        .arg("var")
        .arg("GIT_SHELL_PATH")
        .current_dir(&cfg.root)
        .output();
    match shell {
        Err(_) => lines
            .push("[warn] git transport: git is not installed here, nothing to verify".to_string()),
        Ok(out) if !out.status.success() => {
            let detail = String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            lines.push(format!("[fail] git config: git cannot run here: {detail} (an inaccessible config file aborts git before any subcommand runs)"));
            lines.push("[warn] git transport: not probed, git does not start".to_string());
        }
        Ok(out) => {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            #[cfg(unix)]
            let exec_ok = {
                use std::os::unix::fs::PermissionsExt;
                std::fs::metadata(&path)
                    .map(|m| m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
            };
            #[cfg(not(unix))]
            let exec_ok = Path::new(&path).exists();
            if exec_ok {
                lines.push(format!(
                    "[ok] git shell path: {path} is executable; git can spawn helpers and hooks"
                ));
            } else {
                lines.push(format!("[fail] git shell path: {path} is not executable; helpers, hooks, and aliases that spawn sh cannot run"));
            }
            let instead = std::process::Command::new("git")
                .args(["config", "--global", "--get-regexp", "^url\\..*insteadof$"])
                .current_dir(&cfg.root)
                .output();
            match instead {
                Ok(o) if o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty() => {
                    lines.push("[ok] git token rewrite: url insteadOf present in the global git config".to_string());
                }
                _ => lines.push("[warn] git token rewrite: no insteadOf entry found; plain https://github.com URLs are anonymous unless a credential helper provides auth".to_string()),
            }
        }
    }
}

fn check_free_plan_trap(
    cfg: &EnvDiagConfig,
    api: &dyn GithubApi,
    token: &str,
    lines: &mut Vec<String>,
) {
    match api.get(&cfg.github_api_base, "/user/repos?visibility=private&affiliation=owner&per_page=1&sort=pushed", token) {
        Ok(r) if r.code == 200 => match first_repo_full_name(&r.body) {
            None => lines.push("[ok] free-plan probe: no private repos to protect".to_string()),
            Some(repo) => probe_rulesets(cfg, api, token, &repo, lines),
        },
        Ok(r) => lines.push(format!("[warn] free-plan probe: could not list private repos (HTTP {}); protection state unknown", r.code)),
        Err(_) => lines.push("[warn] free-plan probe: could not list private repos (network); protection state unknown".to_string()),
    }
    if let Ok(orgs) = api.get(&cfg.github_api_base, "/user/orgs?per_page=1", token) {
        if orgs.code == 200 {
            if let Some(org) = first_org_login(&orgs.body) {
                match api.get(&cfg.github_api_base, &format!("/orgs/{org}/repos?type=private&per_page=1&sort=pushed"), token) {
                    Ok(r) if r.code == 200 => match first_repo_full_name(&r.body) {
                        Some(repo) => probe_rulesets(cfg, api, token, &repo, lines),
                        None => lines.push(format!("[warn] org probe: no private {org} repo visible to this token; that repo protection state is unchecked")),
                    },
                    _ => lines.push(format!("[warn] org probe: no private {org} repo visible to this token; that repo protection state is unchecked")),
                }
            }
        }
    }
}

fn probe_rulesets(
    cfg: &EnvDiagConfig,
    api: &dyn GithubApi,
    token: &str,
    repo: &str,
    lines: &mut Vec<String>,
) {
    match api.get(&cfg.github_api_base, &format!("/repos/{repo}/rulesets"), token) {
        Err(_) => lines.push("[warn] rulesets probe failed (network)".to_string()),
        Ok(r) if r.code == 200 => lines.push(format!("[ok] rulesets: available for private repos; checked against {repo} (first recently-pushed private repo found; GET-only)")),
        Ok(r) if r.code == 403 => {
            let msg = json_path(&r.body, &["message"]).unwrap_or_else(|| "upgrade required".into());
            lines.push(format!("[warn] FREE-PLAN TRAP: rulesets and branch protection are paywalled for private repos: {repo} (the first recently-pushed private repo found; GET-only) returned 403: {msg}; those branches are UNPROTECTED and force-pushes succeed. Real protection needs GitHub Pro, Team, or org rulesets."));
        }
        Ok(r) => {
            let msg = json_path(&r.body, &["message"]).unwrap_or_else(|| "no message".into());
            lines.push(format!("[warn] rulesets probe for {repo}: HTTP {} ({msg})", r.code));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::{ApiReply, GithubApi};
    struct Fake;
    impl GithubApi for Fake {
        fn get(&self, _b: &str, path: &str, _t: &str) -> Result<ApiReply, String> {
            let (code, body, scopes) = if path == "/user" {
                (
                    200,
                    r#"{"login":"octo","type":"User","plan":{"name":"free"}}"#,
                    Some("repo".to_string()),
                )
            } else if path.starts_with("/user/repos") {
                (200, r#"[{"full_name":"octo/secret"}]"#, None)
            } else if path.starts_with("/user/orgs") {
                (200, "[]", None)
            } else if path.contains("rulesets") {
                (403, r#"{"message":"Upgrade to GitHub Pro"}"#, None)
            } else {
                (404, "{}", None)
            };
            Ok(ApiReply {
                code,
                body: body.into(),
                scopes_header: scopes,
            })
        }
    }
    #[test]
    fn doctor_reports_scopes_and_free_plan_trap() {
        let mut c = EnvDiagConfig::default();
        c.github_token = Some("tok".into());
        let (text, is_err, _) = run_doctor(&c, &Fake, true);
        assert!(!is_err, "{text}");
        assert!(text.contains("authenticated as octo"), "{text}");
        assert!(text.contains("scope `workflow` missing"), "{text}");
        assert!(text.contains("FREE-PLAN TRAP"), "{text}");
        assert!(text.contains("UNPROTECTED"), "{text}");
        // The token value never appears in the report.
        assert!(
            !text.contains("tok\"") && !text.lines().any(|l| l.contains("Bearer")),
            "{text}"
        );
    }
    #[test]
    fn no_token_is_a_fail_line() {
        let c = EnvDiagConfig::default();
        let (text, is_err, _) = run_doctor(&c, &Fake, true);
        assert!(is_err && text.contains("none configured"), "{text}");
    }
}

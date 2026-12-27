//! The GitHub API probe the doctor runs on. The trait
//! is the seam: tests drive a fake, production drives
//! the HTTPS implementation. A token only ever travels
//! in the Authorization header; it is never stored in a
//! result or a diag line.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiUser {
    pub login: String,
    pub kind: String,
    pub plan: Option<String>,
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiReply {
    pub code: u16,
    pub body: String,
    pub scopes_header: Option<String>,
}

pub trait GithubApi {
    fn get(&self, base: &str, path: &str, token: &str) -> Result<ApiReply, String>;
}

pub struct HttpGithubApi;
impl GithubApi for HttpGithubApi {
    fn get(&self, base: &str, path: &str, token: &str) -> Result<ApiReply, String> {
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        let resp = ureq::get(&url)
            .set("Accept", "application/vnd.github+json")
            .set("Authorization", &format!("Bearer {token}"))
            .timeout(std::time::Duration::from_secs(15))
            .call();
        match resp {
            Ok(r) => {
                let scopes = r.header("X-OAuth-Scopes").map(|s| s.to_string());
                let code = r.status();
                let body = r.into_string().unwrap_or_default();
                Ok(ApiReply {
                    code,
                    body,
                    scopes_header: scopes,
                })
            }
            Err(ureq::Error::Status(code, r)) => {
                let scopes = r.header("X-OAuth-Scopes").map(|s| s.to_string());
                let body = r.into_string().unwrap_or_default();
                Ok(ApiReply {
                    code,
                    body,
                    scopes_header: scopes,
                })
            }
            Err(e) => Err(format!("{e}")),
        }
    }
}

pub fn parse_user(reply: &ApiReply) -> Result<ApiUser, String> {
    if reply.code == 401 {
        let msg = json_path(&reply.body, &["message"])
            .unwrap_or_else(|| "invalid or expired token".into());
        return Err(format!("token rejected (401). GitHub says: {msg}"));
    }
    if reply.code != 200 {
        let msg = json_path(&reply.body, &["message"]).unwrap_or_else(|| "(no message)".into());
        return Err(format!("HTTP {}. GitHub says: {msg}", reply.code));
    }
    let value: Value = serde_json::from_str(&reply.body).map_err(|e| e.to_string())?;
    let scopes = reply
        .scopes_header
        .as_ref()
        .map(|h| {
            h.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|v: &Vec<String>| !v.is_empty());
    Ok(ApiUser {
        login: value["login"].as_str().unwrap_or("?").to_string(),
        kind: value["type"].as_str().unwrap_or("?").to_string(),
        plan: value["plan"]["name"].as_str().map(|s| s.to_string()),
        scopes,
    })
}

pub fn json_path(body: &str, keys: &[&str]) -> Option<String> {
    let mut el: Value = serde_json::from_str(body).ok()?;
    for k in keys {
        el = el.get(*k)?.clone();
    }
    el.as_str().map(|s| s.to_string())
}

pub fn first_repo_full_name(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value.as_array()?.first()?["full_name"]
        .as_str()
        .map(|s| s.to_string())
}
pub fn first_org_login(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value.as_array()?.first()?["login"]
        .as_str()
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_user_and_scopes() {
        let reply = ApiReply {
            code: 200,
            body: r#"{"login":"octo","type":"User","plan":{"name":"free"}}"#.into(),
            scopes_header: Some("repo, gist".into()),
        };
        let user = parse_user(&reply).unwrap();
        assert_eq!(user.login, "octo");
        assert_eq!(user.plan.as_deref(), Some("free"));
        assert_eq!(user.scopes.unwrap(), vec!["repo", "gist"]);
        let bad = ApiReply {
            code: 401,
            body: r#"{"message":"Bad credentials"}"#.into(),
            scopes_header: None,
        };
        assert!(parse_user(&bad).unwrap_err().contains("Bad credentials"));
    }
}

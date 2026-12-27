//! The env_status tool: live environment state in
//! plain words, from the harness's own records rather
//! than filesystem forensics.

use crate::config::EnvDiagConfig;
use crate::index::load_index;
use crate::plugins::PluginStore;

pub fn headline_tool_present(name: &str) -> bool {
    if let Ok(paths) = std::env::var("PATH") {
        for dir in paths.split(':') {
            let candidate = std::path::Path::new(dir).join(name);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if std::fs::metadata(&candidate)
                    .map(|m| m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
                {
                    return true;
                }
            }
            #[cfg(not(unix))]
            if candidate.exists() {
                return true;
            }
        }
    }
    false
}

pub fn run_env_status(cfg: &EnvDiagConfig) -> (String, usize) {
    let mut lines = Vec::new();
    let index = load_index(cfg);
    match &index {
        Some(idx) => lines.push(format!(
            "Code index: indexed, {} files, {} symbols, {} edges (folder {})",
            idx.files.len(),
            idx.symbols.len(),
            idx.edges.len(),
            cfg.index_dir_name
        )),
        None => lines.push("Code index: not built yet; run codegraph_sync to build it".to_string()),
    }
    lines.push(format!(
        "Workspace: {} ({} on disk)",
        cfg.root.display(),
        if cfg.root.is_dir() {
            "present"
        } else {
            "missing"
        }
    ));
    let store = PluginStore::new(cfg);
    let plugins = store.list();
    let on = plugins.iter().filter(|p| p.enabled).count();
    lines.push(format!("Plugins: {} installed, {} on", plugins.len(), on));
    let missing: Vec<&String> = cfg
        .headline_tools
        .iter()
        .filter(|t| !headline_tool_present(t))
        .collect();
    if missing.is_empty() {
        lines.push(format!(
            "Headline tools: installed ({})",
            cfg.headline_tools.join(", ")
        ));
    } else {
        lines.push(format!(
            "Headline tools: missing: {} (present tools resolve on the PATH of this process)",
            missing
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    match cfg.github_token.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(_) => {
            let mode = cfg.github_token_file.as_ref().and_then(|p| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::metadata(p).ok().map(|m| format!("{:o}", m.permissions().mode() & 0o777))
                }
                #[cfg(not(unix))]
                { let _ = p; None }
            });
            match mode {
                Some(m) => lines.push(format!("GitHub: a token is configured; the materialized token file mode is {m}; run doctor for the full check")),
                None => lines.push("GitHub: a token is configured; run doctor for the full check".to_string()),
            }
        }
        None => lines.push("GitHub: no token: public HTTPS clones work anonymously; push, PR, and private repos need a personal access token (Settings, GitHub)".to_string()),
    }
    if cfg.access_off() {
        lines.push("Agent settings changes: OFF; the user turned off settings and plugin changes by the agent".to_string());
    } else if cfg.agent_settings_access.eq_ignore_ascii_case("ASK") {
        lines.push(
            "Agent settings changes: ASK; the user approves every change in the chat".to_string(),
        );
    } else {
        lines.push(
            "Agent settings changes: allowed, with sensitive changes always approved".to_string(),
        );
    }
    lines.push(
        "Shell tier: the app process on this device; tools run in the workspace folder above"
            .to_string(),
    );
    lines.push("Notes: there is no /bin/bash on Android; scripts with a #!/bin/bash shebang fail with bad interpreter, so use #!/system/bin/sh for system scripts. Only HTTPS git transport is available in the app toolchain.".to_string());
    let n = lines.len();
    (lines.join("\n"), n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status_reports_real_state() {
        let mut c = EnvDiagConfig::default();
        c.root = std::env::temp_dir();
        let (text, n) = run_env_status(&c);
        assert!(n >= 6, "{text}");
        assert!(text.contains("Code index:"), "{text}");
        assert!(text.contains("GitHub: no token"), "{text}");
    }
}

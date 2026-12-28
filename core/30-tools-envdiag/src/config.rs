//! Plain values the shell passes in. The shell reads the
//! named settings in 01-config and hands this struct in.

use crate::contract::{class_default_on, TOOL_SPECS};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct EnvDiagConfig {
    pub master_enabled: bool,
    pub enabled: HashMap<String, bool>,
    pub root: PathBuf,
    pub plugins_dir: PathBuf,
    pub catalog_dir: PathBuf,
    pub index_dir_name: String,
    pub max_files: u32,
    pub max_file_bytes: u64,
    pub max_results: u32,
    pub default_impact_depth: u32,
    pub default_affected_depth: u32,
    pub max_depth: u32,
    pub github_api_base: String,
    pub github_token: Option<String>,
    pub github_token_file: Option<PathBuf>,
    pub agent_settings_access: String,
    pub headline_tools: Vec<String>,
}

impl EnvDiagConfig {
    pub fn enabled(&self, name: &str) -> bool {
        if let Some(v) = self.enabled.get(name) {
            return *v;
        }
        match crate::contract::spec_for(name) {
            Some(s) => class_default_on(s.class),
            None => false,
        }
    }
    pub fn access_off(&self) -> bool {
        self.agent_settings_access.eq_ignore_ascii_case("OFF")
    }
    pub fn index_dir(&self) -> PathBuf {
        self.root.join(&self.index_dir_name)
    }
    pub fn index_file(&self) -> PathBuf {
        self.index_dir().join("index.json")
    }
}

impl Default for EnvDiagConfig {
    fn default() -> Self {
        let mut enabled = HashMap::new();
        for s in TOOL_SPECS {
            enabled.insert(s.name.to_string(), class_default_on(s.class));
        }
        Self {
            master_enabled: true,
            enabled,
            root: PathBuf::from("workspace"),
            plugins_dir: PathBuf::from("workspace-plugins"),
            catalog_dir: PathBuf::from("workspace-plugins-catalog"),
            index_dir_name: ".alpha83-codegraph".to_string(),
            max_files: 2000,
            max_file_bytes: 512 * 1024,
            max_results: 25,
            default_impact_depth: 2,
            default_affected_depth: 5,
            max_depth: 10,
            github_api_base: "https://api.github.com".to_string(),
            github_token: None,
            github_token_file: None,
            agent_settings_access: "ALLOWED".to_string(),
            headline_tools: ["bash", "git", "gh", "python3", "node", "npm", "pip"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_follow_class() {
        let c = EnvDiagConfig::default();
        assert!(c.enabled("doctor"));
        assert!(!c.enabled("app_plugins"));
        assert!(!c.enabled("nope"));
        assert!(c.index_file().ends_with(".alpha83-codegraph/index.json"));
    }
}

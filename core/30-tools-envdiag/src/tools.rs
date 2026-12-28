//! The family surface: tool definitions and run_tool.

use crate::config::EnvDiagConfig;
use crate::contract::{spec_for, TOOL_SPECS};
use crate::diag;
use crate::github::{GithubApi, HttpGithubApi};
use crate::plugins::{changes, sensitive, PluginStore};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EnvDiagOutcome {
    pub text: String,
    pub is_error: bool,
    pub proof: &'static str,
    pub event: &'static str,
    pub diag: Vec<String>,
}

/// Per-run state: the last plugin search's results, so
/// inspect can name one by its number, like the original.
#[derive(Default)]
pub struct EnvDiagState {
    pub search_results: BTreeMap<String, String>,
}

impl EnvDiagOutcome {
    fn refused(text: impl Into<String>, reason: &str) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
            event: diag::EVENT_REFUSED,
            diag: vec![diag::refused_note(reason)],
        }
    }
    fn done(text: String, is_error: bool, event: &'static str, count: usize, tool: &str) -> Self {
        Self {
            text,
            is_error,
            proof: if is_error { "refused" } else { "executed" },
            event,
            diag: vec![diag::note(tool, count)],
        }
    }
}

fn parameters_for(name: &str) -> (Value, Vec<&'static str>) {
    let string = |d: &str| json!({"type": "string", "description": d});
    let integer = |d: &str| json!({"type": "integer", "description": d});
    match name {
        "codegraph_explore" => (
            json!({"query": string("Symbols, files, or a natural-language code question to explore.")}),
            vec!["query"],
        ),
        "codegraph_node" => (
            json!({
            "name": string("Symbol name. Optional when file is provided."),
            "file": string("Workspace-relative file path. Optional when name is provided."),
            "offset": integer("Optional 1-based first line for file mode."),
            "limit": integer("Optional maximum lines for file mode.")}),
            vec![],
        ),
        "codegraph_impact" => (
            json!({
            "symbol": string("Symbol to analyze."),
            "depth": integer("Dependency traversal depth, 1-10.")}),
            vec!["symbol"],
        ),
        "codegraph_affected" => (
            json!({
            "files": {"type": "array", "items": string("Workspace-relative changed source file."), "description": "Changed source files."},
            "depth": integer("Dependency traversal depth, 1-10.")}),
            vec!["files"],
        ),
        "codegraph_sync" => (json!({}), vec![]),
        "lsp" => (
            json!({
            "operation": string("diagnostics, definition, references, hover or symbols."),
            "path": string("File path relative to the workspace."),
            "line": integer("1-based line, for definition, references and hover."),
            "column": integer("1-based column, for definition, references and hover.")}),
            vec!["operation", "path"],
        ),
        "app_plugins" => (
            json!({
            "action": string("One of: list, search, inspect, install, enable, disable, auto_update, uninstall."),
            "query": string("search: words describing the plugin."),
            "source": string("inspect: a search result number like r2, or a folder or plugin.json path."),
            "token": string("install: the token inspect returned."),
            "scope": string("install: global (default) or project."),
            "plugin": string("enable, disable, auto_update, uninstall: the plugin id or exact name from list."),
            "value": {"type": "boolean", "description": "auto_update: true or false."}}),
            vec!["action"],
        ),
        "doctor" => (
            json!({"github": {"type": "boolean", "description": "Run the GitHub checks (default true; the only check set in this build)."}}),
            vec![],
        ),
        _ => (json!({}), vec![]),
    }
}

pub fn tool_definitions(config: &EnvDiagConfig) -> Value {
    if !config.master_enabled {
        return json!([]);
    }
    let tools: Vec<Value> = TOOL_SPECS.iter().filter(|s| config.enabled(s.name)).map(|spec| {
        let (properties, required) = parameters_for(spec.name);
        json!({"type": "function", "function": {"name": spec.name, "description": spec.description,
            "parameters": {"type": "object", "properties": properties, "required": required}}})
    }).collect();
    Value::Array(tools)
}

/// The approval text when this call must wait, or None.
/// Only app_plugins changes can wait: install, enable,
/// auto-update-on, and uninstall are sensitive in every
/// mode; the rest follow the settings access mode.
pub fn approval_preview(name: &str, arguments: &Value, config: &EnvDiagConfig) -> Option<String> {
    if name != "app_plugins" || config.access_off() {
        return None;
    }
    let action = arguments
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();
    if !changes(&action) {
        return None;
    }
    let value = arguments.get("value").and_then(|v| v.as_bool());
    if sensitive(&action, value) || !config.agent_settings_access.eq_ignore_ascii_case("ALLOWED") {
        return Some(match action.as_str() {
            "install" => "Install a plugin. Plugins can run code on this phone.".to_string(),
            "enable" => {
                "Turn on a plugin. Its hooks and servers start running in new tasks.".to_string()
            }
            "uninstall" => {
                "Uninstall a plugin. Its settings stay until the user removes them.".to_string()
            }
            "auto_update" if value != Some(false) => {
                "Let a plugin update itself when its source publishes a new version.".to_string()
            }
            _ => "Change a plugin.".to_string(),
        });
    }
    None
}

fn str_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
fn int_arg(args: &Value, key: &str) -> Option<u32> {
    args.get(key).and_then(|v| v.as_u64()).map(|n| n as u32)
}

fn run_plugins(args: &Value, config: &EnvDiagConfig, state: &mut EnvDiagState) -> EnvDiagOutcome {
    let store = PluginStore::new(config);
    let action = str_arg(args, "action")
        .map(|a| a.to_lowercase().replace('-', "_"))
        .unwrap_or_default();
    if changes(&action) && config.access_off() {
        return EnvDiagOutcome::refused(
            "The user turned off settings changes by the agent (the agent_settings_access setting is OFF). Tell them to manage plugins on the Plugins page instead.",
            "agent settings access is off");
    }
    let result: Result<(String, usize), String> = (|| {
        match action.as_str() {
            "list" => {
                let all = store.list();
                if all.is_empty() { return Ok(("No plugins are installed. Use search or inspect to find one.".into(), 0)); }
                let body = all.iter().map(|p| format!("- {} · {} {} · {} · {} · auto-update {}",
                    p.id, p.name, p.version, p.scope_label, if p.enabled { "on" } else { "off" },
                    if p.auto_update { "on" } else { "off" })).collect::<Vec<_>>().join("\n");
                Ok((format!("Installed plugins (id · name version · where · on/off · auto-update):\n{body}"), all.len()))
            }
            "search" => {
                let query = str_arg(args, "query").unwrap_or_default();
                let found = store.search(&query);
                state.search_results.clear();
                for (i, (origin, _)) in found.iter().enumerate() {
                    state.search_results.insert(format!("r{}", i + 1), origin.clone());
                }
                if found.is_empty() { return Ok((format!("No plugins matched \"{query}\"."), 0)); }
                let body = found.iter().enumerate().map(|(i, (_, m))| {
                    format!("- r{} · {} {} · {}", i + 1, m.name, m.version, m.description)
                }).collect::<Vec<_>>().join("\n");
                Ok((format!("Results (number · name version). Inspect one by its number:\n{body}"), found.len()))
            }
            "inspect" => {
                let source = str_arg(args, "source").ok_or("inspect needs a source.")?;
                let (token, desc) = store.inspect(&source, &state.search_results)?;
                Ok((format!("token: {token}\n{desc}\n\nTell the user what it adds before you install it."), 1))
            }
            "install" => {
                let token = str_arg(args, "token").ok_or("install needs the token from inspect.")?;
                let project = str_arg(args, "scope").map(|s| s.eq_ignore_ascii_case("project")).unwrap_or(false);
                let label = config.root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Project".into());
                let rec = store.install(&token, project, &label)?;
                let mut text = format!("Installed \"{}\" {} ({}). It applies to new tasks.", rec.name, rec.version, rec.scope_label);
                if !rec.contents.settings.is_empty() {
                    text += &format!(" It needs settings the user fills in on the Plugins page: {}.", rec.contents.settings.join(", "));
                }
                Ok((text, 1))
            }
            "enable" | "disable" => {
                let wanted = str_arg(args, "plugin").ok_or("Name the plugin by its id or name from list.")?;
                let rec = store.find(&wanted)?;
                let on = action == "enable";
                if rec.enabled == on { return Ok((format!("\"{}\" is already {}.", rec.name, if on { "on" } else { "off" }), 1)); }
                let rec = store.set_enabled(&rec.id, on)?;
                Ok((format!("\"{}\" is now {}. It applies to new tasks.", rec.name, if on { "on" } else { "off" }), 1))
            }
            "auto_update" => {
                let on = args.get("value").and_then(|v| v.as_bool()).ok_or("auto_update needs value true or false.")?;
                let wanted = str_arg(args, "plugin").ok_or("Name the plugin by its id or name from list.")?;
                let rec = store.find(&wanted)?;
                let rec = store.set_auto_update(&rec.id, on)?;
                Ok((format!("Automatic updates for \"{}\" are {}.", rec.name, if on { "on" } else { "off" }), 1))
            }
            "uninstall" => {
                let wanted = str_arg(args, "plugin").ok_or("Name the plugin by its id or name from list.")?;
                let rec = store.find(&wanted)?;
                let rec = store.uninstall(&rec.id)?;
                Ok((format!("Uninstalled \"{}\". Its saved settings and keys stay on the Plugins page until the user removes them.", rec.name), 1))
            }
            other => Err(format!("Unknown action \"{other}\". Use list, search, inspect, install, enable, disable, auto_update or uninstall.")),
        }
    })();
    match result {
        Ok((text, n)) => EnvDiagOutcome::done(text, false, diag::EVENT_PLUGINS, n, "app_plugins"),
        Err(e) => EnvDiagOutcome::done(e, true, diag::EVENT_PLUGINS, 0, "app_plugins"),
    }
}

pub fn run_tool(
    name: &str,
    arguments: &Value,
    config: &EnvDiagConfig,
    state: &mut EnvDiagState,
) -> EnvDiagOutcome {
    run_tool_with_api(name, arguments, config, state, &HttpGithubApi)
}

pub fn run_tool_with_api(
    name: &str,
    arguments: &Value,
    config: &EnvDiagConfig,
    state: &mut EnvDiagState,
    api: &dyn GithubApi,
) -> EnvDiagOutcome {
    if !config.master_enabled {
        return EnvDiagOutcome::refused(
            "Environment tools are turned off, so this call was not run.",
            "the master switch is off",
        );
    }
    let Some(spec) = spec_for(name) else {
        return EnvDiagOutcome::refused(
            format!("The tool {name} is not an environment tool, so this call was not run."),
            "an unknown tool name",
        );
    };
    if !config.enabled(name) {
        return EnvDiagOutcome::refused(
            format!(
                "The {} tool is turned off, so this call was not run.",
                spec.title
            ),
            "the tool toggle is off",
        );
    }
    match name {
        "codegraph_explore" => {
            let query = str_arg(arguments, "query").unwrap_or_default();
            if query.is_empty() {
                return EnvDiagOutcome::refused(
                    "Missing required argument: query",
                    "a missing argument",
                );
            }
            let (text, n) = crate::codegraph::explore(config, &query, config.max_results);
            EnvDiagOutcome::done(text, false, diag::EVENT_EXPLORE, n, name)
        }
        "codegraph_node" => {
            let (text, err) = crate::codegraph::node(
                config,
                str_arg(arguments, "name").as_deref(),
                str_arg(arguments, "file").as_deref(),
                int_arg(arguments, "offset"),
                int_arg(arguments, "limit"),
            );
            EnvDiagOutcome::done(text, err, diag::EVENT_NODE, 1, name)
        }
        "codegraph_impact" => {
            let symbol = str_arg(arguments, "symbol").unwrap_or_default();
            if symbol.is_empty() {
                return EnvDiagOutcome::refused(
                    "Missing required argument: symbol",
                    "a missing argument",
                );
            }
            let (text, n) = crate::codegraph::impact(
                config,
                &symbol,
                int_arg(arguments, "depth").unwrap_or(config.default_impact_depth),
            );
            EnvDiagOutcome::done(text, false, diag::EVENT_IMPACT, n, name)
        }
        "codegraph_affected" => {
            let files: Vec<String> = arguments
                .get("files")
                .and_then(|v| v.as_array())
                .map(|rows| {
                    rows.iter()
                        .filter_map(|r| r.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            if files.is_empty() {
                return EnvDiagOutcome::refused(
                    "codegraph_affected needs at least one file",
                    "a missing argument",
                );
            }
            let (text, n) = crate::codegraph::affected(
                config,
                &files,
                int_arg(arguments, "depth").unwrap_or(config.default_affected_depth),
            );
            EnvDiagOutcome::done(text, false, diag::EVENT_AFFECTED, n, name)
        }
        "codegraph_sync" => {
            let (text, n, err) = crate::codegraph::sync(config);
            EnvDiagOutcome::done(text, err, diag::EVENT_SYNC, n, name)
        }
        "lsp" => {
            let operation = str_arg(arguments, "operation")
                .unwrap_or_default()
                .to_lowercase();
            let path = str_arg(arguments, "path").unwrap_or_default();
            if operation.is_empty() || path.is_empty() {
                return EnvDiagOutcome::refused(
                    "lsp needs operation and path",
                    "a missing argument",
                );
            }
            let (text, err) = crate::lsp::run(
                config,
                &operation,
                &path,
                int_arg(arguments, "line").unwrap_or(1),
                int_arg(arguments, "column").unwrap_or(1),
            );
            EnvDiagOutcome::done(text, err, diag::EVENT_LSP, 1, name)
        }
        "app_plugins" => run_plugins(arguments, config, state),
        "doctor" => {
            let github = arguments
                .get("github")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let (text, err, n) = crate::doctor::run_doctor(config, api, github);
            EnvDiagOutcome::done(text, err, diag::EVENT_DOCTOR, n, name)
        }
        "env_status" => {
            let (text, n) = crate::env_status::run_env_status(config);
            EnvDiagOutcome::done(text, false, diag::EVENT_ENV_STATUS, n, name)
        }
        _ => EnvDiagOutcome::refused(
            format!("The tool {name} is not an environment tool, so this call was not run."),
            "an unknown tool name",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn on_config(root: std::path::PathBuf) -> EnvDiagConfig {
        let mut c = EnvDiagConfig::default();
        c.root = root;
        c.plugins_dir = c.root.join("plugins");
        c.catalog_dir = c.root.join("catalog");
        c.enabled.insert("app_plugins".to_string(), true);
        c
    }
    #[test]
    fn definitions_follow_defaults() {
        let names: Vec<String> = tool_definitions(&EnvDiagConfig::default())
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names.len(), 8);
        assert!(!names.contains(&"app_plugins".to_string()));
    }
    #[test]
    fn env_status_and_sync_run() {
        let dir = std::env::temp_dir().join(format!("envdiag-tools-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.rs"), "fn alpha() {}\n").unwrap();
        let c = on_config(dir.clone());
        let mut state = EnvDiagState::default();
        let out = run_tool("env_status", &json!({}), &c, &mut state);
        assert!(
            !out.is_error && out.text.contains("Code index:"),
            "{}",
            out.text
        );
        let out = run_tool("codegraph_sync", &json!({}), &c, &mut state);
        assert!(!out.is_error, "{}", out.text);
        let out = run_tool("app_plugins", &json!({"action": "list"}), &c, &mut state);
        assert!(
            !out.is_error && out.text.contains("No plugins"),
            "{}",
            out.text
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn plugins_toggle_off_refuses() {
        let c = EnvDiagConfig::default();
        let mut state = EnvDiagState::default();
        let out = run_tool("app_plugins", &json!({"action": "list"}), &c, &mut state);
        assert!(out.is_error && out.text.contains("turned off"));
    }
}

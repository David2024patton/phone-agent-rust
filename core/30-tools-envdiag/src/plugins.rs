//! The app_plugins store: plugin records in one JSON
//! file, a local catalog folder searched by words, and
//! inspect tokens held as prepared manifest files.
//! A plugin manifest is a plugin.json with name, version,
//! description, and contents lists (skills, instructions,
//! agents, servers, hooks, command_hooks,
//! language_servers, runtimes, settings, warnings).

use crate::config::EnvDiagConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginContents {
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub instructions: Vec<String>,
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default)]
    pub servers: Vec<String>,
    #[serde(default)]
    pub hooks: Vec<String>,
    #[serde(default)]
    pub command_hooks: Vec<String>,
    #[serde(default)]
    pub language_servers: Vec<String>,
    #[serde(default)]
    pub runtimes: Vec<String>,
    #[serde(default)]
    pub settings: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub scope: String,
    pub scope_label: String,
    pub origin: String,
    pub enabled: bool,
    pub auto_update: bool,
    pub contents: PluginContents,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct StoreFile {
    plugins: Vec<PluginRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub contents: PluginContents,
}

pub struct PluginStore {
    pub dir: PathBuf,
    pub catalog_dir: PathBuf,
}

impl PluginStore {
    pub fn new(cfg: &EnvDiagConfig) -> Self {
        Self {
            dir: cfg.plugins_dir.clone(),
            catalog_dir: cfg.catalog_dir.clone(),
        }
    }
    fn file(&self) -> PathBuf {
        self.dir.join("plugins.json")
    }
    fn prepared_dir(&self) -> PathBuf {
        self.dir.join("prepared")
    }

    pub fn list(&self) -> Vec<PluginRecord> {
        let Ok(text) = std::fs::read_to_string(self.file()) else {
            return Vec::new();
        };
        serde_json::from_str::<StoreFile>(&text)
            .map(|s| s.plugins)
            .unwrap_or_default()
    }
    fn save(&self, plugins: &[PluginRecord]) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let body = serde_json::to_string(&StoreFile {
            plugins: plugins.to_vec(),
        })
        .map_err(|e| e.to_string())?;
        std::fs::write(self.file(), body).map_err(|e| e.to_string())
    }
    pub fn find(&self, wanted: &str) -> Result<PluginRecord, String> {
        let all = self.list();
        if let Some(p) = all.iter().find(|p| p.id == wanted) {
            return Ok(p.clone());
        }
        let named: Vec<&PluginRecord> = all
            .iter()
            .filter(|p| p.name.eq_ignore_ascii_case(wanted))
            .collect();
        match named.len() {
            1 => Ok(named[0].clone()),
            0 => Err(format!(
                "No installed plugin is called \"{wanted}\". Use list."
            )),
            _ => Err(format!(
                "Several plugins are called \"{wanted}\". Use the id."
            )),
        }
    }
    fn set_flag(
        &self,
        id: &str,
        enabled: Option<bool>,
        auto: Option<bool>,
    ) -> Result<PluginRecord, String> {
        let mut all = self.list();
        let Some(p) = all.iter_mut().find(|p| p.id == id) else {
            return Err("plugin gone".into());
        };
        if let Some(v) = enabled {
            p.enabled = v;
        }
        if let Some(v) = auto {
            p.auto_update = v;
        }
        let out = p.clone();
        self.save(&all)?;
        Ok(out)
    }
    pub fn set_enabled(&self, id: &str, on: bool) -> Result<PluginRecord, String> {
        self.set_flag(id, Some(on), None)
    }
    pub fn set_auto_update(&self, id: &str, on: bool) -> Result<PluginRecord, String> {
        self.set_flag(id, None, Some(on))
    }
    pub fn uninstall(&self, id: &str) -> Result<PluginRecord, String> {
        let mut all = self.list();
        let Some(pos) = all.iter().position(|p| p.id == id) else {
            return Err("plugin gone".into());
        };
        let out = all.remove(pos);
        self.save(&all)?;
        Ok(out)
    }

    fn read_manifest(path: &std::path::Path) -> Result<(Manifest, String), String> {
        let file = if path.is_dir() {
            path.join("plugin.json")
        } else {
            path.to_path_buf()
        };
        let text = std::fs::read_to_string(&file).map_err(|_| {
            "That source does not name one plugin. Use search, or a folder or file holding a plugin.json manifest.".to_string()
        })?;
        let m: Manifest = serde_json::from_str(&text)
            .map_err(|e| format!("The plugin manifest could not be read: {e}"))?;
        if m.name.trim().is_empty() {
            return Err("The plugin manifest has no name.".into());
        }
        Ok((m, file.to_string_lossy().to_string()))
    }

    pub fn search(&self, query: &str) -> Vec<(String, Manifest)> {
        let mut out = Vec::new();
        let q = query.to_lowercase();
        let Ok(entries) = std::fs::read_dir(&self.catalog_dir) else {
            return out;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let candidate = if path.is_dir() {
                path.join("plugin.json")
            } else {
                path.clone()
            };
            if candidate.extension().map(|e| e != "json").unwrap_or(true) && !path.is_dir() {
                continue;
            }
            if let Ok((m, origin)) = Self::read_manifest(&candidate) {
                if q.is_empty()
                    || m.name.to_lowercase().contains(&q)
                    || m.description.to_lowercase().contains(&q)
                {
                    out.push((origin, m));
                }
            }
        }
        out
    }

    pub fn describe_manifest(m: &Manifest, origin: &str) -> String {
        let c = &m.contents;
        let mut lines = vec![format!("{} {}", m.name, m.version).trim().to_string()];
        if !m.description.is_empty() {
            lines.push(m.description.chars().take(300).collect());
        }
        lines.push(format!("Source: {origin}"));
        let groups: [(&str, &Vec<String>); 10] = [
            ("Skills", &c.skills),
            ("Instructions", &c.instructions),
            ("Agents", &c.agents),
            ("MCP servers (run programs)", &c.servers),
            ("Hooks", &c.hooks),
            ("Command hooks (run shell commands)", &c.command_hooks),
            ("Language servers", &c.language_servers),
            ("Runtimes it installs", &c.runtimes),
            ("Settings the user fills in", &c.settings),
            ("Warnings", &c.warnings),
        ];
        for (label, items) in groups {
            if !items.is_empty() {
                lines.push(format!(
                    "{label}: {}",
                    items
                        .iter()
                        .take(20)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        lines.join("\n")
    }

    /// Inspect: read a manifest from a source path (or a
    /// search result origin), hold it as a prepared file,
    /// and return (token, description).
    pub fn inspect(
        &self,
        source: &str,
        results: &BTreeMap<String, String>,
    ) -> Result<(String, String), String> {
        let origin = results
            .get(&source.to_lowercase())
            .cloned()
            .unwrap_or_else(|| source.to_string());
        let path = PathBuf::from(&origin);
        let (m, real_origin) = Self::read_manifest(&path)?;
        std::fs::create_dir_all(self.prepared_dir()).map_err(|e| e.to_string())?;
        // Token: a stable short hash of origin plus name.
        let mut hash: u64 = 1469598103934665603;
        for b in format!("{real_origin}|{}", m.name).bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(1099511628211);
        }
        let token = format!("p{hash:016x}");
        let mut prepared: Vec<PathBuf> = std::fs::read_dir(self.prepared_dir())
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        prepared.sort();
        while prepared.len() >= 4 {
            let old = prepared.remove(0);
            let _ = std::fs::remove_file(old);
        }
        let body = serde_json::json!({"manifest": m, "origin": real_origin});
        std::fs::write(
            self.prepared_dir().join(format!("{token}.json")),
            body.to_string(),
        )
        .map_err(|e| e.to_string())?;
        Ok((token, Self::describe_manifest(&m, &real_origin)))
    }

    pub fn install(
        &self,
        token: &str,
        project: bool,
        project_label: &str,
    ) -> Result<PluginRecord, String> {
        let file = self.prepared_dir().join(format!("{token}.json"));
        let text = std::fs::read_to_string(&file)
            .map_err(|_| "That token has expired. Inspect the plugin again.".to_string())?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let m: Manifest =
            serde_json::from_value(value["manifest"].clone()).map_err(|e| e.to_string())?;
        let origin = value["origin"].as_str().unwrap_or("").to_string();
        let _ = std::fs::remove_file(&file);
        let mut all = self.list();
        let id = m
            .name
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let replacing = all
            .iter()
            .position(|p| p.origin == origin && !origin.is_empty());
        let (scope, label) = if let Some(pos) = replacing {
            (all[pos].scope.clone(), all[pos].scope_label.clone())
        } else if project {
            ("project".to_string(), project_label.to_string())
        } else {
            ("global".to_string(), "Global".to_string())
        };
        let record = PluginRecord {
            id: id.clone(),
            name: m.name.clone(),
            version: if m.version.is_empty() {
                "0".into()
            } else {
                m.version.clone()
            },
            description: m.description.clone(),
            scope,
            scope_label: label,
            origin,
            enabled: true,
            auto_update: false,
            contents: m.contents.clone(),
        };
        if let Some(pos) = replacing {
            all[pos] = record.clone();
        } else {
            all.push(record.clone());
        }
        self.save(&all)?;
        Ok(record)
    }
}

/// Whether an app_plugins call can start new code, so it
/// asks in every mode (the original's sensitive rule).
pub fn sensitive(action: &str, value: Option<bool>) -> bool {
    match action {
        "install" | "enable" | "uninstall" => true,
        "auto_update" => value != Some(false),
        _ => false,
    }
}
pub fn changes(action: &str) -> bool {
    matches!(
        action,
        "install" | "enable" | "disable" | "auto_update" | "uninstall"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(tag: &str) -> (EnvDiagConfig, PluginStore) {
        let dir = std::env::temp_dir().join(format!("envdiag-pl-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut c = EnvDiagConfig::default();
        c.plugins_dir = dir.join("plugins");
        c.catalog_dir = dir.join("catalog");
        std::fs::create_dir_all(c.catalog_dir.join("demo")).unwrap();
        std::fs::write(c.catalog_dir.join("demo/plugin.json"),
            r#"{"name":"Demo Pack","version":"1.2","description":"A demo plugin","contents":{"skills":["demo-skill"],"servers":["demo-server"]}}"#).unwrap();
        (c.clone(), PluginStore::new(&c))
    }
    #[test]
    fn search_inspect_install_enable_uninstall() {
        let (c, store) = setup("main");
        let found = store.search("demo");
        assert_eq!(found.len(), 1);
        let results = BTreeMap::from([("r1".to_string(), found[0].0.clone())]);
        let (token, desc) = store.inspect("r1", &results).unwrap();
        assert!(
            desc.contains("Demo Pack") && desc.contains("demo-server"),
            "{desc}"
        );
        let rec = store.install(&token, false, "Project").unwrap();
        assert_eq!(rec.scope, "global");
        assert_eq!(store.list().len(), 1);
        let rec = store.set_enabled(&rec.id, false).unwrap();
        assert!(!rec.enabled);
        assert!(sensitive("enable", None) && !sensitive("auto_update", Some(false)));
        store.uninstall(&rec.id).unwrap();
        assert!(store.list().is_empty());
        let _ = std::fs::remove_dir_all(&c.root);
        let _ = std::fs::remove_dir_all(c.plugins_dir.parent().unwrap());
    }
}

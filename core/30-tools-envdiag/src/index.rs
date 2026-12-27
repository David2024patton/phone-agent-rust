//! The workspace code index: a scan of the workspace's
//! text files into symbols (declarations) and edges (one
//! symbol's file mentioning another symbol). Persisted
//! as JSON under the index folder so sync has a home.

use crate::config::EnvDiagConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub file: String,
    pub line: u32,
    pub signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub from_file: String,
    pub from_symbol: String,
    pub to_symbol: String,
    pub line: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeIndex {
    pub files: Vec<String>,
    pub symbols: Vec<Symbol>,
    pub edges: Vec<Edge>,
}

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "build",
    "node_modules",
    ".gradle",
    ".idea",
];
const TEXT_EXTS: &[&str] = &[
    "rs", "kt", "java", "py", "js", "ts", "tsx", "jsx", "go", "c", "h", "cpp", "cc", "cs", "rb",
    "php", "swift", "dart", "md", "toml", "json",
];

fn walk(dir: &Path, root: &Path, cfg: &EnvDiagConfig, out: &mut Vec<PathBuf>) {
    if out.len() >= cfg.max_files as usize {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut rows: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    rows.sort();
    for path in rows {
        if out.len() >= cfg.max_files as usize {
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if path.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) || name == cfg.index_dir_name {
                continue;
            }
            walk(&path, root, cfg, out);
        } else if path
            .extension()
            .map(|e| TEXT_EXTS.contains(&e.to_string_lossy().as_ref()))
            .unwrap_or(false)
        {
            let _ = root;
            out.push(path);
        }
    }
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .next()
            .map(|c| c.is_alphabetic() || c == '_')
            .unwrap_or(false)
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Declaration keywords per shape: (needle, kind). A line
/// containing the needle followed by an identifier (and
/// usually a parenthesis) names a symbol.
const DECL: &[(&str, &str)] = &[
    ("pub fn ", "function"),
    ("fn ", "function"),
    ("fun ", "function"),
    ("func ", "function"),
    ("def ", "function"),
    ("class ", "class"),
    ("struct ", "struct"),
    ("enum ", "enum"),
    ("interface ", "interface"),
    ("trait ", "trait"),
    ("impl ", "impl"),
    ("type ", "type"),
    ("object ", "object"),
];

pub fn extract_symbols(file: &str, text: &str) -> Vec<Symbol> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        for (needle, kind) in DECL {
            if let Some(pos) = trimmed.find(needle) {
                // Only treat line-start-ish declarations as symbols.
                if pos > 24 {
                    continue;
                }
                let rest = trimmed[pos + needle.len()..].trim_start();
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if is_ident(&name) && name.len() > 1 {
                    out.push(Symbol {
                        name,
                        kind: kind.to_string(),
                        file: file.to_string(),
                        line: (i + 1) as u32,
                        signature: trimmed.chars().take(160).collect(),
                    });
                }
                break;
            }
        }
    }
    out
}

pub fn build_index(cfg: &EnvDiagConfig) -> CodeIndex {
    let mut paths = Vec::new();
    if cfg.root.is_dir() {
        walk(&cfg.root, &cfg.root, cfg, &mut paths);
    }
    let mut index = CodeIndex::default();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for path in &paths {
        let name = rel(&cfg.root, path);
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if meta.len() > cfg.max_file_bytes {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        index.files.push(name.clone());
        index.symbols.extend(extract_symbols(&name, &text));
        texts.insert(name, text);
    }
    let names: Vec<String> = {
        let mut v: Vec<String> = index.symbols.iter().map(|s| s.name.clone()).collect();
        v.sort();
        v.dedup();
        v
    };
    // Attribute each mention to the symbol whose span
    // holds the line: a symbol spans from its own line
    // to the line before the next symbol in its file.
    let mut by_file: std::collections::BTreeMap<String, Vec<Symbol>> =
        std::collections::BTreeMap::new();
    for sym in &index.symbols {
        by_file
            .entry(sym.file.clone())
            .or_default()
            .push(sym.clone());
    }
    for spans in by_file.values_mut() {
        spans.sort_by_key(|s| s.line);
    }
    for (file, spans) in &by_file {
        let Some(text) = texts.get(file) else {
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            let lineno = (i + 1) as u32;
            let Some(owner) = spans.iter().rev().find(|s| s.line <= lineno) else {
                continue;
            };
            for name in &names {
                if name == &owner.name {
                    continue;
                }
                if contains_word(line, name) {
                    index.edges.push(Edge {
                        from_file: file.clone(),
                        from_symbol: owner.name.clone(),
                        to_symbol: name.clone(),
                        line: lineno,
                    });
                }
            }
        }
    }
    index.edges.sort_by(|a, b| {
        (&a.from_symbol, &a.to_symbol, a.line).cmp(&(&b.from_symbol, &b.to_symbol, b.line))
    });
    index.edges.dedup();
    index
}

pub fn contains_word(line: &str, word: &str) -> bool {
    if word.len() < 3 {
        return false;
    }
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|part| part == word)
}

pub fn save_index(cfg: &EnvDiagConfig, index: &CodeIndex) -> std::io::Result<()> {
    std::fs::create_dir_all(cfg.index_dir())?;
    std::fs::write(
        cfg.index_file(),
        serde_json::to_string(index).unwrap_or_default(),
    )
}

pub fn load_index(cfg: &EnvDiagConfig) -> Option<CodeIndex> {
    let text = std::fs::read_to_string(cfg.index_file()).ok()?;
    serde_json::from_str(&text).ok()
}

/// The index for a read: the saved one when it exists,
/// otherwise a fresh in-memory scan (never saved by a
/// read; sync is the call that saves).
pub fn index_for_read(cfg: &EnvDiagConfig) -> CodeIndex {
    load_index(cfg).unwrap_or_else(|| build_index(cfg))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg(root: PathBuf) -> EnvDiagConfig {
        let mut c = EnvDiagConfig::default();
        c.root = root;
        c
    }
    #[test]
    fn extracts_and_links_symbols() {
        let dir = std::env::temp_dir().join(format!("envdiag-idx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("a.rs"),
            "pub fn alpha() { beta(); }\nfn beta() {}\n",
        )
        .unwrap();
        std::fs::write(dir.join("b.rs"), "fn gamma() { alpha(); }\n").unwrap();
        let idx = build_index(&cfg(dir.clone()));
        assert_eq!(idx.files.len(), 2);
        assert!(idx.symbols.iter().any(|s| s.name == "alpha"));
        assert!(
            idx.edges
                .iter()
                .any(|e| e.from_symbol == "gamma" && e.to_symbol == "alpha"),
            "{:?}",
            idx.edges
        );
        let c = cfg(dir.clone());
        save_index(&c, &idx).unwrap();
        assert_eq!(load_index(&c).unwrap().symbols.len(), idx.symbols.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn skips_index_and_target_dirs() {
        let dir = std::env::temp_dir().join(format!("envdiag-skip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("target/x.rs"), "fn hidden() {}\n").unwrap();
        std::fs::write(dir.join("y.rs"), "fn shown() {}\n").unwrap();
        let idx = build_index(&cfg(dir.clone()));
        assert!(idx.symbols.iter().any(|s| s.name == "shown"));
        assert!(!idx.symbols.iter().any(|s| s.name == "hidden"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

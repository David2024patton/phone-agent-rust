//! The five CodeGraph tools over the workspace index.

use crate::config::EnvDiagConfig;
use crate::index::{index_for_read, CodeIndex, Symbol};
use std::collections::{BTreeSet, HashMap, VecDeque};

pub fn symbol_block(cfg: &EnvDiagConfig, idx: &CodeIndex, sym: &Symbol) -> String {
    let source = read_line(cfg, &sym.file, sym.line).unwrap_or_default();
    let mut callers: Vec<String> = idx
        .edges
        .iter()
        .filter(|e| e.to_symbol == sym.name)
        .map(|e| format!("{} ({})", e.from_symbol, e.from_file))
        .collect();
    callers.sort();
    callers.dedup();
    let mut callees: Vec<String> = idx
        .edges
        .iter()
        .filter(|e| e.from_symbol == sym.name)
        .map(|e| e.to_symbol.clone())
        .collect();
    callees.sort();
    callees.dedup();
    format!(
        "{} {} at {}:{}: {}\n  callers: {}\n  callees: {}",
        sym.kind,
        sym.name,
        sym.file,
        sym.line,
        source.trim(),
        if callers.is_empty() {
            "none".into()
        } else {
            callers.join(", ")
        },
        if callees.is_empty() {
            "none".into()
        } else {
            callees.join(", ")
        }
    )
}

fn read_line(cfg: &EnvDiagConfig, file: &str, line: u32) -> Option<String> {
    let text = std::fs::read_to_string(cfg.root.join(file)).ok()?;
    text.lines()
        .nth((line.saturating_sub(1)) as usize)
        .map(|s| s.to_string())
}

pub fn explore(cfg: &EnvDiagConfig, query: &str, max: u32) -> (String, usize) {
    let idx = index_for_read(cfg);
    if idx.symbols.is_empty() {
        return ("No code index yet for this workspace, and a scan found no symbols. Run codegraph_sync after adding source files.".to_string(), 0);
    }
    let words: Vec<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(|w| w.to_string())
        .collect();
    let mut hits: Vec<&Symbol> = idx
        .symbols
        .iter()
        .filter(|s| {
            words
                .iter()
                .any(|w| s.name.to_lowercase().contains(w) || s.file.to_lowercase().contains(w))
        })
        .collect();
    if hits.is_empty() {
        hits = idx.symbols.iter().take(max as usize).collect();
    }
    hits.truncate(max as usize);
    let n = hits.len();
    let body = hits
        .iter()
        .map(|s| symbol_block(cfg, &idx, s))
        .collect::<Vec<_>>()
        .join("\n");
    (
        format!(
            "CodeGraph explore \"{query}\" ({} symbols, {} files indexed):\n{}",
            n,
            idx.files.len(),
            body
        ),
        n,
    )
}

pub fn node(
    cfg: &EnvDiagConfig,
    name: Option<&str>,
    file: Option<&str>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> (String, bool) {
    let idx = index_for_read(cfg);
    if let Some(file) = file.filter(|f| name.is_none()) {
        let path = cfg.root.join(file);
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (format!("File not found in the workspace: {file}"), true);
        };
        let start = offset.unwrap_or(1).max(1);
        let take = limit.unwrap_or(200).clamp(1, 2000);
        let lines: Vec<String> = text
            .lines()
            .enumerate()
            .skip((start - 1) as usize)
            .take(take as usize)
            .map(|(i, l)| format!("{}: {}", i + 1, l))
            .collect();
        let mut deps: Vec<String> = idx
            .edges
            .iter()
            .filter(|e| e.from_file != file && e.to_symbol != "")
            .filter(|e| {
                idx.symbols
                    .iter()
                    .any(|s| s.file == file && s.name == e.to_symbol)
            })
            .map(|e| e.from_file.clone())
            .collect();
        deps.sort();
        deps.dedup();
        return (
            format!(
                "{file} (lines from {start}):\n{}\ndependents: {}",
                lines.join("\n"),
                if deps.is_empty() {
                    "none".into()
                } else {
                    deps.join(", ")
                }
            ),
            false,
        );
    }
    let Some(name) = name else {
        return ("codegraph_node needs name or file".to_string(), true);
    };
    let Some(sym) = idx.symbols.iter().find(|s| s.name == name) else {
        return (format!("No indexed symbol is called \"{name}\". Run codegraph_sync, or use codegraph_explore."), true);
    };
    (symbol_block(cfg, &idx, &sym.clone()), false)
}

/// Symbols that depend on `start`, walking reverse edges
/// up to `depth`. Returns (name, distance) rows.
pub fn impact_set(idx: &CodeIndex, start: &str, depth: u32) -> Vec<(String, u32)> {
    let mut seen: HashMap<String, u32> = HashMap::new();
    let mut queue: VecDeque<(String, u32)> = VecDeque::new();
    queue.push_back((start.to_string(), 0));
    while let Some((cur, d)) = queue.pop_front() {
        if d >= depth {
            continue;
        }
        for e in idx.edges.iter().filter(|e| e.to_symbol == cur) {
            let nd = d + 1;
            if seen
                .get(&e.from_symbol)
                .map(|old| *old <= nd)
                .unwrap_or(false)
            {
                continue;
            }
            seen.insert(e.from_symbol.clone(), nd);
            queue.push_back((e.from_symbol.clone(), nd));
        }
    }
    let mut rows: Vec<(String, u32)> = seen.into_iter().collect();
    rows.sort();
    rows
}

pub fn impact(cfg: &EnvDiagConfig, symbol: &str, depth: u32) -> (String, usize) {
    let idx = index_for_read(cfg);
    let depth = depth.clamp(1, cfg.max_depth);
    if !idx.symbols.iter().any(|s| s.name == symbol) {
        return (format!("No indexed symbol is called \"{symbol}\"."), 0);
    }
    let rows = impact_set(&idx, symbol, depth);
    let n = rows.len();
    let body = rows
        .iter()
        .map(|(name, d)| format!("- {name} (distance {d})"))
        .collect::<Vec<_>>()
        .join("\n");
    (
        format!(
            "Impact of changing {symbol} (depth {depth}): {} dependent symbols.\n{}",
            n, body
        ),
        n,
    )
}

pub fn affected(cfg: &EnvDiagConfig, files: &[String], depth: u32) -> (String, usize) {
    let idx = index_for_read(cfg);
    let depth = depth.clamp(1, cfg.max_depth);
    let mut reached: BTreeSet<String> = BTreeSet::new();
    for file in files {
        for sym in idx.symbols.iter().filter(|s| &s.file == file) {
            for (name, _) in impact_set(&idx, &sym.name, depth) {
                reached.insert(name);
            }
            reached.insert(sym.name.clone());
        }
    }
    let mut tests: Vec<String> = idx
        .symbols
        .iter()
        .filter(|s| {
            reached.contains(&s.name) && (s.file.contains("test") || s.file.contains("Test"))
        })
        .map(|s| format!("{} ({})", s.name, s.file))
        .collect();
    tests.sort();
    tests.dedup();
    let n = tests.len();
    (
        format!(
            "Tests affected by {} (depth {depth}): {}\n{}",
            files.join(", "),
            n,
            if tests.is_empty() {
                "none found in the index".to_string()
            } else {
                tests
                    .iter()
                    .map(|t| format!("- {t}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        ),
        n,
    )
}

pub fn sync(cfg: &EnvDiagConfig) -> (String, usize, bool) {
    let idx = crate::index::build_index(cfg);
    let (files, symbols, edges) = (idx.files.len(), idx.symbols.len(), idx.edges.len());
    match crate::index::save_index(cfg, &idx) {
        Ok(()) => (format!("CodeGraph index synced: {files} files, {symbols} symbols, {edges} edges, saved under {}.", cfg.index_dir_name), symbols, false),
        Err(e) => (format!("CodeGraph index scanned ({files} files, {symbols} symbols) but could not be saved: {e}"), symbols, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(tag: &str) -> EnvDiagConfig {
        let dir = std::env::temp_dir().join(format!("envdiag-cg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("a.rs"),
            "pub fn alpha() { beta(); }\nfn beta() {}\n",
        )
        .unwrap();
        std::fs::write(dir.join("a_test.rs"), "fn test_alpha() { alpha(); }\n").unwrap();
        let mut c = EnvDiagConfig::default();
        c.root = dir;
        c
    }
    #[test]
    fn explore_impact_affected_sync() {
        let c = setup("main");
        let (text, _n, err) = sync(&c);
        assert!(!err);
        assert!(text.contains("symbols"), "{text}");
        let (text, n) = explore(&c, "alpha", 25);
        assert!(n >= 1 && text.contains("alpha"), "{text}");
        let (text, _) = impact(&c, "alpha", 2);
        assert!(text.contains("test_alpha"), "{text}");
        let (text, n) = affected(&c, &["a.rs".to_string()], 5);
        assert!(n >= 1 && text.contains("test_alpha"), "{text}");
        let (text, err) = node(&c, Some("beta"), None, None, None);
        assert!(!err && text.contains("beta"), "{text}");
        let _ = std::fs::remove_dir_all(&c.root);
    }
}

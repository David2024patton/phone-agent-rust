//! The `ast_taint` primitive (spec section 7, engine v2,
//! TODO T-I.14): intra-file taint flow over a real parse
//! tree. Each snapshot file is parsed with tree-sitter;
//! the walk tracks untrusted input from the rule's source
//! patterns to its sink patterns through assignments and
//! call arguments, inside one file only. No cross-file
//! claim is made or implied: a value that leaves the file
//! leaves the analysis.
//!
//! Why AST and not regex: a sink written inside a comment
//! or a string literal is not a call node and never fires,
//! and a source flowing through three assignments still
//! reaches the sink with its origin named. The finding is
//! reported at the sink, and its message names the source
//! (the matched source text and its line), so the evidence
//! carries both endpoints of the flow.
//!
//! Rule spec shape:
//!
//! ```json
//! {
//!   "file_globs": ["**/*.go"],
//!   "exclude_globs": [],
//!   "message": "untrusted input reaches a dangerous sink",
//!   "max_nodes_per_file": 200000,
//!   "languages": {
//!     "go": {
//!       "sources": ["FormValue", "Getenv"],
//!       "sinks": ["^(db|tx)\\.(Query|Exec)$", "^exec\\.Command$"],
//!       "sanitizers": ["EscapeString", "Quote"]
//!     }
//!   }
//! }
//! ```
//!
//! As a shorthand, top level `sources`, `sinks` and
//! `sanitizers` lists apply to every language the rule
//! selects by file. Patterns are regexes matched against
//! the function text of a call (for `db.Query(q)` the
//! function text is `db.Query`) or against the text of a
//! member, selector, subscript or identifier node (for
//! sources such as `req.query.name` that are read, not
//! called). A call whose function matches a sanitizer
//! pattern breaks the flow for the value it returns and
//! for any tainted value wrapped inside it.
//!
//! Flow model, deliberately small and deterministic:
//! nodes are visited once, in document order, under a
//! hard node budget (rule `max_nodes_per_file`, else the
//! engine config's max_ast_nodes_per_file). A file that
//! exceeds the budget refuses the rule with the budget
//! named instead of running long. The taint set is file
//! scoped and resets at each function boundary, so one
//! handler's input cannot taint another handler's sink.
//! Assignments propagate taint from right side to left
//! side identifiers; a clean reassignment clears them.
//! A sink fires when any of its call arguments carries
//! taint outside a sanitizer call.
//!
//! Languages: the registry in this module is the honest
//! list of what is built. A rule naming a language with
//! no grammar wired here (for example sql, whose grammar
//! generation and statement model do not fit this
//! primitive's call and assignment contract) is refused
//! with that named, never silently skipped.

use std::collections::BTreeMap;

use regex::Regex;
use serde::Deserialize;
use tree_sitter::{Language, Node, Parser};

use crate::glob::file_selected;
use crate::types::{EngineFinding, Refusal, ResolvedConfig, Rule, Snapshot};

use super::{caps, compile_regex, finding, line_of};

#[derive(Debug, Deserialize)]
struct TaintSpec {
    #[serde(default)]
    file_globs: Vec<String>,
    #[serde(default)]
    exclude_globs: Vec<String>,
    #[serde(default)]
    message: String,
    #[serde(default)]
    max_nodes_per_file: Option<usize>,
    #[serde(default)]
    languages: BTreeMap<String, LangPatterns>,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    sinks: Vec<String>,
    #[serde(default)]
    sanitizers: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
struct LangPatterns {
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    sinks: Vec<String>,
    #[serde(default)]
    sanitizers: Vec<String>,
}

struct CompiledLang {
    sources: Vec<Regex>,
    sinks: Vec<Regex>,
    sanitizers: Vec<Regex>,
}

/// The languages this build can parse, by canonical id.
/// This is the complete list: anything else a rule names
/// is refused by name in eval.
fn grammar(language: &str, path: &str) -> Option<Language> {
    match language {
        "go" => Some(tree_sitter_go::LANGUAGE.into()),
        "javascript" => Some(tree_sitter_javascript::LANGUAGE.into()),
        "python" => Some(tree_sitter_python::LANGUAGE.into()),
        "rust" => Some(tree_sitter_rust::LANGUAGE.into()),
        "typescript" => {
            if path.ends_with(".tsx") {
                Some(tree_sitter_typescript::LANGUAGE_TSX.into())
            } else {
                Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
            }
        }
        _ => None,
    }
}

/// Canonical language id for a snapshot file, from its
/// recorded language when present, else its extension.
fn file_language(path: &str, recorded: &str) -> Option<&'static str> {
    let rec = recorded.trim().to_ascii_lowercase();
    match rec.as_str() {
        "go" | "golang" => return Some("go"),
        "javascript" | "js" | "jsx" => return Some("javascript"),
        "typescript" | "ts" | "tsx" => return Some("typescript"),
        "python" | "py" => return Some("python"),
        "rust" | "rs" => return Some("rust"),
        "sql" => return Some("sql"),
        _ => {}
    }
    let ext = path.rsplit('.').next().unwrap_or("");
    match ext.to_ascii_lowercase().as_str() {
        "go" => Some("go"),
        "js" | "jsx" | "mjs" | "cjs" => Some("javascript"),
        "ts" | "tsx" => Some("typescript"),
        "py" => Some("python"),
        "rs" => Some("rust"),
        "sql" => Some("sql"),
        _ => None,
    }
}

fn compile_all(
    rule: &Rule,
    pats: &[String],
    what: &str,
    cfg: &ResolvedConfig,
    refusals: &mut Vec<Refusal>,
) -> Option<Vec<Regex>> {
    let mut out = Vec::new();
    for pat in pats {
        match compile_regex(pat, cfg) {
            Ok(re) => out.push(re),
            Err(e) => {
                refusals.push(Refusal {
                    rule_id: rule.id.clone(),
                    primitive: rule.primitive.clone(),
                    reason: format!("ast_taint {what} pattern: {e}"),
                });
                return None;
            }
        }
    }
    Some(out)
}

/// Where a tainted value entered the file.
#[derive(Debug, Clone)]
struct SourceInfo {
    text: String,
    line: usize,
}

pub fn eval(
    rule: &Rule,
    snap: &Snapshot,
    cfg: &ResolvedConfig,
    findings: &mut Vec<EngineFinding>,
    refusals: &mut Vec<Refusal>,
) {
    let spec: TaintSpec = match serde_json::from_value(rule.spec.clone()) {
        Ok(s) => s,
        Err(e) => {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("invalid ast_taint spec: {e}"),
            });
            return;
        }
    };
    // Resolve the per language pattern sets. The flat
    // shorthand fills any language the rule does not name
    // explicitly.
    let mut langs: BTreeMap<String, LangPatterns> = spec.languages.clone();
    let flat_given = !(spec.sources.is_empty() && spec.sinks.is_empty());
    if flat_given {
        for id in ["go", "javascript", "typescript", "python", "rust", "sql"] {
            langs.entry(id.to_string()).or_insert_with(|| LangPatterns {
                sources: spec.sources.clone(),
                sinks: spec.sinks.clone(),
                sanitizers: spec.sanitizers.clone(),
            });
        }
    }
    if langs.is_empty()
        || langs
            .values()
            .all(|l| l.sinks.is_empty() || l.sources.is_empty())
    {
        refusals.push(Refusal {
            rule_id: rule.id.clone(),
            primitive: rule.primitive.clone(),
            reason: "ast_taint spec declares no language with both sources and sinks".to_string(),
        });
        return;
    }
    let mut compiled: BTreeMap<String, CompiledLang> = BTreeMap::new();
    for (id, lp) in &langs {
        if lp.sources.is_empty() || lp.sinks.is_empty() {
            continue;
        }
        let Some(sources) = compile_all(rule, &lp.sources, "source", cfg, refusals) else {
            return;
        };
        let Some(sinks) = compile_all(rule, &lp.sinks, "sink", cfg, refusals) else {
            return;
        };
        let Some(sanitizers) = compile_all(rule, &lp.sanitizers, "sanitizer", cfg, refusals) else {
            return;
        };
        compiled.insert(
            id.clone(),
            CompiledLang {
                sources,
                sinks,
                sanitizers,
            },
        );
    }

    let node_budget = spec
        .max_nodes_per_file
        .unwrap_or(cfg.max_ast_nodes_per_file);
    let (per_file_cap, total_cap) = caps(rule, cfg);
    let mut total = 0usize;

    for file in &snap.files {
        if total >= total_cap {
            break;
        }
        if !file_selected(&spec.file_globs, &spec.exclude_globs, &file.path) {
            continue;
        }
        let Some(lang_id) = file_language(&file.path, &file.language) else {
            continue;
        };
        let Some(lang_rules) = compiled.get(lang_id) else {
            continue;
        };
        let Some(language) = grammar(lang_id, &file.path) else {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!(
                    "ast_taint: language {lang_id} is not built in this engine build (file {})",
                    file.path
                ),
            });
            return;
        };
        let mut parser = Parser::new();
        if parser.set_language(&language).is_err() {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("ast_taint: tree-sitter grammar for {lang_id} failed to load"),
            });
            return;
        }
        let Some(tree) = parser.parse(&file.content, None) else {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!("ast_taint: could not parse {} as {lang_id}", file.path),
            });
            return;
        };
        // Collect the tree once, in document order, under
        // the node budget. The budget counts every node
        // visited, named and anonymous alike.
        let mut nodes: Vec<Node> = Vec::new();
        let mut stack: Vec<Node> = vec![tree.root_node()];
        let mut over_budget = false;
        while let Some(node) = stack.pop() {
            nodes.push(node);
            if nodes.len() > node_budget {
                over_budget = true;
                break;
            }
            let mut cursor = node.walk();
            let children: Vec<Node> = node.children(&mut cursor).collect();
            for child in children.into_iter().rev() {
                stack.push(child);
            }
        }
        if over_budget {
            refusals.push(Refusal {
                rule_id: rule.id.clone(),
                primitive: rule.primitive.clone(),
                reason: format!(
                    "ast_taint: node budget exceeded for {} (budget {} nodes per file)",
                    file.path, node_budget
                ),
            });
            return;
        }

        let src: &[u8] = file.content.as_bytes();
        let mut tainted: BTreeMap<String, SourceInfo> = BTreeMap::new();
        let mut in_file = 0usize;

        for node in &nodes {
            if in_file >= per_file_cap || total >= total_cap {
                break;
            }
            let kind = node.kind();
            if is_function_boundary(kind) {
                tainted.clear();
                continue;
            }
            if let Some((lhs, rhs)) = assignment_parts(*node) {
                let keys = lhs_keys(lhs, src);
                if keys.is_empty() {
                    continue;
                }
                match find_taint(rhs, src, lang_rules, &tainted) {
                    Some(info) => {
                        for key in keys {
                            tainted.insert(key, info.clone());
                        }
                    }
                    None => {
                        for key in keys {
                            tainted.remove(&key);
                        }
                    }
                }
                continue;
            }
            if is_call(kind) {
                let Some(fn_text) = function_text(*node, src) else {
                    continue;
                };
                if matches_any(&lang_rules.sanitizers, &fn_text) {
                    continue;
                }
                if !matches_any(&lang_rules.sinks, &fn_text) {
                    continue;
                }
                let Some(args) = node.child_by_field_name("arguments") else {
                    continue;
                };
                let mut cursor = args.walk();
                for arg in args.named_children(&mut cursor) {
                    if let Some(info) = find_taint(arg, src, lang_rules, &tainted) {
                        let (line, quote) = line_of(&file.content, node.start_byte());
                        let base = if spec.message.is_empty() {
                            "untrusted input reaches a sink without sanitization"
                        } else {
                            spec.message.as_str()
                        };
                        let message = format!(
                            "{base}: taint source '{}' at line {} reaches sink '{}'",
                            info.text, info.line, fn_text
                        );
                        findings.push(finding(rule, &file.path, line, quote, &message));
                        in_file += 1;
                        total += 1;
                        break;
                    }
                }
            }
        }
    }
}

fn matches_any(res: &[Regex], text: &str) -> bool {
    res.iter().any(|re| re.is_match(text))
}

fn node_text(node: Node, src: &[u8]) -> String {
    node.utf8_text(src).unwrap_or("").trim().to_string()
}

fn capped_text(node: Node, src: &[u8]) -> String {
    node_text(node, src).chars().take(120).collect()
}

/// Function boundaries reset the taint set: the flow
/// model is one function's local flow, applied per
/// function in the file.
fn is_function_boundary(kind: &str) -> bool {
    matches!(
        kind,
        "function_declaration"
            | "method_declaration"
            | "method_definition"
            | "function_definition"
            | "function_item"
            | "func_literal"
            | "arrow_function"
            | "lambda"
    )
}

fn is_call(kind: &str) -> bool {
    kind == "call" || kind == "call_expression"
}

/// The callable's text: the `function` field when the
/// grammar provides one (Go, JS, TS, Python, Rust all
/// do), else the text before the argument list.
fn function_text(node: Node, src: &[u8]) -> Option<String> {
    if let Some(f) = node.child_by_field_name("function") {
        return Some(node_text(f, src));
    }
    let text = node_text(node, src);
    text.split('(').next().map(|s| s.trim().to_string())
}

/// Assignment shapes across the wired grammars, read
/// through their field names: Go short_var_declaration
/// and assignment_statement (left, right), JS and TS
/// variable_declarator (name, value) and
/// assignment_expression (left, right), Python
/// assignment (left, right), Rust let_declaration
/// (pattern, value) and assignment_expression.
fn assignment_parts(node: Node) -> Option<(Node, Node)> {
    match node.kind() {
        "short_var_declaration"
        | "assignment_statement"
        | "assignment"
        | "assignment_expression"
        | "augmented_assignment_expression" => {
            let lhs = node.child_by_field_name("left")?;
            let rhs = node.child_by_field_name("right")?;
            Some((lhs, rhs))
        }
        "variable_declarator" => {
            let lhs = node.child_by_field_name("name")?;
            let rhs = node.child_by_field_name("value")?;
            Some((lhs, rhs))
        }
        "let_declaration" => {
            let lhs = node.child_by_field_name("pattern")?;
            let rhs = node.child_by_field_name("value")?;
            Some((lhs, rhs))
        }
        _ => None,
    }
}

/// Taint keys for an assignment's left side: every
/// identifier leaf under it. A destructuring or tuple
/// assignment taints each name it binds.
fn lhs_keys(lhs: Node, src: &[u8]) -> Vec<String> {
    let mut keys = Vec::new();
    let mut stack = vec![lhs];
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" {
            keys.push(node_text(node, src));
            continue;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            stack.push(child);
        }
    }
    keys
}

/// Find the first taint carried by an expression, in
/// document order, skipping sanitizer call subtrees and
/// string and comment subtrees (their text is data, not
/// code, which is the false positive class this
/// primitive exists to eliminate).
fn find_taint(
    expr: Node,
    src: &[u8],
    lang: &CompiledLang,
    tainted: &BTreeMap<String, SourceInfo>,
) -> Option<SourceInfo> {
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if kind.contains("comment") {
            continue;
        }
        // String literals are not skipped: their text is
        // never matched (only call, member and identifier
        // nodes are), while template and f-string
        // interpolations inside them are real code whose
        // identifiers carry taint.
        if is_call(kind) {
            if let Some(fn_text) = function_text(node, src) {
                if matches_any(&lang.sanitizers, &fn_text) {
                    continue; // a sanitizer call breaks the flow
                }
                if matches_any(&lang.sources, &fn_text) {
                    return Some(SourceInfo {
                        text: capped_text(node, src),
                        line: node.start_position().row + 1,
                    });
                }
            }
        }
        if matches!(
            kind,
            "selector_expression"
                | "field_expression"
                | "attribute"
                | "member_expression"
                | "subscript"
                | "subscript_expression"
                | "index_expression"
        ) {
            let text = node_text(node, src);
            if matches_any(&lang.sources, &text) {
                return Some(SourceInfo {
                    text: capped_text(node, src),
                    line: node.start_position().row + 1,
                });
            }
        }
        if kind == "identifier" {
            let text = node_text(node, src);
            if let Some(info) = tainted.get(&text) {
                return Some(info.clone());
            }
            if matches_any(&lang.sources, &text) {
                return Some(SourceInfo {
                    text: capped_text(node, src),
                    line: node.start_position().row + 1,
                });
            }
            continue;
        }
        // Push children reversed so the walk stays in
        // document order.
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    None
}

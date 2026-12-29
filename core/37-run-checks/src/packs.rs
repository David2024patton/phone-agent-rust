//! The pack registry.
//!
//! A pack is a named bundle of rules. Pack metadata (id,
//! display name, blurb, and whether the pack is on by
//! default) lives here in code; the rule records live in
//! one JSON file per pack under `packs/`, bundled into
//! the crate with `include_str!`, the same bundled data
//! pattern core/13-skills uses for its playbooks. Each
//! JSON file is shaped
//! `{ "id": ..., "name": ..., "blurb": ..., "rules": [ Rule records ] }`
//! and its id, name, and blurb must match the metadata
//! here; the crate tests pin that.
//!
//! Pack order in [`PACKS`] is the display order: general
//! hygiene first, then the language packs, then the
//! surface packs. The headers pack defaults off because
//! its rules read an HTTP capture a phone snapshot never
//! carries, so they evaluate to nothing on device today;
//! it ships for parity with the engine. Every other pack
//! defaults on.

use serde::Deserialize;

use crate::types::Rule;

/// One pack's metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackMeta {
    /// Stable pack id; also the JSON file's stem and the
    /// value stored in the user's disabled packs setting.
    pub id: &'static str,
    /// Display name for the checks screen.
    pub name: &'static str,
    /// One line description for the checks screen.
    pub blurb: &'static str,
    /// Factory metadata: whether the pack is on in the
    /// shipped factory state. This is not the enablement
    /// rule: the settings default for
    /// `checks_disabled_packs` (which ships holding
    /// "headers") is what keeps headers off on a fresh
    /// install, and [`enabled_pack_ids`] honors only the
    /// disabled list it is handed.
    pub default_enabled: bool,
}

/// All packs, in display order.
pub const PACKS: &[PackMeta] = &[
    PackMeta {
        id: "hygiene",
        name: "Code hygiene",
        blurb: "General checks that apply across languages and surfaces: exposed credentials, prompt injection payloads, container and infrastructure shapes, and supply chain pins.",
        default_enabled: true,
    },
    PackMeta {
        id: "rust",
        name: "Rust",
        blurb: "Rust specific pattern checks: unsafe shortcuts, swallowed errors, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "go",
        name: "Go",
        blurb: "Go specific pattern checks: swallowed errors, disabled TLS verification, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "python",
        name: "Python",
        blurb: "Python specific pattern checks: unsafe deserialization, shell injection shapes, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "javascript",
        name: "JavaScript",
        blurb: "JavaScript specific pattern checks: dynamic code evaluation, disabled TLS verification, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "typescript",
        name: "TypeScript",
        blurb: "TypeScript specific pattern checks: dynamic code evaluation, loose typing escapes, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "react",
        name: "React",
        blurb: "React specific pattern checks for JSX and TSX files: raw HTML injection points, javascript: URLs, index keys, and deprecated lifecycle methods.",
        default_enabled: true,
    },
    PackMeta {
        id: "html",
        name: "HTML",
        blurb: "HTML document checks: accessibility basics, cleartext form and resource URLs, and unsafe inline script shapes.",
        default_enabled: true,
    },
    PackMeta {
        id: "php",
        name: "PHP",
        blurb: "PHP specific pattern checks: request input reaching includes, shells, and unserialize, string built SQL, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "c",
        name: "C",
        blurb: "C specific pattern checks: unbounded string functions, unsafe temporary file names, scanf without a field width, and format string shapes.",
        default_enabled: true,
    },
    PackMeta {
        id: "java",
        name: "Java",
        blurb: "Java specific pattern checks: swallowed errors, string built SQL, trust-all certificate managers, weak crypto, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "cpp",
        name: "C++",
        blurb: "C++ specific pattern checks: unbounded string functions, empty catch blocks, scanf without a field width, and format string shapes.",
        default_enabled: true,
    },
    PackMeta {
        id: "csharp",
        name: "C#",
        blurb: "C# specific pattern checks: string built SQL, disabled certificate validation, BinaryFormatter, weak crypto, and debug output left behind.",
        default_enabled: true,
    },
    PackMeta {
        id: "sql",
        name: "SQL",
        blurb: "SQL script checks: writes without a WHERE clause, destructive statements, wildcard grants, and literal passwords.",
        default_enabled: true,
    },
    PackMeta {
        id: "web",
        name: "Web pages",
        blurb: "Checks for HTML pages and the scripts they carry: image alt text, fragment routes, inline handlers, payment page scripts, and WebRTC exfiltration surfaces.",
        default_enabled: true,
    },
    PackMeta {
        id: "ci",
        name: "CI workflows",
        blurb: "Checks for GitHub Actions workflow files: expression injection, action pinning, unsafe pull request targets, and token permissions.",
        default_enabled: true,
    },
    PackMeta {
        id: "headers",
        name: "HTTP headers",
        blurb: "Checks over a captured HTTP response header set. A phone run carries no header capture today, so this pack evaluates to nothing on device and ships for parity with the engine.",
        default_enabled: false,
    },
];

/// The bundled JSON body of one pack file.
#[derive(Debug, Deserialize)]
struct PackFile {
    #[allow(dead_code)]
    id: String,
    #[allow(dead_code)]
    name: String,
    #[allow(dead_code)]
    blurb: String,
    #[serde(default)]
    rules: Vec<Rule>,
}

/// The raw JSON text of a pack file, or `None` for an
/// unknown pack id.
fn pack_json(pack_id: &str) -> Option<&'static str> {
    Some(match pack_id {
        "hygiene" => include_str!("../packs/hygiene.json"),
        "rust" => include_str!("../packs/rust.json"),
        "go" => include_str!("../packs/go.json"),
        "python" => include_str!("../packs/python.json"),
        "javascript" => include_str!("../packs/javascript.json"),
        "typescript" => include_str!("../packs/typescript.json"),
        "react" => include_str!("../packs/react.json"),
        "html" => include_str!("../packs/html.json"),
        "php" => include_str!("../packs/php.json"),
        "c" => include_str!("../packs/c.json"),
        "java" => include_str!("../packs/java.json"),
        "cpp" => include_str!("../packs/cpp.json"),
        "csharp" => include_str!("../packs/csharp.json"),
        "sql" => include_str!("../packs/sql.json"),
        "web" => include_str!("../packs/web.json"),
        "ci" => include_str!("../packs/ci.json"),
        "headers" => include_str!("../packs/headers.json"),
        _ => return None,
    })
}

/// Metadata for every pack, in display order.
pub fn all_packs() -> Vec<PackMeta> {
    PACKS.to_vec()
}

/// Metadata for one pack id, or `None` when unknown.
pub fn pack_meta(pack_id: &str) -> Option<PackMeta> {
    PACKS.iter().find(|p| p.id == pack_id).copied()
}

/// The parsed header of a bundled pack file (id, name,
/// blurb), for consistency checks against the metadata.
/// The rule records are read through [`pack_rules`].
pub fn pack_file_header(pack_id: &str) -> Option<(String, String, String)> {
    let parsed: serde_json::Value = serde_json::from_str(pack_json(pack_id)?).ok()?;
    Some((
        parsed.get("id")?.as_str()?.to_string(),
        parsed.get("name")?.as_str()?.to_string(),
        parsed.get("blurb")?.as_str()?.to_string(),
    ))
}

/// The rules of one pack, parsed from its bundled JSON
/// file. An unknown pack id, or a file that does not
/// parse, yields an empty list; the crate tests pin that
/// every bundled file parses, so an empty list in
/// production means the pack id was wrong, and callers
/// surface that through their own diagnostics.
pub fn pack_rules(pack_id: &str) -> Vec<Rule> {
    let Some(raw) = pack_json(pack_id) else {
        return Vec::new();
    };
    serde_json::from_str::<PackFile>(raw)
        .map(|f| f.rules)
        .unwrap_or_default()
}

/// The pack ids a run should use: every pack not in
/// `disabled` (the user's turned off list, the settings
/// `checks_disabled_packs`), in registry order. Unknown
/// ids in `disabled` are ignored. Enablement has one
/// source of truth, this list: a pack that defaults off
/// in its factory metadata, like headers, runs as soon
/// as its id leaves the disabled list.
pub fn enabled_pack_ids(disabled: &[String]) -> Vec<String> {
    PACKS
        .iter()
        .filter(|p| !disabled.iter().any(|d| d == p.id))
        .map(|p| p.id.to_string())
        .collect()
}

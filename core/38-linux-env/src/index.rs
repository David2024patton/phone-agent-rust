//! The Debian Packages index the Termux repository
//! serves, parsed in our own code: the port of the
//! original's PackageIndex and PkgMeta.
//!
//! The index is the trust root of the whole
//! environment: it carries every package file's
//! SHA-256, which is why it is only ever read from
//! Termux's own hosts (see mirrors.rs). Its Filename
//! field is still treated as untrusted input wherever
//! it is used (download.rs validates it before it
//! becomes a URL or a path).

use std::collections::HashMap;

/// One package's index entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PkgMeta {
    /// The package name.
    pub name: String,
    /// The version string, as the index spells it.
    pub version: String,
    /// The dependency names, in the order the index
    /// lists them: version constraints stripped and
    /// alternation resolved to the first alternative,
    /// exactly the original's parse.
    pub depends: Vec<String>,
    /// The pool path of the .deb, relative to a
    /// repository base URL.
    pub filename: String,
    /// The .deb size in bytes.
    pub size: u64,
    /// The .deb SHA-256, hex.
    pub sha256: String,
    /// The first line of the package description.
    pub description: String,
    /// The installed size in KB, as the index lists
    /// it (the Installed-Size field is in KB).
    pub installed_size_kb: u64,
}

/// The parsed index: package name to entry.
pub type PackageIndex = HashMap<String, PkgMeta>;

/// Parse the index text into the package map. Blocks
/// are separated by blank lines; a line starting with
/// a space continues the previous field. Blocks with
/// no Package or no Filename are skipped, as in the
/// original.
pub fn parse_index(text: &str) -> PackageIndex {
    let normalized = text.replace("\r\n", "\n");
    let mut out: PackageIndex = HashMap::new();
    for block in normalized.split("\n\n") {
        let mut fields: HashMap<String, String> = HashMap::new();
        let mut current: Option<String> = None;
        for line in block.lines() {
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix(' ') {
                if let Some(key) = &current {
                    let entry = fields.entry(key.clone()).or_default();
                    entry.push('\n');
                    entry.push_str(rest.trim());
                }
                continue;
            }
            if let Some(colon) = line.find(':') {
                if colon == 0 {
                    continue;
                }
                let key = line[..colon].to_owned();
                fields.insert(key.clone(), line[colon + 1..].trim().to_owned());
                current = Some(key);
            }
        }
        let Some(name) = fields.get("Package") else {
            continue;
        };
        let Some(filename) = fields.get("Filename") else {
            continue;
        };
        let depends = fields
            .get("Depends")
            .map(|raw| parse_depends(raw))
            .unwrap_or_default();
        let description = fields
            .get("Description")
            .map(|raw| raw.lines().next().unwrap_or("").trim().to_owned())
            .unwrap_or_default();
        out.insert(
            name.clone(),
            PkgMeta {
                name: name.clone(),
                version: fields.get("Version").cloned().unwrap_or_default(),
                depends,
                filename: filename.clone(),
                size: fields.get("Size").and_then(|v| v.parse().ok()).unwrap_or(0),
                sha256: fields.get("SHA256").cloned().unwrap_or_default(),
                description,
                installed_size_kb: fields
                    .get("Installed-Size")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
            },
        );
    }
    out
}

/// The original's Depends parse: split on commas,
/// strip the version constraint in parentheses, and
/// take the first of any alternation.
fn parse_depends(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|part| {
            part.split('(')
                .next()
                .unwrap_or("")
                .trim()
                .split('|')
                .next()
                .unwrap_or("")
                .trim()
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Search the index by name and description, the
/// original's ranking: an exact name match first,
/// then a name prefix, then a name substring, then a
/// description-only match, names alphabetical inside
/// each rank. An empty query matches nothing.
pub fn search_index(index: &PackageIndex, query: &str) -> Vec<PkgMeta> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut matches: Vec<&PkgMeta> = index
        .values()
        .filter(|meta| {
            meta.name.to_lowercase().contains(&q) || meta.description.to_lowercase().contains(&q)
        })
        .collect();
    matches.sort_by(|a, b| {
        let rank = |meta: &PkgMeta| {
            if meta.name.eq_ignore_ascii_case(&q) {
                0
            } else if meta.name.to_lowercase().starts_with(&q) {
                1
            } else if meta.name.to_lowercase().contains(&q) {
                2
            } else {
                3
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });
    matches.into_iter().cloned().collect()
}

/// The index URL for one repository base: the
/// per-architecture Packages file under the stable
/// distribution.
pub fn index_url(base: &str, abi: &str) -> String {
    format!(
        "{}/dists/stable/main/binary-{abi}/Packages",
        base.trim_end_matches('/')
    )
}

/// The mirror probe URL for one repository base: the
/// small Release file of the stable distribution.
pub fn probe_url(base: &str) -> String {
    format!("{}/dists/stable/Release", base.trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "\
Package: bash
Version: 5.3.20
Depends: libandroid-support, readline (>= 8.3), termux-tools
Filename: pool/main/b/bash/bash_5.3.20_aarch64.deb
Size: 956852
SHA256: aaaa
Description: GNU Bourne Again Shell
 the long description continues here
Installed-Size: 4736

Package: npm
Version: 12.2.3
Depends: nodejs | nodejs-lts
Filename: pool/main/n/npm/npm_12.2.3_all.deb
Size: 2072908
SHA256: bbbb
Description: Node package manager
Installed-Size: 18504

Package: nofilename
Version: 1.0
Description: skipped, it has no pool path
";

    #[test]
    fn parse_reads_the_fields() {
        let index = parse_index(FIXTURE);
        assert_eq!(index.len(), 2);
        let bash = &index["bash"];
        assert_eq!(bash.version, "5.3.20");
        assert_eq!(
            bash.depends,
            ["libandroid-support", "readline", "termux-tools"]
        );
        assert_eq!(bash.size, 956852);
        assert_eq!(bash.installed_size_kb, 4736);
        assert_eq!(bash.description, "GNU Bourne Again Shell");
        // Alternation resolves to the first name.
        assert_eq!(index["npm"].depends, ["nodejs"]);
    }

    #[test]
    fn search_ranks_exact_then_prefix_then_substring() {
        let index = parse_index(FIXTURE);
        let hits = search_index(&index, "bash");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "bash");
        let hits = search_index(&index, "node");
        assert_eq!(hits[0].name, "npm");
        assert!(search_index(&index, "").is_empty());
        assert!(search_index(&index, "zzz").is_empty());
    }

    #[test]
    fn urls_join_base_and_path() {
        assert_eq!(
            index_url("https://packages.termux.dev/apt/termux-main/", "aarch64"),
            "https://packages.termux.dev/apt/termux-main/dists/stable/main/binary-aarch64/Packages"
        );
        assert_eq!(
            probe_url("https://mirror.example/termux/main"),
            "https://mirror.example/termux/main/dists/stable/Release"
        );
    }
}

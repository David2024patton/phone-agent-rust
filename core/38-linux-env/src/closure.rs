//! Dependency closure resolution: the port of the
//! original's resolve(). A depth-first walk visits
//! dependencies before the package that needs them,
//! so the result is in install order (dependencies
//! first), each package once. A name the index does
//! not carry is skipped by the walk itself; the
//! manager checks the wanted names against the index
//! before resolving, so an unknown request fails
//! before any download, never silently half-installs.

use std::collections::HashSet;

use crate::index::{PackageIndex, PkgMeta};

/// Resolve `wanted` plus their full dependency
/// closure against the index, in dependency-first
/// order.
pub fn resolve_closure(index: &PackageIndex, wanted: &[String]) -> Vec<PkgMeta> {
    let mut visited: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    fn visit(
        index: &PackageIndex,
        name: &str,
        visited: &mut Vec<String>,
        seen: &mut HashSet<String>,
    ) {
        if seen.contains(name) {
            return;
        }
        let Some(meta) = index.get(name) else {
            return;
        };
        seen.insert(name.to_owned());
        for dep in &meta.depends {
            visit(index, dep, visited, seen);
        }
        visited.push(name.to_owned());
    }
    for name in wanted {
        visit(index, name, &mut visited, &mut seen);
    }
    visited
        .iter()
        .filter_map(|name| index.get(name).cloned())
        .collect()
}

/// The wanted names the index does not carry, in the
/// order they were asked for.
pub fn unknown_names(index: &PackageIndex, wanted: &[String]) -> Vec<String> {
    wanted
        .iter()
        .filter(|name| !index.contains_key(*name))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::parse_index;

    const FIXTURE: &str = "\
Package: app
Version: 1
Depends: liba, libb
Filename: pool/app.deb
Size: 1
SHA256: a

Package: liba
Version: 1
Depends: libbase
Filename: pool/liba.deb
Size: 1
SHA256: b

Package: libb
Version: 1
Depends: libbase
Filename: pool/libb.deb
Size: 1
SHA256: c

Package: libbase
Version: 1
Filename: pool/libbase.deb
Size: 1
SHA256: d
";

    #[test]
    fn closure_is_dependency_first_and_deduped() {
        let index = parse_index(FIXTURE);
        let closure = resolve_closure(&index, &["app".to_owned()]);
        let names: Vec<&str> = closure.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["libbase", "liba", "libb", "app"]);
    }

    #[test]
    fn unknown_wanted_names_are_reported() {
        let index = parse_index(FIXTURE);
        assert_eq!(
            unknown_names(&index, &["app".to_owned(), "nope".to_owned()]),
            ["nope"]
        );
        // An unknown dependency is skipped by the walk,
        // never invented.
        let closure = resolve_closure(&index, &["liba".to_owned(), "nope".to_owned()]);
        let names: Vec<&str> = closure.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["libbase", "liba"]);
    }
}

//! Loading the full catalog: the built-in playbooks first,
//! then the owner's own playbooks scanned live from a folder
//! on disk. Nothing here panics; every problem lands in the
//! refusals list with a plain words reason.

use std::path::Path;

use crate::builtins::BUILTINS;
use crate::frontmatter::parse_skill;
use crate::model::{Catalog, Refusal, Source};

/// Parse the embedded built-in playbooks. A parse failure is
/// a shipping bug; it still lands in refusals rather than
/// taking the catalog down.
pub fn builtin_skills(body_max_bytes: u64) -> Catalog {
    let mut catalog = Catalog::default();
    for (folder, text) in BUILTINS {
        match parse_skill(text, Source::BuiltIn, folder, body_max_bytes) {
            Ok(skill) => catalog.skills.push(skill),
            Err(reason) => catalog.refusals.push(Refusal {
                folder: (*folder).to_owned(),
                reason,
            }),
        }
    }
    catalog
}

/// Scan a folder of user playbooks. Each direct subdirectory
/// that holds a SKILL.md is one candidate, visited in folder
/// name order. A missing root is an empty catalog, not an
/// error: the owner may simply not have added any skills yet.
pub fn scan_user_skills(root: &Path, body_max_bytes: u64) -> Catalog {
    let mut catalog = Catalog::default();
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return catalog,
    };
    let mut dirs: Vec<std::path::PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    for dir in dirs {
        let skill_file = dir.join("SKILL.md");
        if !skill_file.is_file() {
            continue;
        }
        let folder = dir.to_string_lossy().into_owned();
        match std::fs::read_to_string(&skill_file) {
            Ok(text) => match parse_skill(&text, Source::User, &folder, body_max_bytes) {
                Ok(skill) => catalog.skills.push(skill),
                Err(reason) => catalog.refusals.push(Refusal { folder, reason }),
            },
            Err(e) => catalog.refusals.push(Refusal {
                folder,
                reason: format!("the SKILL.md file could not be read ({e})"),
            }),
        }
    }
    catalog
}

/// The full catalog: built-ins first, then user skills. A
/// later skill whose name duplicates an earlier one is
/// refused, with the reason naming the collision; the first
/// skill with a name keeps its place.
pub fn load_catalog(user_root: &Path, body_max_bytes: u64) -> Catalog {
    let mut catalog = builtin_skills(body_max_bytes);
    let user = scan_user_skills(user_root, body_max_bytes);
    catalog.refusals.extend(user.refusals);
    for skill in user.skills {
        if let Some(existing) = catalog.get(&skill.name) {
            catalog.refusals.push(Refusal {
                folder: skill.folder.clone(),
                reason: format!(
                    "a skill named {} is already loaded from {}; this copy is refused so the first one keeps its place",
                    skill.name, existing.folder
                ),
            });
        } else {
            catalog.skills.push(skill);
        }
    }
    catalog
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "pa-skills-catalog-{}-{tag}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_skill(root: &Path, folder: &str, text: &str) {
        let dir = root.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), text).unwrap();
    }

    fn skill_text(name: &str) -> String {
        format!("---\nname: {name}\ndescription: The {name} skill\n---\nBody of {name}.\n")
    }

    #[test]
    fn builtins_all_parse_with_no_refusals() {
        let catalog = builtin_skills(2000);
        assert!(catalog.refusals.is_empty(), "{:?}", catalog.refusals);
        assert_eq!(catalog.skills.len(), 10);
    }

    #[test]
    fn missing_root_is_an_empty_catalog() {
        let root = std::env::temp_dir().join(format!("pa-skills-missing-{}", std::process::id()));
        let catalog = scan_user_skills(&root, 2000);
        assert!(catalog.skills.is_empty());
        assert!(catalog.refusals.is_empty());
    }

    #[test]
    fn user_scan_loads_good_and_refuses_bad() {
        let root = temp_root("scan");
        write_skill(&root, "alpha-skill", &skill_text("alpha-skill"));
        write_skill(&root, "broken-skill", "no frontmatter here\n");
        write_skill(&root, "beta-skill", &skill_text("beta-skill"));
        // A folder with no SKILL.md is simply skipped.
        std::fs::create_dir_all(root.join("empty-folder")).unwrap();

        let catalog = scan_user_skills(&root, 2000);
        let names: Vec<&str> = catalog.skills.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["alpha-skill", "beta-skill"]);
        assert_eq!(catalog.refusals.len(), 1);
        assert!(catalog.refusals[0].folder.ends_with("broken-skill"));
        assert!(catalog.refusals[0].reason.contains("frontmatter"));
        assert_eq!(catalog.skills[0].source, Source::User);

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn duplicate_name_is_refused_naming_the_collision() {
        let root = temp_root("dup");
        // Same declared name as the built-in app-maps.
        write_skill(&root, "app-maps", &skill_text("app-maps"));
        write_skill(&root, "fresh-skill", &skill_text("fresh-skill"));

        let catalog = load_catalog(&root, 2000);
        assert!(catalog.get("fresh-skill").is_some());
        // The built-in keeps its place.
        assert_eq!(
            catalog.get("app-maps").map(|s| s.source),
            Some(Source::BuiltIn)
        );
        assert_eq!(catalog.refusals.len(), 1);
        assert!(catalog.refusals[0].reason.contains("app-maps"));
        assert!(catalog.refusals[0].reason.contains("already loaded"));

        std::fs::remove_dir_all(&root).unwrap();
    }
}

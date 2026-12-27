//! Loading the full catalog: three layers, the original's
//! order. Built-in playbooks ship with the app; the owner's
//! own playbooks scan live from a folder on disk; project
//! playbooks scan from the open workspace's skills folder.
//! Precedence is the original's: project wins, then user,
//! then built-in, and the loser is simply gone (shadowing
//! is silent, not a refusal). Two copies of one name inside
//! a single source make the name ambiguous: no copy loads.
//! Nothing here panics; every parse problem lands in the
//! refusals list with a plain words reason.

use std::collections::BTreeMap;
use std::path::Path;

use crate::builtins::{BUILTINS, BUILTIN_SUPPORT};
use crate::frontmatter::parse_skill;
use crate::model::{Catalog, Refusal, Skill, Source};
use crate::support;

/// Parse the embedded built-in playbooks, with their
/// support files from the built-in support table. A parse
/// failure is a shipping bug; it still lands in refusals
/// rather than taking the catalog down.
pub fn builtin_skills(body_max_bytes: u64) -> Catalog {
    let mut catalog = Catalog::default();
    for (folder, text) in BUILTINS {
        match parse_skill(text, Source::BuiltIn, folder, body_max_bytes) {
            Ok(mut skill) => {
                for (support_folder, key, support_text) in BUILTIN_SUPPORT {
                    if support_folder == folder {
                        skill
                            .support
                            .insert((*key).to_owned(), (*support_text).to_owned());
                    }
                }
                skill.linked_files = support::linked_files(&skill, usize::MAX);
                catalog.skills.push(skill);
            }
            Err(reason) => catalog.refusals.push(Refusal {
                folder: (*folder).to_owned(),
                reason,
            }),
        }
    }
    catalog
}

/// Scan one layer's folder: each direct subdirectory that
/// holds a SKILL.md is one candidate, visited in folder
/// name order, parsed strictly, with its support files
/// collected. A missing root is an empty layer, not an
/// error: the owner may simply not have added any skills
/// yet. Two candidates in this one layer declaring the
/// same name are both returned; the merge decides what
/// that means.
pub fn scan_layer(root: &Path, source: Source, body_max_bytes: u64, dirs: &[String]) -> Catalog {
    let mut catalog = Catalog::default();
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return catalog,
    };
    let mut subdirs: Vec<std::path::PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    subdirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    for dir in subdirs {
        let skill_file = dir.join("SKILL.md");
        if !skill_file.is_file() {
            continue;
        }
        let folder = dir.to_string_lossy().into_owned();
        match std::fs::read_to_string(&skill_file) {
            Ok(text) => match parse_skill(&text, source, &folder, body_max_bytes) {
                Ok(mut skill) => {
                    skill.support = support::collect_support(&dir, dirs);
                    skill.linked_files = support::linked_files(&skill, usize::MAX);
                    skill.skill_folder = Some(dir.clone());
                    catalog.skills.push(skill);
                }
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

/// Scan the owner's own playbooks (the user layer).
pub fn scan_user_skills(root: &Path, body_max_bytes: u64, dirs: &[String]) -> Catalog {
    scan_layer(root, Source::User, body_max_bytes, dirs)
}

/// The full catalog: the three layers merged by the
/// precedence rule. Winners are sorted by (category, name),
/// the order the list surfaces print in.
pub fn load_catalog(
    user_root: &Path,
    project_root: Option<&Path>,
    body_max_bytes: u64,
    dirs: &[String],
) -> Catalog {
    let mut catalog = builtin_skills(body_max_bytes);
    let mut layers: Vec<Vec<Skill>> = vec![std::mem::take(&mut catalog.skills)];
    let user = scan_user_skills(user_root, body_max_bytes, dirs);
    catalog.refusals.extend(user.refusals);
    layers.push(user.skills);
    if let Some(project_root) = project_root {
        let project = scan_layer(project_root, Source::Project, body_max_bytes, dirs);
        catalog.refusals.extend(project.refusals);
        layers.push(project.skills);
    }

    // Group every copy by name, keeping its source.
    let mut by_name: BTreeMap<String, Vec<Skill>> = BTreeMap::new();
    for layer in layers {
        for skill in layer {
            by_name.entry(skill.name.clone()).or_default().push(skill);
        }
    }
    let mut winners: Vec<Skill> = Vec::new();
    for (name, copies) in by_name {
        let count = copies.len();
        match pick_winner(copies) {
            Some(winner) => winners.push(winner),
            None => catalog.ambiguous.push((name, count)),
        }
    }
    winners.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| a.name.cmp(&b.name))
    });
    catalog.skills = winners;
    catalog.ambiguous.sort_by(|a, b| a.0.cmp(&b.0));
    catalog
}

/// The original's pickWinner: exactly one project copy
/// wins; more than one is ambiguous. Else exactly one user
/// copy wins; more than one is ambiguous. Else the single
/// built-in copy, or ambiguous when there are several.
fn pick_winner(copies: Vec<Skill>) -> Option<Skill> {
    for source in [Source::Project, Source::User, Source::BuiltIn] {
        let mut of_source: Vec<Skill> = copies
            .iter()
            .filter(|s| s.source == source)
            .cloned()
            .collect();
        if of_source.len() == 1 {
            return of_source.pop();
        }
        if of_source.len() > 1 {
            return None;
        }
    }
    None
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

    fn dirs() -> Vec<String> {
        support::support_dirs("references,templates,scripts,assets")
    }

    #[test]
    fn builtins_all_parse_with_no_refusals() {
        let catalog = builtin_skills(32768);
        assert!(catalog.refusals.is_empty(), "{:?}", catalog.refusals);
        assert_eq!(catalog.skills.len(), 33);
    }

    #[test]
    fn missing_root_is_an_empty_catalog() {
        let root = std::env::temp_dir().join(format!("pa-skills-missing-{}", std::process::id()));
        let catalog = scan_user_skills(&root, 2000, &dirs());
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

        let catalog = scan_user_skills(&root, 2000, &dirs());
        let names: Vec<&str> = catalog.skills.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["alpha-skill", "beta-skill"]);
        assert_eq!(catalog.refusals.len(), 1);
        assert!(catalog.refusals[0].folder.ends_with("broken-skill"));
        assert!(catalog.refusals[0].reason.contains("frontmatter"));
        assert_eq!(catalog.skills[0].source, Source::User);

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn user_shadows_builtin_silently() {
        // The NG20 inversion of the old refusal rule: a user
        // copy of a built-in's name simply wins, no refusal.
        let root = temp_root("shadow");
        write_skill(&root, "app-maps", &skill_text("app-maps"));
        write_skill(&root, "fresh-skill", &skill_text("fresh-skill"));

        let catalog = load_catalog(&root, None, 32768, &dirs());
        assert!(catalog.get("fresh-skill").is_some());
        assert_eq!(
            catalog.get("app-maps").map(|s| s.source),
            Some(Source::User)
        );
        assert!(catalog.refusals.is_empty(), "{:?}", catalog.refusals);

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn project_beats_user_beats_builtin() {
        let user = temp_root("user");
        let project = temp_root("project");
        let text = |body: &str| format!("---\nname: app-maps\ndescription: layered\n---\n{body}\n");
        write_skill(&user, "app-maps", &text("user body"));
        write_skill(&project, "app-maps", &text("project body"));
        write_skill(&project, "repo-only", &skill_text("repo-only"));

        let catalog = load_catalog(&user, Some(&project), 2000, &dirs());
        let winner = catalog.get("app-maps").unwrap();
        assert_eq!(winner.source, Source::Project);
        assert_eq!(winner.body, "project body\n");
        assert_eq!(
            catalog.get("repo-only").map(|s| s.source),
            Some(Source::Project)
        );

        // No project layer: the user copy wins.
        let catalog = load_catalog(&user, None, 2000, &dirs());
        assert_eq!(
            catalog.get("app-maps").map(|s| s.source),
            Some(Source::User)
        );

        std::fs::remove_dir_all(&user).unwrap();
        std::fs::remove_dir_all(&project).unwrap();
    }

    #[test]
    fn pick_winner_precedence_and_ambiguity() {
        use crate::model::tests::demo_skill;
        // One copy per layer: project wins.
        let copies = vec![
            demo_skill("git", Source::BuiltIn),
            demo_skill("git", Source::User),
            demo_skill("git", Source::Project),
        ];
        assert_eq!(pick_winner(copies).unwrap().source, Source::Project);
        // Two copies in the winning layer: ambiguous, even
        // though a lower layer holds a single copy. (With
        // the folder leaf rule kept, the folder scans cannot
        // produce this today; the rule is the original's and
        // the merge enforces it for any source that can,
        // such as a future plugin source.)
        let copies = vec![
            demo_skill("git", Source::User),
            demo_skill("git", Source::Project),
            demo_skill("git", Source::Project),
        ];
        assert!(pick_winner(copies).is_none());
        // Two user copies with no project copy: ambiguous.
        let copies = vec![
            demo_skill("git", Source::BuiltIn),
            demo_skill("git", Source::User),
            demo_skill("git", Source::User),
        ];
        assert!(pick_winner(copies).is_none());
        // No copies at all: no winner.
        assert!(pick_winner(Vec::new()).is_none());
    }

    #[test]
    fn support_files_ride_the_scan() {
        let root = temp_root("support");
        write_skill(&root, "demo-build", &skill_text("demo-build"));
        let dir = root.join("demo-build");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/hello.sh"), "echo MARKER").unwrap();
        let catalog = scan_user_skills(&root, 2000, &dirs());
        let skill = catalog.get("demo-build").unwrap();
        assert_eq!(
            skill.support.get("scripts/hello.sh").map(String::as_str),
            Some("echo MARKER")
        );
        assert_eq!(skill.linked_files, vec!["scripts/hello.sh".to_owned()]);
        std::fs::remove_dir_all(&root).unwrap();
    }
}

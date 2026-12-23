//! A skill's support files: the references, templates,
//! scripts, and assets folders whose contents ride with the
//! skill. Collection reads them eagerly as text at scan
//! time, keyed "<folder>/<relative path>" with "/"
//! separators; the listing and the read rules are the
//! original's, split by backing: a skill held in memory
//! lists its collected keys and reads from the collection
//! with no size cap, while a folder-backed skill lists a
//! live walk of its whole folder and reads from disk under
//! the size cap.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::model::Skill;

/// The support folder names a settings value names, split
/// and trimmed: the one place the comma list becomes a set.
pub fn support_dirs(setting: &str) -> Vec<String> {
    setting
        .split(',')
        .map(|d| d.trim().to_owned())
        .filter(|d| !d.is_empty())
        .collect()
}

/// Collect one skill folder's support files: for each
/// support dir, walk it recursively and read every file as
/// text (lossy, the way a text read behaves), keyed
/// "<dir>/<relative path>". Dirs that do not exist are
/// skipped; files elsewhere in the skill folder are not
/// collected.
pub fn collect_support(skill_dir: &Path, dirs: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for dir in dirs {
        let sub = skill_dir.join(dir);
        if !sub.is_dir() {
            continue;
        }
        let mut files: Vec<PathBuf> = Vec::new();
        walk_files(&sub, &mut files);
        files.sort();
        for file in files {
            let rel = file
                .strip_prefix(&sub)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            let key = format!("{dir}/{rel}");
            let text = std::fs::read(&file)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default();
            out.insert(key, text);
        }
    }
    out
}

/// Every file under `dir`, recursively, in walk order.
fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

/// The listed supporting files for one skill. For a
/// folder-backed skill, a live walk of the whole folder:
/// every file except SKILL.md itself, skipping dot entries,
/// node_modules, and __pycache__, capped by taking
/// `list_max + 1` in walk order, then sorting, then taking
/// `list_max`. For a skill held in memory, its support keys
/// sorted, the original's in-memory rule.
pub fn linked_files(skill: &Skill, list_max: usize) -> Vec<String> {
    if let Some(dir) = &skill.directory {
        let mut found: Vec<String> = Vec::new();
        walk_listing(dir, dir, &mut found, list_max + 1);
        found.sort();
        found.truncate(list_max);
        return found;
    }
    skill.support.keys().cloned().collect()
}

/// The listing walk: files only, dot entries and the two
/// named cache folders never entered, SKILL.md itself never
/// listed, stopping once `cap` entries are held.
fn walk_listing(root: &Path, dir: &Path, out: &mut Vec<String>, cap: usize) {
    if out.len() >= cap {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if out.len() >= cap {
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            if name.starts_with('.') || name == "node_modules" || name == "__pycache__" {
                continue;
            }
            walk_listing(root, &path, out, cap);
        } else if path.is_file() {
            // The original's filter excludes SKILL.md only;
            // dot files are listed, dot folders not entered.
            if name == "SKILL.md" {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            out.push(rel);
        }
    }
}

/// Read one support file of one skill, the original's
/// readSupportFile. The path is trimmed, backslashes become
/// "/", a leading "/" is stripped, and any ".." refuses.
/// Folder-backed: the file must resolve canonically under
/// the folder and be a file; over the cap, the read
/// succeeds with the size text instead of the contents.
/// In memory: the first path segment must be one of the
/// support dirs, and the exact cleaned key is looked up,
/// with no size cap.
pub fn read_support_file(
    skill: &Skill,
    file_path: &str,
    dirs: &[String],
    max_bytes: u64,
) -> Option<String> {
    let cleaned = file_path.trim().replace('\\', "/");
    let cleaned = cleaned.trim_start_matches('/');
    if cleaned.contains("..") {
        return None;
    }
    if let Some(folder) = &skill.directory {
        let candidate = folder.join(cleaned);
        let canonical = candidate.canonicalize().ok()?;
        let folder_canonical = folder.canonicalize().ok()?;
        if !canonical.starts_with(&folder_canonical) || !canonical.is_file() {
            return None;
        }
        let len = std::fs::metadata(&canonical).ok()?.len();
        if len > max_bytes {
            return Some(format!(
                "File is {} KiB, too large to show here. Path: {}",
                len / 1024,
                canonical.display()
            ));
        }
        return std::fs::read_to_string(&canonical).ok();
    }
    let root = cleaned.split('/').next().unwrap_or("");
    if !dirs.iter().any(|d| d == root) {
        return None;
    }
    skill.support.get(cleaned).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Source;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "pa-skills-support-{}-{tag}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn skill_with_support() -> Skill {
        let mut skill = crate::model::tests::demo_skill("demo", Source::User);
        skill.support.insert(
            "references/notes.md".to_owned(),
            "the unique sentence".to_owned(),
        );
        skill
            .support
            .insert("scripts/hello.sh".to_owned(), "echo MARKER".to_owned());
        skill
    }

    #[test]
    fn collect_reads_only_support_dirs_recursively() {
        let root = temp_dir("collect");
        let skill_dir = root.join("demo");
        std::fs::create_dir_all(skill_dir.join("references/deep")).unwrap();
        std::fs::create_dir_all(skill_dir.join("other")).unwrap();
        std::fs::write(skill_dir.join("references/notes.md"), "notes").unwrap();
        std::fs::write(skill_dir.join("references/deep/x.md"), "deep").unwrap();
        std::fs::write(skill_dir.join("other/hidden.md"), "nope").unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "body").unwrap();
        let dirs = support_dirs("references,templates,scripts,assets");
        let map = collect_support(&skill_dir, &dirs);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get("references/notes.md").unwrap(), "notes");
        assert_eq!(map.get("references/deep/x.md").unwrap(), "deep");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn in_memory_read_rules() {
        let skill = skill_with_support();
        let dirs = support_dirs("references,templates,scripts,assets");
        assert_eq!(
            read_support_file(&skill, "references/notes.md", &dirs, 10).as_deref(),
            Some("the unique sentence")
        );
        // Backslashes and a leading slash clean up.
        assert!(read_support_file(&skill, "\\references\\notes.md", &dirs, 10).is_some());
        assert!(read_support_file(&skill, "/references/notes.md", &dirs, 10).is_some());
        // Traversal, a non-support root, and a missing key refuse.
        assert!(read_support_file(&skill, "references/../SKILL.md", &dirs, 10).is_none());
        assert!(read_support_file(&skill, "notes.md", &dirs, 10).is_none());
        assert!(read_support_file(&skill, "references/missing.md", &dirs, 10).is_none());
        // The in-memory branch has no size cap.
        assert!(read_support_file(&skill, "scripts/hello.sh", &dirs, 1).is_some());
    }

    #[test]
    fn folder_backed_read_has_the_size_answer() {
        let root = temp_dir("big");
        let folder = root.join("demo-big");
        std::fs::create_dir_all(folder.join("references")).unwrap();
        std::fs::write(folder.join("references/big.txt"), "x".repeat(3000)).unwrap();
        std::fs::write(folder.join("references/small.txt"), "small").unwrap();
        let mut skill = crate::model::tests::demo_skill("demo-big", Source::User);
        skill.directory = Some(folder.clone());
        let dirs = support_dirs("references,templates,scripts,assets");
        let big = read_support_file(&skill, "references/big.txt", &dirs, 2048).unwrap();
        assert!(
            big.starts_with("File is 2 KiB, too large to show here. Path: "),
            "{big}"
        );
        assert_eq!(
            read_support_file(&skill, "references/small.txt", &dirs, 2048).as_deref(),
            Some("small")
        );
        // A path escaping the folder refuses even when it exists.
        std::fs::write(root.join("outside.txt"), "secret").unwrap();
        assert!(read_support_file(&skill, "../outside.txt", &dirs, 2048).is_none());
        // The listing walks everything but SKILL.md; a dot
        // folder is not entered, a dot file is listed.
        std::fs::write(folder.join("SKILL.md"), "body").unwrap();
        std::fs::create_dir_all(folder.join(".secret")).unwrap();
        std::fs::write(folder.join(".secret/inner.txt"), "h").unwrap();
        std::fs::write(folder.join(".hidden"), "h").unwrap();
        let listed = linked_files(&skill, 300);
        assert!(listed.contains(&"references/big.txt".to_owned()));
        assert!(!listed.iter().any(|f| f == "SKILL.md"));
        assert!(!listed.iter().any(|f| f.contains("inner.txt")));
        assert!(listed.iter().any(|f| f == ".hidden"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn in_memory_listing_is_the_sorted_keys() {
        let skill = skill_with_support();
        assert_eq!(
            linked_files(&skill, 300),
            vec![
                "references/notes.md".to_owned(),
                "scripts/hello.sh".to_owned()
            ]
        );
    }
}

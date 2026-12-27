//! File store: one projects.json under the given root, atomic writes.
use crate::model::*;
use std::path::{Path, PathBuf};
pub fn file_path(root: &Path) -> PathBuf {
    root.join("projects.json")
}
pub fn load(root: &Path) -> Vec<Project> {
    let Ok(text) = std::fs::read_to_string(file_path(root)) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}
pub fn save(root: &Path, projects: &[Project]) -> bool {
    if std::fs::create_dir_all(root).is_err() {
        return false;
    }
    let Ok(text) = serde_json::to_string(projects) else {
        return false;
    };
    let tmp = root.join("projects.json.tmp");
    if std::fs::write(&tmp, text).is_err() {
        return false;
    }
    std::fs::rename(&tmp, file_path(root)).is_ok()
}
pub fn create_project(
    root: &Path,
    id: &str,
    name: &str,
    now_ms: i64,
    max_name: usize,
    max_projects: usize,
) -> Option<Project> {
    if !valid_id(id) {
        return None;
    }
    let name = normalize_name(name, max_name);
    if name.is_empty() {
        return None;
    }
    let mut all = load(root);
    if all.len() >= max_projects || all.iter().any(|p| p.id == id) {
        return None;
    }
    let p = Project {
        id: id.into(),
        name,
        created_ms: now_ms,
        updated_ms: now_ms,
        folders: Vec::new(),
    };
    all.push(p.clone());
    if save(root, &all) {
        Some(p)
    } else {
        None
    }
}
pub fn rename_project(root: &Path, id: &str, name: &str, now_ms: i64, max_name: usize) -> bool {
    let name = normalize_name(name, max_name);
    if name.is_empty() {
        return false;
    }
    let mut all = load(root);
    let Some(p) = all.iter_mut().find(|p| p.id == id) else {
        return false;
    };
    p.name = name;
    p.updated_ms = now_ms;
    save(root, &all)
}
pub fn delete_project(root: &Path, id: &str) -> bool {
    let mut all = load(root);
    let before = all.len();
    all.retain(|p| p.id != id);
    all.len() != before && save(root, &all)
}
pub fn create_folder(
    root: &Path,
    project_id: &str,
    folder_id: &str,
    name: &str,
    now_ms: i64,
    max_name: usize,
    max_folders: usize,
) -> Option<Folder> {
    if !valid_id(folder_id) {
        return None;
    }
    let name = normalize_name(name, max_name);
    if name.is_empty() {
        return None;
    }
    let mut all = load(root);
    let Some(p) = all.iter_mut().find(|p| p.id == project_id) else {
        return None;
    };
    if p.folders.len() >= max_folders || p.folders.iter().any(|f| f.id == folder_id) {
        return None;
    }
    let f = Folder {
        id: folder_id.into(),
        name,
        created_ms: now_ms,
    };
    p.folders.push(f.clone());
    p.updated_ms = now_ms;
    if save(root, &all) {
        Some(f)
    } else {
        None
    }
}
pub fn rename_folder(
    root: &Path,
    project_id: &str,
    folder_id: &str,
    name: &str,
    now_ms: i64,
    max_name: usize,
) -> bool {
    let name = normalize_name(name, max_name);
    if name.is_empty() {
        return false;
    }
    let mut all = load(root);
    let Some(p) = all.iter_mut().find(|p| p.id == project_id) else {
        return false;
    };
    let Some(f) = p.folders.iter_mut().find(|f| f.id == folder_id) else {
        return false;
    };
    f.name = name;
    p.updated_ms = now_ms;
    save(root, &all)
}
pub fn delete_folder(root: &Path, project_id: &str, folder_id: &str) -> bool {
    let mut all = load(root);
    let Some(p) = all.iter_mut().find(|p| p.id == project_id) else {
        return false;
    };
    let before = p.folders.len();
    p.folders.retain(|f| f.id != folder_id);
    p.folders.len() != before && save(root, &all)
}
pub fn list_json(root: &Path) -> String {
    serde_json::to_string(&load(root)).unwrap_or_else(|_| "[]".into())
}

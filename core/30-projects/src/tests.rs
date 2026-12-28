use super::*;
use std::path::PathBuf;
fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pa-projects-{}-{}-{tag}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}
#[test]
fn create_list_rename_delete_project() {
    let r = dir("p");
    let p = create_project(&r, "p1", "  Alpha   Flux ", 1000, 80, 200).unwrap();
    assert_eq!(p.name, "Alpha Flux");
    assert_eq!(load(&r).len(), 1);
    assert!(rename_project(&r, "p1", "Patriot", 2000, 80));
    assert_eq!(load(&r)[0].name, "Patriot");
    assert!(delete_project(&r, "p1"));
    assert!(load(&r).is_empty());
}
#[test]
fn empty_and_over_cap_refused() {
    let r = dir("cap");
    assert!(create_project(&r, "p1", "  ", 0, 80, 200).is_none());
    assert!(create_project(&r, "p1", "A", 0, 80, 1).is_some());
    assert!(create_project(&r, "p2", "B", 0, 80, 1).is_none());
}
#[test]
fn folders_crud() {
    let r = dir("f");
    create_project(&r, "p1", "A", 0, 80, 200).unwrap();
    let f = create_folder(&r, "p1", "f1", " Notes ", 0, 80, 50).unwrap();
    assert_eq!(f.name, "Notes");
    assert!(rename_folder(&r, "p1", "f1", "Docs", 1, 80));
    assert!(delete_folder(&r, "p1", "f1"));
    assert!(load(&r)[0].folders.is_empty());
}
#[test]
fn json_round_trip() {
    let r = dir("j");
    create_project(&r, "p1", "A", 0, 80, 200).unwrap();
    assert!(list_json(&r).contains("\"A\""));
}

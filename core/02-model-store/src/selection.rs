//! Picking the model to use from what is already on the phone:
//! lookup by file name, and the saved-choice resolution order.

use crate::catalog::{catalog, Entry};

/// Find a catalog entry by its on-disk file name, as the Java
/// `ModelCatalog.byFileName` does.
pub fn by_file_name(file_name: &str) -> Option<Entry> {
    catalog().into_iter().find(|e| e.file_name == file_name)
}

/// Pick the model to use from what is already on the phone,
/// replicating `MainActivity.resolveSelection` step for step:
///
/// 1. The saved choice first, when its complete file (length
///    exactly `bytes`) or a `.part` file with length over 0 exists.
/// 2. Else any complete file, scanning the catalog in REVERSE
///    order (biggest first).
/// 3. Else any entry with a `.part` file of length over 0, in
///    catalog order.
/// 4. Else None.
///
/// `files` is the phone's file listing as (name, length) pairs;
/// a name absent from the list does not exist on disk.
pub fn resolve_selection(saved_file: Option<&str>, files: &[(String, u64)]) -> Option<Entry> {
    let len_of = |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, len)| *len);
    let is_complete = |e: &Entry| len_of(e.file_name) == Some(e.bytes);
    let has_part = |e: &Entry| len_of(&e.part_file_name()).is_some_and(|len| len > 0);

    if let Some(saved) = saved_file {
        if let Some(entry) = by_file_name(saved) {
            if is_complete(&entry) || has_part(&entry) {
                return Some(entry);
            }
        }
    }
    if let Some(entry) = catalog().into_iter().rev().find(|e| is_complete(e)) {
        return Some(entry);
    }
    catalog().into_iter().find(|e| has_part(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_file_name_finds_and_misses() {
        assert_eq!(
            by_file_name("model-2b-q4_k_m.gguf").map(|e| e.id),
            Some("balanced")
        );
        assert_eq!(
            by_file_name("model-q4_k_m.gguf").map(|e| e.id),
            Some("powerful")
        );
        assert_eq!(by_file_name("nope.gguf"), None);
        assert_eq!(by_file_name("model-q4_k_m.gguf.part"), None);
    }

    fn files(pairs: &[(&str, u64)]) -> Vec<(String, u64)> {
        pairs.iter().map(|(n, l)| (n.to_string(), *l)).collect()
    }

    #[test]
    fn resolve_saved_complete_wins_over_bigger_complete() {
        let c = catalog();
        let f = files(&[(c[0].file_name, c[0].bytes), (c[2].file_name, c[2].bytes)]);
        let pick = resolve_selection(Some(c[0].file_name), &f);
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn resolve_saved_partial_wins() {
        let c = catalog();
        let f = files(&[("model-2b-q4_k_m.gguf.part", 123)]);
        let pick = resolve_selection(Some(c[1].file_name), &f);
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn resolve_saved_incomplete_falls_through_to_biggest_complete() {
        let c = catalog();
        // Saved is Light but its file is the wrong length and it
        // has no .part; Powerful is complete on disk.
        let f = files(&[
            (c[0].file_name, c[0].bytes - 1),
            (c[2].file_name, c[2].bytes),
        ]);
        let pick = resolve_selection(Some(c[0].file_name), &f);
        assert_eq!(pick.map(|e| e.id), Some("powerful"));
    }

    #[test]
    fn resolve_saved_unknown_name_is_ignored() {
        let c = catalog();
        let f = files(&[(c[1].file_name, c[1].bytes)]);
        let pick = resolve_selection(Some("ghost.gguf"), &f);
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn resolve_complete_scans_biggest_first() {
        let c = catalog();
        let f = files(&[(c[0].file_name, c[0].bytes), (c[1].file_name, c[1].bytes)]);
        let pick = resolve_selection(None, &f);
        assert_eq!(pick.map(|e| e.id), Some("balanced"));
    }

    #[test]
    fn resolve_complete_beats_partial() {
        let c = catalog();
        let f = files(&[
            ("model-q4_k_m.gguf.part", 999),
            (c[0].file_name, c[0].bytes),
        ]);
        let pick = resolve_selection(None, &f);
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn resolve_partial_scans_in_catalog_order() {
        let f = files(&[
            ("model-q4_k_m.gguf.part", 10),
            ("model-0.8b-q4_k_m.gguf.part", 10),
        ]);
        let pick = resolve_selection(None, &f);
        assert_eq!(pick.map(|e| e.id), Some("light"));
    }

    #[test]
    fn resolve_empty_part_does_not_count() {
        let f = files(&[("model-0.8b-q4_k_m.gguf.part", 0)]);
        assert_eq!(resolve_selection(None, &f), None);
        assert_eq!(resolve_selection(Some("model-0.8b-q4_k_m.gguf"), &f), None);
    }

    #[test]
    fn resolve_nothing_on_disk_is_none() {
        assert_eq!(resolve_selection(None, &[]), None);
        assert_eq!(resolve_selection(Some("model-q4_k_m.gguf"), &[]), None);
    }
}

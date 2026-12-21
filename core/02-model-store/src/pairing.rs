//! The companion pairing rule: which model file a companion
//! mmproj file belongs to, judged from file names alone.
//!
//! A multimodal model is a pair of files: the main GGUF and a
//! companion GGUF whose name starts with "mmproj-". The rule
//! is pure name matching, so an imported pair pairs up the
//! same way a catalog pair does, and a single imported file is
//! never mistaken for half of a pair.

/// The prefix that marks a file as a companion.
const COMPANION_PREFIX: &str = "mmproj-";

/// Whether `file_name` names a companion file: its name starts
/// with "mmproj-", in any letter case.
pub fn is_companion(file_name: &str) -> bool {
    file_name
        .get(..COMPANION_PREFIX.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(COMPANION_PREFIX))
}

/// A file name's stem for pairing: the name minus its extension
/// and minus the final "-<quant>" segment, so
/// "LFM3-Omni-2B-Q4_K_M.gguf" stems to "LFM3-Omni-2B". A name
/// with no "-" segment stems to its whole base name.
fn stem_of(file_name: &str) -> &str {
    let base = match file_name.rfind('.') {
        Some(dot) => &file_name[..dot],
        None => file_name,
    };
    match base.rfind('-') {
        Some(dash) => &base[..dash],
        None => base,
    }
}

/// The model file a companion file pairs with, or `None`.
///
/// `file_name` is the file being judged: when it is not a
/// companion, the answer is `None`. A companion's stem is its
/// name minus the "mmproj-" prefix and minus the final
/// "-<quant>" segment; a model file in `existing_file_names`
/// matches when its own stem (file name minus the final
/// "-<quant>" segment) equals that stem, compared without
/// regard to letter case. The companion itself never matches.
pub fn companion_for(file_name: &str, existing_file_names: &[String]) -> Option<String> {
    if !is_companion(file_name) {
        return None;
    }
    let stem = stem_of(&file_name[COMPANION_PREFIX.len()..]);
    existing_file_names
        .iter()
        .find(|name| {
            name.as_str() != file_name
                && !is_companion(name)
                && stem_of(name).eq_ignore_ascii_case(stem)
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn ggml_org_pair_pairs() {
        let existing = names(&[
            "LFM3-Omni-2B-Q4_K_M.gguf",
            "mmproj-LFM3-Omni-2B-Q8_0.gguf",
            "model-2b-q4_k_m.gguf",
        ]);
        assert_eq!(
            companion_for("mmproj-LFM3-Omni-2B-Q8_0.gguf", &existing),
            Some("LFM3-Omni-2B-Q4_K_M.gguf".to_string())
        );
    }

    #[test]
    fn companion_prefix_is_case_insensitive() {
        let existing = names(&["LFM3-Omni-2B-Q4_K_M.gguf"]);
        assert_eq!(
            companion_for("MMPROJ-LFM3-Omni-2B-Q8_0.gguf", &existing),
            Some("LFM3-Omni-2B-Q4_K_M.gguf".to_string())
        );
    }

    #[test]
    fn tier_file_does_not_pair() {
        // A tier file is not a companion, so judging it gives
        // no pair even when the other tiers are present.
        let existing = names(&[
            "model-0.8b-q4_k_m.gguf",
            "model-2b-q4_k_m.gguf",
            "model-q4_k_m.gguf",
        ]);
        for name in &existing {
            assert_eq!(companion_for(name, &existing), None);
        }
    }

    #[test]
    fn companion_with_no_matching_model_is_none() {
        let existing = names(&[
            "model-0.8b-q4_k_m.gguf",
            "model-2b-q4_k_m.gguf",
            "model-q4_k_m.gguf",
        ]);
        assert_eq!(
            companion_for("mmproj-LFM3-Omni-2B-Q8_0.gguf", &existing),
            None
        );
    }

    #[test]
    fn single_file_imports_are_unaffected() {
        // One model file on its own: not a companion, no pair.
        let existing = names(&["some-model-q4_k_m.gguf"]);
        assert_eq!(companion_for("some-model-q4_k_m.gguf", &existing), None);
        // One companion file on its own: it never pairs with
        // itself.
        let existing = names(&["mmproj-LFM3-Omni-2B-Q8_0.gguf"]);
        assert_eq!(
            companion_for("mmproj-LFM3-Omni-2B-Q8_0.gguf", &existing),
            None
        );
        // Nothing on disk at all.
        assert_eq!(companion_for("mmproj-LFM3-Omni-2B-Q8_0.gguf", &[]), None);
    }
}

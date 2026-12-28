//! The subagent model resolver (parity U6): how a task
//! call's optional `model` argument becomes the exact
//! catalog id a child runs on, ported one for one from
//! the original's SubagentModelResolver.
//!
//! The matching rules are pure over catalog ids. The
//! resolver memoizes one successful catalog fetch, so
//! parallel task calls in the same run share a single
//! request; a failed fetch is not cached and is retried
//! by the next call.

use std::sync::Mutex;

/// Outcome of resolving a task `model` override against
/// the provider's catalog. Sealed by construction into
/// the three cases the refusal messages must cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelResolution {
    /// The exact catalog id the subagent should run on.
    Resolved(String),
    /// No catalog entry matches. The list is the ids to
    /// offer in the refusal: the whole catalog, or empty
    /// when the provider returned none (some endpoints do
    /// not support listing at all).
    Unknown(Vec<String>),
    /// The catalog itself could not be fetched.
    Failed(String),
}

/// Pure matching rules over catalog ids, testable without
/// any I/O. Ported from the original's SubagentModels.
pub fn match_model(requested: &str, candidates: &[String]) -> ModelResolution {
    let wanted = requested.trim();
    if let Some(hit) = candidates.iter().find(|id| id.as_str() == wanted) {
        return ModelResolution::Resolved(hit.clone());
    }
    // Catalog casing wins so usage stats and later exact
    // matches line up.
    if let Some(hit) = candidates.iter().find(|id| id.eq_ignore_ascii_case(wanted)) {
        return ModelResolution::Resolved(hit.clone());
    }
    // Vendor-qualified catalogs (for example a catalog id
    // like "vendor/model-x"): an unqualified tail that
    // resolves to exactly one entry is accepted.
    if !wanted.contains('/') {
        let by_suffix: Vec<&String> = candidates
            .iter()
            .filter(|id| id.ends_with(&format!("/{wanted}")))
            .collect();
        if by_suffix.len() == 1 {
            return ModelResolution::Resolved(by_suffix[0].clone());
        }
    }
    ModelResolution::Unknown(candidates.to_vec())
}

/// Which model a child runs on, decided in the original's
/// order: a configured global override wins over
/// everything; a task `model` argument is resolved
/// against the catalog; otherwise the parent run's model
/// carries over. The override provider is the shell's
/// business (it builds the door); this function decides
/// the model id only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelChoice {
    /// Run on this exact model id.
    Model(String),
    /// Refuse the task call with this plain message.
    Refuse(String),
}

/// Decide the child's model id.
///
/// - `override_model`: the global override model (U6),
///   non-empty when set.
/// - `requested`: the task call's `model` argument.
/// - `parent_model`: the parent run's model id.
/// - `catalog`: fetch the provider's model catalog, used
///   only when a per-task resolution is needed.
pub fn choose_model(
    override_model: &str,
    requested: Option<&str>,
    parent_model: &str,
    catalog_list_cap: usize,
    catalog: impl FnOnce() -> Result<Vec<String>, String>,
) -> ModelChoice {
    // An explicit user choice wins over the task tool's
    // optional model argument.
    if !override_model.trim().is_empty() {
        return ModelChoice::Model(override_model.trim().to_string());
    }
    let Some(requested) = requested.map(str::trim).filter(|s| !s.is_empty()) else {
        return ModelChoice::Model(parent_model.to_string());
    };
    match catalog() {
        Ok(candidates) => match match_model(requested, &candidates) {
            ModelResolution::Resolved(id) => ModelChoice::Model(id),
            ModelResolution::Unknown(available) => {
                let listing = if available.is_empty() {
                    "the provider's catalog is empty or does not support listing models".to_string()
                } else {
                    let mut text = available
                        .iter()
                        .take(catalog_list_cap)
                        .cloned()
                        .collect::<Vec<String>>()
                        .join(", ");
                    if available.len() > catalog_list_cap {
                        text.push_str(&format!(
                            " ... (+{} more)",
                            available.len() - catalog_list_cap
                        ));
                    }
                    text
                };
                ModelChoice::Refuse(format!(
                    "Unknown task model '{requested}': {listing}. Retry with a listed id, or omit `model` to use {parent_model}."
                ))
            }
            ModelResolution::Failed(message) => ModelChoice::Refuse(format!(
                "Could not verify task model '{requested}': {message}. Retry the task, or omit `model` to use {parent_model}."
            )),
        },
        Err(message) => ModelChoice::Refuse(format!(
            "Could not verify task model '{requested}': {message}. Retry the task, or omit `model` to use {parent_model}."
        )),
    }
}

/// Resolves task `model` overrides against one fetch of
/// the provider's model catalog, memoized on first
/// success. The production fetch lives behind the door
/// in app-core; tests use a counting fake.
pub struct ModelResolver {
    fetch: Box<dyn Fn() -> Result<Vec<String>, String> + Send + Sync>,
    cache: Mutex<Option<Vec<String>>>,
}

impl ModelResolver {
    /// Build a resolver over one catalog fetch.
    pub fn new(fetch: impl Fn() -> Result<Vec<String>, String> + Send + Sync + 'static) -> Self {
        Self {
            fetch: Box::new(fetch),
            cache: Mutex::new(None),
        }
    }

    /// The catalog, fetched once and then shared. A failed
    /// fetch is not cached.
    pub fn catalog(&self) -> Result<Vec<String>, String> {
        if let Some(cached) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(cached);
        }
        let fetched = (self.fetch)()?;
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(fetched.clone());
        Ok(fetched)
    }

    /// Resolve one requested id against the catalog.
    pub fn resolve(&self, requested: &str) -> ModelResolution {
        match self.catalog() {
            Ok(candidates) => match_model(requested, &candidates),
            Err(message) => ModelResolution::Failed(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn catalog() -> Vec<String> {
        vec![
            "model-a".to_string(),
            "vendor/Model-B".to_string(),
            "vendor/model-c".to_string(),
            "other/model-c".to_string(),
        ]
    }

    #[test]
    fn exact_match_wins() {
        assert_eq!(
            match_model("model-a", &catalog()),
            ModelResolution::Resolved("model-a".to_string())
        );
    }

    #[test]
    fn catalog_casing_wins_over_request_casing() {
        assert_eq!(
            match_model("VENDOR/model-b", &catalog()),
            ModelResolution::Resolved("vendor/Model-B".to_string())
        );
    }

    #[test]
    fn unique_suffix_matches_but_ambiguous_suffix_does_not() {
        assert_eq!(
            match_model("Model-B", &catalog()),
            ModelResolution::Resolved("vendor/Model-B".to_string())
        );
        assert!(matches!(
            match_model("model-c", &catalog()),
            ModelResolution::Unknown(_)
        ));
    }

    #[test]
    fn unknown_carries_the_whole_catalog() {
        match match_model("nope", &catalog()) {
            ModelResolution::Unknown(list) => assert_eq!(list.len(), 4),
            other => panic!("expected Unknown, got {other:?}"),
        }
    }

    #[test]
    fn override_wins_without_touching_the_catalog() {
        let choice = choose_model("chosen-model", Some("model-a"), "parent-model", 25, || {
            panic!("catalog must not be fetched when an override is set")
        });
        assert_eq!(choice, ModelChoice::Model("chosen-model".to_string()));
    }

    #[test]
    fn no_request_and_no_override_uses_the_parent_model() {
        let choice = choose_model("", None, "parent-model", 25, || {
            panic!("catalog must not be fetched without a request")
        });
        assert_eq!(choice, ModelChoice::Model("parent-model".to_string()));
    }

    #[test]
    fn unknown_request_refuses_with_the_listing() {
        let choice = choose_model("", Some("nope"), "parent-model", 2, || Ok(catalog()));
        match choice {
            ModelChoice::Refuse(text) => {
                assert!(text.contains("Unknown task model 'nope'"));
                assert!(text.contains("(+2 more)"));
                assert!(text.contains("parent-model"));
            }
            other => panic!("expected Refuse, got {other:?}"),
        }
    }

    #[test]
    fn resolver_memoizes_a_successful_fetch() {
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let resolver = ModelResolver::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(catalog())
        });
        assert_eq!(
            resolver.resolve("model-a"),
            ModelResolution::Resolved("model-a".to_string())
        );
        assert_eq!(
            resolver.resolve("model-a"),
            ModelResolution::Resolved("model-a".to_string())
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn resolver_does_not_cache_a_failed_fetch() {
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let resolver = ModelResolver::new(move || {
            let n = counter.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                Err("catalog down".to_string())
            } else {
                Ok(catalog())
            }
        });
        assert_eq!(
            resolver.resolve("model-a"),
            ModelResolution::Failed("catalog down".to_string())
        );
        assert_eq!(
            resolver.resolve("model-a"),
            ModelResolution::Resolved("model-a".to_string())
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}

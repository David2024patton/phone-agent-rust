//! Project scope (KG31): which memories belong to a named
//! project and which belong to the shared pool every chat
//! may recall.
//!
//! The shape matches the original AndroidHarness memory
//! model: a memory carries a scope, GLOBAL or PROJECT, and
//! a project id that is only meaningful under PROJECT. Here
//! the two facts ride in one plain column: the project name,
//! where the empty string is the shared (GLOBAL) pool. A
//! PROJECT save with no usable project name degrades to
//! the shared pool, exactly like the original, instead of
//! landing in a scope nothing can ever recall.
//!
//! Visibility is the whole rule: a shared memory is visible
//! in every context, a project memory is visible only in
//! its own project's context, and no context ever sees
//! another project's memories. Labels and the name cap are
//! named settings in core/01-config and arrive here as
//! plain values; this module owns only the rule.

/// The stored project value for the shared pool.
pub const SHARED_PROJECT: &str = "";

/// Normalize a caller-supplied project name into its stored
/// form: trimmed, inner whitespace runs collapsed to one
/// space, and capped at `max_chars` characters. An empty
/// result names the shared pool.
pub fn normalize_project(raw: &str, max_chars: usize) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<&str>>().join(" ");
    collapsed.chars().take(max_chars).collect()
}

/// True when `project` names the shared pool.
pub fn is_shared(project: &str) -> bool {
    project == SHARED_PROJECT
}

/// True when a memory stored under `memory_project` may be
/// seen in a context running under `context_project` (the
/// empty string is a context with no project). Shared
/// memories are visible everywhere; project memories only
/// in their own project.
pub fn visible_in(memory_project: &str, context_project: &str) -> bool {
    is_shared(memory_project) || memory_project == context_project
}

/// The memories from `memories` visible in the context
/// running under `context_project`, order preserved.
pub fn visible_only<'a, T>(
    memories: &'a [T],
    context_project: &str,
    project_of: impl Fn(&T) -> &str,
) -> Vec<&'a T> {
    memories
        .iter()
        .filter(|m| visible_in(project_of(m), context_project))
        .collect()
}

/// The plain label the memory surface shows for a stored
/// project value: the shared label for the shared pool,
/// otherwise the project label followed by the name.
pub fn scope_label(project: &str, shared_label: &str, project_label: &str) -> String {
    if is_shared(project) {
        shared_label.to_owned()
    } else {
        format!("{project_label}: {project}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_blank_names_are_the_shared_pool() {
        assert!(is_shared(&normalize_project("", 80)));
        assert!(is_shared(&normalize_project("   ", 80)));
    }

    #[test]
    fn names_trim_collapse_and_cap() {
        assert_eq!(normalize_project("  Alpha   Flux ", 80), "Alpha Flux");
        assert_eq!(normalize_project("abcdefgh", 3), "abc");
    }

    #[test]
    fn shared_is_visible_everywhere() {
        assert!(visible_in("", ""));
        assert!(visible_in("", "AlphaFlux"));
        assert!(visible_in("", "Patriot"));
    }

    #[test]
    fn project_memory_stays_in_its_project() {
        assert!(visible_in("AlphaFlux", "AlphaFlux"));
        assert!(!visible_in("AlphaFlux", "Patriot"));
        assert!(!visible_in("AlphaFlux", ""));
    }

    #[test]
    fn labels_read_plainly() {
        assert_eq!(scope_label("", "Shared", "Project"), "Shared");
        assert_eq!(
            scope_label("AlphaFlux", "Shared", "Project"),
            "Project: AlphaFlux"
        );
    }
}

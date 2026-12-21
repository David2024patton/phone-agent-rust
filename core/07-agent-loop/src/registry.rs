//! The tool registry seam. Phase 5 ships with no tools
//! connected (tools land in Phase 6), so the only registry
//! here is the empty one, and its answer is honest: the
//! call could not run, said plainly, as an error result
//! the model can read and work around.

/// The text every call gets while no tools are connected.
pub const NO_TOOLS_TEXT: &str = "No tools are connected yet, so this call could not run. Answer with what you already know, and say plainly that the tool is not available if it matters.";

/// What one tool call came back with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutcome {
    /// The result text, fed back to the model as the tool
    /// message content.
    pub text: String,
    /// True when the call failed.
    pub is_error: bool,
}

/// A registry the session resolves tool calls through.
pub trait ToolRegistry {
    /// Look up one tool by name and run it, or report why
    /// it could not run.
    fn lookup(&self, name: &str) -> ToolOutcome;
}

/// The Phase 5 registry: no tools are connected, so every
/// lookup returns the honest no-tools result.
pub struct EmptyRegistry;

impl ToolRegistry for EmptyRegistry {
    fn lookup(&self, _name: &str) -> ToolOutcome {
        ToolOutcome {
            text: NO_TOOLS_TEXT.to_owned(),
            is_error: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_registry_answers_honestly_for_any_name() {
        let r = EmptyRegistry;
        let out = r.lookup("read_file");
        assert!(out.is_error);
        assert_eq!(out.text, NO_TOOLS_TEXT);
        assert!(out.text.contains("No tools are connected yet"));
    }
}

//! Diagnostics and telemetry names. Counts and event
//! names only: never file contents, tokens, or values.

pub const EVENT_EXPLORE: &str = "envdiag.codegraph_explore";
pub const EVENT_NODE: &str = "envdiag.codegraph_node";
pub const EVENT_IMPACT: &str = "envdiag.codegraph_impact";
pub const EVENT_AFFECTED: &str = "envdiag.codegraph_affected";
pub const EVENT_SYNC: &str = "envdiag.codegraph_sync";
pub const EVENT_LSP: &str = "envdiag.lsp";
pub const EVENT_PLUGINS: &str = "envdiag.plugins";
pub const EVENT_DOCTOR: &str = "envdiag.doctor";
pub const EVENT_ENV_STATUS: &str = "envdiag.env_status";
pub const EVENT_REFUSED: &str = "envdiag.refused";

pub fn note(tool: &str, count: usize) -> String {
    format!("envdiag: {tool} ran, {count} result rows")
}
pub fn refused_note(reason: &str) -> String {
    format!("envdiag: call refused, {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_carry_counts_only() {
        assert_eq!(note("doctor", 4), "envdiag: doctor ran, 4 result rows");
        assert!(refused_note("the master switch is off").contains("refused"));
    }
}

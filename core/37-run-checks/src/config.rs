//! Named limits for the run checks.
//!
//! Nothing in this crate is hard coded at a call site:
//! every limit lives here as a named constant with a
//! default, and a caller that needs different values
//! passes a [`CheckConfig`] built from these defaults.
//! The engine limits carry the Critic Workbench spec
//! defaults (spec section 6.2); the app caps bound what
//! one on-device check run may read and keep.

use crate::types::EngineConfig;

/// Default cap on a compiled regex, in bytes (engine spec
/// default). The regex crate runs in linear time, so this
/// bounds compile memory, not run time.
pub const DEFAULT_REGEX_SIZE_LIMIT_BYTES: usize = 64 * 1024;

/// Default cap on findings from one rule across a whole
/// run (engine spec default).
pub const DEFAULT_MAX_MATCHES_PER_RULE: usize = 20;

/// Default cap on findings from one rule in one file
/// (engine spec default).
pub const DEFAULT_MAX_MATCHES_PER_FILE: usize = 5;

/// Default node visit budget per file for the ast_taint
/// primitive (engine spec default). A file whose parse
/// tree exceeds it is refused with a named reason instead
/// of being walked without bound.
pub const DEFAULT_MAX_AST_NODES_PER_FILE: usize = 200_000;

/// App cap: the most files one check run evaluates. A Code
/// run touches a handful of files; 256 leaves generous
/// headroom while keeping a runaway change set from
/// scanning without bound on the phone.
pub const DEFAULT_MAX_FILES_PER_RUN: usize = 256;

/// App cap: the most content bytes read from one file.
/// One mebibyte covers any source file a run should be
/// checking; larger files are truncated at this many
/// bytes on a character boundary before evaluation.
pub const DEFAULT_MAX_FILE_BYTES: usize = 1024 * 1024;

/// App cap: the most findings kept in the run record.
/// Counts in the report always cover every finding; this
/// cap only bounds the finding list stored with the run,
/// so a noisy run cannot bloat the record.
pub const DEFAULT_MAX_FINDINGS_IN_RECORD: usize = 200;

/// The full set of limits for one check run: the engine
/// limits plus the app caps. `Default` resolves every
/// field to the named constants above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckConfig {
    /// See [`DEFAULT_REGEX_SIZE_LIMIT_BYTES`].
    pub regex_size_limit_bytes: usize,
    /// See [`DEFAULT_MAX_MATCHES_PER_RULE`].
    pub max_matches_per_rule: usize,
    /// See [`DEFAULT_MAX_MATCHES_PER_FILE`].
    pub max_matches_per_file: usize,
    /// See [`DEFAULT_MAX_AST_NODES_PER_FILE`].
    pub max_ast_nodes_per_file: usize,
    /// See [`DEFAULT_MAX_FILES_PER_RUN`].
    pub max_files_per_run: usize,
    /// See [`DEFAULT_MAX_FILE_BYTES`].
    pub max_file_bytes: usize,
    /// See [`DEFAULT_MAX_FINDINGS_IN_RECORD`].
    pub max_findings_in_record: usize,
}

impl Default for CheckConfig {
    fn default() -> Self {
        CheckConfig {
            regex_size_limit_bytes: DEFAULT_REGEX_SIZE_LIMIT_BYTES,
            max_matches_per_rule: DEFAULT_MAX_MATCHES_PER_RULE,
            max_matches_per_file: DEFAULT_MAX_MATCHES_PER_FILE,
            max_ast_nodes_per_file: DEFAULT_MAX_AST_NODES_PER_FILE,
            max_files_per_run: DEFAULT_MAX_FILES_PER_RUN,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_findings_in_record: DEFAULT_MAX_FINDINGS_IN_RECORD,
        }
    }
}

impl CheckConfig {
    /// The engine half of these limits, in the shape
    /// [`crate::evaluate`] consumes.
    pub fn engine_config(&self) -> EngineConfig {
        EngineConfig {
            regex_size_limit_bytes: Some(self.regex_size_limit_bytes),
            max_matches_per_rule: Some(self.max_matches_per_rule),
            max_matches_per_file: Some(self.max_matches_per_file),
            max_ast_nodes_per_file: Some(self.max_ast_nodes_per_file),
        }
    }
}

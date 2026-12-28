//! Named bounds for the reasoning mapping evaluator.
//!
//! Every limit the evaluator enforces lives here as a named
//! constant, never as a literal buried in the parser, the
//! evaluator, or the converter. The values are the original
//! bounds, from the original design's `llm/ReasoningMapping.kt`
//! (the CelOptions block and the evaluate/convert checks).
//! A caller that needs different limits passes a [`Bounds`]
//! with the fields it wants changed; the defaults are these
//! constants, and the release that wires this crate into the
//! app (the custom reasoning editor) feeds the matching
//! core/01-config settings (`thinking_mapping_max_chars`,
//! `thinking_mapping_result_max_chars`,
//! `thinking_mapping_max_depth`,
//! `thinking_mapping_error_max_chars`) into a `Bounds`.
//!
//! Two of the original's bounds, the comprehension iteration
//! cap and the regex program size cap, have no feature to bite
//! on in this crate: the bounded subset (see the crate docs)
//! has no comprehensions and no regex function, so no
//! expression in the language can approach either limit. The
//! constants are named here anyway, so the bound set stays
//! complete and any future extension that adds one of those
//! features wires its cap from the same place.

/// Longest mapping expression, in Unicode code points
/// (the original's `maxExpressionCodePointSize`).
pub const MAX_EXPRESSION_CHARS: usize = 8_192;

/// Longest mapping expression, in UTF-16 code units. The
/// original checks this too: its program cache gate reads
/// Kotlin `String.length`, which counts UTF-16 units. An
/// expression must pass both length checks, exactly as in
/// the original.
pub const MAX_EXPRESSION_UTF16_UNITS: usize = 8_192;

/// Deepest parser nesting. One step of depth is charged for
/// each nested expression position the parser descends into:
/// a parenthesized expression, a ternary branch, a list
/// element, a map key or value, an index operand, a call
/// argument, or a unary operand. Flat operator chains are
/// parsed in a loop and charge no depth, so depth measures
/// nesting, not length (the original's
/// `maxParseRecursionDepth`).
pub const MAX_PARSE_DEPTH: usize = 64;

/// Most AST nodes one expression may parse into. Every
/// literal, identifier, operator application, ternary, list,
/// map, index, selection, and call counts as one node, plus
/// its children counted as their own nodes (a map's keys and
/// values are nodes; the entry itself is not an extra node).
/// The original's `maxParseExpressionNodeCount`.
pub const MAX_PARSE_NODES: usize = 2_048;

/// Most iterations any one comprehension may run. The
/// subset has no comprehensions, so this is enforced by
/// construction; it is named for the extension that adds
/// them (the original's `comprehensionMaxIterations`).
pub const MAX_COMPREHENSION_ITERATIONS: usize = 1_000;

/// Largest compiled regex program. The subset has no regex
/// function, so this is enforced by construction; it is
/// named for the extension that adds one (the original's
/// `maxRegexProgramSize`).
pub const MAX_REGEX_PROGRAM_SIZE: usize = 1_000;

/// Most entries in the compiled-program cache. Access
/// ordered: the eldest entry is evicted when a new program
/// would take the cache past this size.
pub const PROGRAM_CACHE_CAPACITY: usize = 16;

/// Longest serialized mapping result, in UTF-16 code units
/// of its compact JSON form (the original reads Kotlin
/// `String.length` on the result object).
pub const MAX_RESULT_CHARS: usize = 32_768;

/// Deepest JSON nesting a mapping result may convert into.
/// The converter charges one step per nesting level below
/// the result value itself, matching the depth parameter of
/// the original's `toJson`: a scalar inside 32 maps sits at
/// depth 32 and passes; one inside 33 maps sits at depth 33
/// and is refused.
pub const MAX_RESULT_DEPTH: usize = 32;

/// Longest inner error message that reaches the user. The
/// surfaced error is the prefix `Reasoning mapping: ` plus
/// the inner message cut to this many characters.
pub const MAX_ERROR_CHARS: usize = 500;

/// The bounds one evaluation runs under. `Bounds::default()`
/// is the named constants above; tests and future settings
/// wiring override individual fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// See [`MAX_EXPRESSION_CHARS`].
    pub max_expression_chars: usize,
    /// See [`MAX_EXPRESSION_UTF16_UNITS`].
    pub max_expression_utf16_units: usize,
    /// See [`MAX_PARSE_DEPTH`].
    pub max_parse_depth: usize,
    /// See [`MAX_PARSE_NODES`].
    pub max_parse_nodes: usize,
    /// See [`MAX_RESULT_CHARS`].
    pub max_result_chars: usize,
    /// See [`MAX_RESULT_DEPTH`].
    pub max_result_depth: usize,
    /// See [`MAX_ERROR_CHARS`].
    pub max_error_chars: usize,
    /// See [`PROGRAM_CACHE_CAPACITY`].
    pub program_cache_capacity: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds {
            max_expression_chars: MAX_EXPRESSION_CHARS,
            max_expression_utf16_units: MAX_EXPRESSION_UTF16_UNITS,
            max_parse_depth: MAX_PARSE_DEPTH,
            max_parse_nodes: MAX_PARSE_NODES,
            max_result_chars: MAX_RESULT_CHARS,
            max_result_depth: MAX_RESULT_DEPTH,
            max_error_chars: MAX_ERROR_CHARS,
            program_cache_capacity: PROGRAM_CACHE_CAPACITY,
        }
    }
}

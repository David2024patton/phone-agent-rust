//! The parsed expression tree.
//!
//! One node per construct in the bounded subset. The parser
//! counts these nodes as it builds them and refuses past
//! the node bound, so a tree that exists is always inside
//! the bound. Evaluation walks this tree exactly once per
//! node (branches not taken are not walked), so evaluation
//! work is bounded by the node count by construction.

use crate::value::Value;

/// Binary operators in the subset, at every precedence the
/// parser honors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

/// Unary operators in the subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
}

/// One expression node.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A literal scalar: null, bool, int, uint, double,
    /// string, or bytes.
    Literal(Value),
    /// The one bound variable, `reasoningLevel`. The parser
    /// refuses any other identifier, matching the original's
    /// compile against an environment declaring only that
    /// variable.
    ReasoningLevel,
    /// `[a, b, ...]`
    List(Vec<Expr>),
    /// `{key: value, ...}`; keys are expressions, as in CEL.
    Map(Vec<(Expr, Expr)>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// `cond ? then : else`
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `target[index]`
    Index(Box<Expr>, Box<Expr>),
    /// `target.field`, the map field selection spelling of
    /// `target["field"]`.
    Select(Box<Expr>, String),
    /// A function call. `target` is set for method spelling
    /// (`x.f(args)`), unset for plain spelling (`f(args)`).
    Call {
        name: String,
        target: Option<Box<Expr>>,
        args: Vec<Expr>,
    },
}

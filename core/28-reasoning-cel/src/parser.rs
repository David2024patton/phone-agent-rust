//! The parser: tokens to an [`Expr`] tree, with the parse
//! bounds enforced as it builds.
//!
//! Recursive descent with precedence climbing for the
//! binary operators. Two bounds are charged while parsing:
//!
//! - Depth: descending into a nested expression position
//!   (parentheses, a ternary branch, a list element, a map
//!   key or value, an index operand, a call argument, a
//!   unary operand) charges one step, and parsing refuses
//!   past `max_parse_depth`. Flat operator chains are
//!   parsed in loops at one depth, so depth measures
//!   nesting, never length, and the parser's own stack use
//!   stays within a small multiple of the depth bound: a
//!   hostile expression is refused long before it can lean
//!   on the stack.
//! - Nodes: every constructed node charges one against
//!   `max_parse_nodes`.
//!
//! Only the name `reasoningLevel` resolves; any other
//! identifier is refused, matching the original compiling
//! against an environment that declares only that
//! variable. Only the subset's functions parse: `dyn` and
//! `size` as plain calls, `contains`, `startsWith`,
//! `endsWith`, and `size` as method calls. Anything else
//! (comprehensions, macros, other functions, field
//! selection on anything but a map at run time) is refused
//! here or at evaluation, never evaluated loosely.

use crate::ast::{BinOp, Expr, UnOp};
use crate::config::Bounds;
use crate::error::MappingError;
use crate::lexer::{lex, Token};
use crate::value::Value;

/// Parse a whole expression, or refuse with the reason.
pub fn parse(source: &str, bounds: &Bounds) -> Result<Expr, MappingError> {
    let tokens = lex(source)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        nodes: 0,
        bounds: bounds.clone(),
    };
    let expr = parser.parse_expr(0)?;
    if parser.peek() != &Token::Eof {
        return Err(MappingError::new("Unexpected trailing input."));
    }
    Ok(expr)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    nodes: usize,
    bounds: Bounds,
}

/// Plain-spelling functions in the subset.
const PLAIN_FUNCTIONS: [&str; 2] = ["dyn", "size"];
/// Method-spelling functions in the subset.
const METHOD_FUNCTIONS: [&str; 4] = ["contains", "startsWith", "endsWith", "size"];

impl Parser {
    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn bump(&mut self) -> Token {
        let token = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn expect(&mut self, token: &Token) -> Result<(), MappingError> {
        if self.peek() == token {
            self.pos += 1;
            Ok(())
        } else {
            Err(MappingError::new("Unexpected token."))
        }
    }

    fn count_node(&mut self) -> Result<(), MappingError> {
        self.nodes += 1;
        if self.nodes > self.bounds.max_parse_nodes {
            return Err(MappingError::new("Expression has too many parts."));
        }
        Ok(())
    }

    fn check_depth(&self, depth: usize) -> Result<(), MappingError> {
        if depth > self.bounds.max_parse_depth {
            return Err(MappingError::new("Expression is nested too deeply."));
        }
        Ok(())
    }

    fn parse_expr(&mut self, depth: usize) -> Result<Expr, MappingError> {
        self.check_depth(depth)?;
        self.parse_ternary(depth)
    }

    fn parse_ternary(&mut self, depth: usize) -> Result<Expr, MappingError> {
        let cond = self.parse_binary(depth, 0)?;
        if self.peek() == &Token::Question {
            self.bump();
            let then = self.parse_expr(depth + 1)?;
            self.expect(&Token::Colon)?;
            let els = self.parse_expr(depth + 1)?;
            self.count_node()?;
            return Ok(Expr::Ternary(Box::new(cond), Box::new(then), Box::new(els)));
        }
        Ok(cond)
    }

    /// Precedence, lowest first: `||`, `&&`, comparisons
    /// and `in`, `+ -`, `* / %`. All left associative.
    fn binary_op(token: &Token) -> Option<(BinOp, u8)> {
        Some(match token {
            Token::OrOr => (BinOp::Or, 1),
            Token::AndAnd => (BinOp::And, 2),
            Token::EqEq => (BinOp::Eq, 3),
            Token::NotEq => (BinOp::Ne, 3),
            Token::Lt => (BinOp::Lt, 3),
            Token::Le => (BinOp::Le, 3),
            Token::Gt => (BinOp::Gt, 3),
            Token::Ge => (BinOp::Ge, 3),
            Token::In => (BinOp::In, 3),
            Token::Plus => (BinOp::Add, 4),
            Token::Minus => (BinOp::Sub, 4),
            Token::Star => (BinOp::Mul, 5),
            Token::Slash => (BinOp::Div, 5),
            Token::Percent => (BinOp::Rem, 5),
            _ => return None,
        })
    }

    fn parse_binary(&mut self, depth: usize, min_prec: u8) -> Result<Expr, MappingError> {
        let mut lhs = self.parse_unary(depth)?;
        loop {
            let (op, prec) = match Self::binary_op(self.peek()) {
                Some(pair) if pair.1 >= min_prec => pair,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_binary(depth, prec + 1)?;
            self.count_node()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<Expr, MappingError> {
        match self.peek().clone() {
            Token::Bang => {
                self.bump();
                let inner = self.parse_unary(depth + 1)?;
                self.count_node()?;
                Ok(Expr::Unary(UnOp::Not, Box::new(inner)))
            }
            Token::Minus => {
                self.bump();
                let inner = self.parse_unary(depth + 1)?;
                self.count_node()?;
                Ok(Expr::Unary(UnOp::Neg, Box::new(inner)))
            }
            _ => self.parse_postfix(depth),
        }
    }

    fn parse_postfix(&mut self, depth: usize) -> Result<Expr, MappingError> {
        let mut expr = self.parse_primary(depth)?;
        loop {
            match self.peek().clone() {
                Token::LBracket => {
                    self.bump();
                    let index = self.parse_expr(depth + 1)?;
                    self.expect(&Token::RBracket)?;
                    self.count_node()?;
                    expr = Expr::Index(Box::new(expr), Box::new(index));
                }
                Token::Dot => {
                    self.bump();
                    let name = match self.bump() {
                        Token::Ident(name) => name,
                        _ => return Err(MappingError::new("Expected a field name.")),
                    };
                    if self.peek() == &Token::LParen {
                        self.bump();
                        let args = self.parse_args(depth)?;
                        if !METHOD_FUNCTIONS.contains(&name.as_str()) {
                            return Err(MappingError::new(format!("Unknown function '{name}'.")));
                        }
                        self.count_node()?;
                        expr = Expr::Call {
                            name,
                            target: Some(Box::new(expr)),
                            args,
                        };
                    } else {
                        self.count_node()?;
                        expr = Expr::Select(Box::new(expr), name);
                    }
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    /// Call arguments after the opening paren, through the
    /// closing one. Each argument is a nested position.
    fn parse_args(&mut self, depth: usize) -> Result<Vec<Expr>, MappingError> {
        let mut args = Vec::new();
        if self.peek() == &Token::RParen {
            self.bump();
            return Ok(args);
        }
        loop {
            args.push(self.parse_expr(depth + 1)?);
            match self.bump() {
                Token::Comma => continue,
                Token::RParen => return Ok(args),
                _ => return Err(MappingError::new("Unexpected token.")),
            }
        }
    }

    fn parse_primary(&mut self, depth: usize) -> Result<Expr, MappingError> {
        match self.bump() {
            Token::Null => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Null))
            }
            Token::True => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Bool(true)))
            }
            Token::False => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Bool(false)))
            }
            Token::Int(v) => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Int(v)))
            }
            Token::Uint(v) => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Uint(v)))
            }
            Token::Double(v) => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Double(v)))
            }
            Token::Str(s) => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Str(s)))
            }
            Token::Bytes(b) => {
                self.count_node()?;
                Ok(Expr::Literal(Value::Bytes(b)))
            }
            Token::Ident(name) => {
                if self.peek() == &Token::LParen {
                    self.bump();
                    let args = self.parse_args(depth)?;
                    if !PLAIN_FUNCTIONS.contains(&name.as_str()) {
                        return Err(MappingError::new(format!("Unknown function '{name}'.")));
                    }
                    self.count_node()?;
                    return Ok(Expr::Call {
                        name,
                        target: None,
                        args,
                    });
                }
                if name == "reasoningLevel" {
                    self.count_node()?;
                    Ok(Expr::ReasoningLevel)
                } else {
                    Err(MappingError::new(format!("Unknown name '{name}'.")))
                }
            }
            Token::LParen => {
                let inner = self.parse_expr(depth + 1)?;
                self.expect(&Token::RParen)?;
                Ok(inner)
            }
            Token::LBracket => {
                let mut items = Vec::new();
                if self.peek() == &Token::RBracket {
                    self.bump();
                    self.count_node()?;
                    return Ok(Expr::List(items));
                }
                loop {
                    items.push(self.parse_expr(depth + 1)?);
                    match self.bump() {
                        Token::Comma => continue,
                        Token::RBracket => break,
                        _ => return Err(MappingError::new("Unexpected token.")),
                    }
                }
                self.count_node()?;
                Ok(Expr::List(items))
            }
            Token::LBrace => {
                let mut entries = Vec::new();
                if self.peek() == &Token::RBrace {
                    self.bump();
                    self.count_node()?;
                    return Ok(Expr::Map(entries));
                }
                loop {
                    let key = self.parse_expr(depth + 1)?;
                    self.expect(&Token::Colon)?;
                    let value = self.parse_expr(depth + 1)?;
                    entries.push((key, value));
                    match self.bump() {
                        Token::Comma => continue,
                        Token::RBrace => break,
                        _ => return Err(MappingError::new("Unexpected token.")),
                    }
                }
                self.count_node()?;
                Ok(Expr::Map(entries))
            }
            Token::Eof => Err(MappingError::new("Unexpected end of expression.")),
            _ => Err(MappingError::new("Unexpected token.")),
        }
    }
}

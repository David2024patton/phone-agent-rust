//! The evaluator: walk a parsed tree once and produce a
//! [`Value`].
//!
//! The tree is already inside the parse bounds, branches
//! that are not taken are not walked, and every operation
//! is a single step over values whose sizes trace back to
//! the expression itself, so evaluation always terminates
//! in work proportional to the tree. There are no loops,
//! no recursion over user data beyond the tree's own
//! depth, no clock, no randomness, and exactly one
//! variable in scope: `reasoningLevel`, bound before the
//! walk to the wire form of the level the caller passed.

use crate::ast::{BinOp, Expr, UnOp};
use crate::error::MappingError;
use crate::value::{map_get, Value};

/// Evaluate `expr` with `reasoningLevel` bound to `level`
/// (already wire-normalized by the caller).
pub fn eval(expr: &Expr, level: &str) -> Result<Value, MappingError> {
    match expr {
        Expr::Literal(value) => Ok(value.clone()),
        Expr::ReasoningLevel => Ok(Value::Str(level.to_string())),
        Expr::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(eval(item, level)?);
            }
            Ok(Value::List(out))
        }
        Expr::Map(entries) => {
            let mut out: Vec<(Value, Value)> = Vec::with_capacity(entries.len());
            for (key_expr, value_expr) in entries {
                let key = eval(key_expr, level)?;
                if map_get(&out, &key).is_some() {
                    return Err(MappingError::new("Duplicate map key."));
                }
                let value = eval(value_expr, level)?;
                out.push((key, value));
            }
            Ok(Value::Map(out))
        }
        Expr::Unary(UnOp::Not, inner) => match eval(inner, level)? {
            Value::Bool(b) => Ok(Value::Bool(!b)),
            other => Err(MappingError::new(format!(
                "The '!' operator needs a boolean, not a {}.",
                other.type_name()
            ))),
        },
        Expr::Unary(UnOp::Neg, inner) => match eval(inner, level)? {
            Value::Int(v) => match v.checked_neg() {
                Some(n) => Ok(Value::Int(n)),
                None => Err(range_error()),
            },
            Value::Double(v) => Ok(Value::Double(-v)),
            other => Err(MappingError::new(format!(
                "Unary '-' needs a number, not a {}.",
                other.type_name()
            ))),
        },
        Expr::Binary(op, lhs, rhs) => eval_binary(*op, lhs, rhs, level),
        Expr::Ternary(cond, then, els) => match eval(cond, level)? {
            Value::Bool(true) => eval(then, level),
            Value::Bool(false) => eval(els, level),
            other => Err(MappingError::new(format!(
                "The condition before '?' must be a boolean, not a {}.",
                other.type_name()
            ))),
        },
        Expr::Index(target, index) => {
            let target = eval(target, level)?;
            let index = eval(index, level)?;
            eval_index(&target, &index)
        }
        Expr::Select(target, field) => {
            let target = eval(target, level)?;
            match &target {
                Value::Map(entries) => {
                    let key = Value::Str(field.clone());
                    match map_get(entries, &key) {
                        Some(value) => Ok(value.clone()),
                        None => Err(no_such_key(&key)),
                    }
                }
                other => Err(MappingError::new(format!(
                    "Cannot select a field from a {}.",
                    other.type_name()
                ))),
            }
        }
        Expr::Call { name, target, args } => eval_call(name, target, args, level),
    }
}

fn range_error() -> MappingError {
    MappingError::new("Number is out of range.")
}

fn no_such_key(key: &Value) -> MappingError {
    match key {
        Value::Str(s) => MappingError::new(format!("No such key: '{s}'.")),
        Value::Int(v) => MappingError::new(format!("No such key: {v}.")),
        Value::Uint(v) => MappingError::new(format!("No such key: {v}.")),
        Value::Bool(v) => MappingError::new(format!("No such key: {v}.")),
        other => MappingError::new(format!("No such key of type {}.", other.type_name())),
    }
}

fn eval_index(target: &Value, index: &Value) -> Result<Value, MappingError> {
    match (target, index) {
        (Value::Map(entries), key) => match map_get(entries, key) {
            Some(value) => Ok(value.clone()),
            None => Err(no_such_key(key)),
        },
        (Value::List(items), Value::Int(i)) => {
            if *i < 0 || *i as usize >= items.len() {
                return Err(MappingError::new("List index out of range."));
            }
            Ok(items[*i as usize].clone())
        }
        (Value::List(items), Value::Uint(u)) => {
            if *u as usize >= items.len() {
                return Err(MappingError::new("List index out of range."));
            }
            Ok(items[*u as usize].clone())
        }
        (other, _) => Err(MappingError::new(format!(
            "Cannot index a {}.",
            other.type_name()
        ))),
    }
}

fn eval_binary(op: BinOp, lhs: &Expr, rhs: &Expr, level: &str) -> Result<Value, MappingError> {
    // Logical operators short-circuit: when the left side
    // decides the result, the right side is not evaluated,
    // so its errors do not surface.
    match op {
        BinOp::And => {
            return match eval(lhs, level)? {
                Value::Bool(false) => Ok(Value::Bool(false)),
                Value::Bool(true) => match eval(rhs, level)? {
                    Value::Bool(b) => Ok(Value::Bool(b)),
                    other => Err(bool_error("&&", &other)),
                },
                other => Err(bool_error("&&", &other)),
            };
        }
        BinOp::Or => {
            return match eval(lhs, level)? {
                Value::Bool(true) => Ok(Value::Bool(true)),
                Value::Bool(false) => match eval(rhs, level)? {
                    Value::Bool(b) => Ok(Value::Bool(b)),
                    other => Err(bool_error("||", &other)),
                },
                other => Err(bool_error("||", &other)),
            };
        }
        _ => {}
    }
    let left = eval(lhs, level)?;
    let right = eval(rhs, level)?;
    match op {
        BinOp::Eq => Ok(Value::Bool(left.cel_eq(&right))),
        BinOp::Ne => Ok(Value::Bool(!left.cel_eq(&right))),
        BinOp::In => match &right {
            Value::List(items) => Ok(Value::Bool(items.iter().any(|item| left.cel_eq(item)))),
            Value::Map(entries) => Ok(Value::Bool(map_get(entries, &left).is_some())),
            other => Err(MappingError::new(format!(
                "The 'in' operator needs a list or a map, not a {}.",
                other.type_name()
            ))),
        },
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => compare(op, &left, &right),
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
            arithmetic(op, &left, &right)
        }
        BinOp::And | BinOp::Or => unreachable!("handled above"),
    }
}

fn bool_error(op: &str, value: &Value) -> MappingError {
    MappingError::new(format!(
        "The '{op}' operator needs booleans, not a {}.",
        value.type_name()
    ))
}

fn compare(op: BinOp, left: &Value, right: &Value) -> Result<Value, MappingError> {
    let ord = match (left, right) {
        (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
        (Value::Uint(a), Value::Uint(b)) => a.partial_cmp(b),
        (Value::Double(a), Value::Double(b)) => a.partial_cmp(b),
        (Value::Str(a), Value::Str(b)) => a.partial_cmp(b),
        _ => {
            return Err(MappingError::new(format!(
                "Cannot compare a {} with a {}.",
                left.type_name(),
                right.type_name()
            )))
        }
    };
    // A NaN comparison has no ordering; CEL reads every
    // ordering comparison against NaN as false.
    use std::cmp::Ordering;
    let result = matches!(
        (op, ord),
        (BinOp::Lt, Some(Ordering::Less))
            | (BinOp::Le, Some(Ordering::Less))
            | (BinOp::Le, Some(Ordering::Equal))
            | (BinOp::Gt, Some(Ordering::Greater))
            | (BinOp::Ge, Some(Ordering::Greater))
            | (BinOp::Ge, Some(Ordering::Equal))
    );
    Ok(Value::Bool(result))
}

fn arithmetic(op: BinOp, left: &Value, right: &Value) -> Result<Value, MappingError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => {
            let out = match op {
                BinOp::Add => a.checked_add(*b),
                BinOp::Sub => a.checked_sub(*b),
                BinOp::Mul => a.checked_mul(*b),
                BinOp::Div => {
                    if *b == 0 {
                        return Err(MappingError::new("Division by zero."));
                    }
                    a.checked_div(*b)
                }
                BinOp::Rem => {
                    if *b == 0 {
                        return Err(MappingError::new("Division by zero."));
                    }
                    a.checked_rem(*b)
                }
                _ => unreachable!(),
            };
            match out {
                Some(v) => Ok(Value::Int(v)),
                None => Err(range_error()),
            }
        }
        (Value::Uint(a), Value::Uint(b)) => {
            let out = match op {
                BinOp::Add => a.checked_add(*b),
                BinOp::Sub => a.checked_sub(*b),
                BinOp::Mul => a.checked_mul(*b),
                BinOp::Div => {
                    if *b == 0 {
                        return Err(MappingError::new("Division by zero."));
                    }
                    a.checked_div(*b)
                }
                BinOp::Rem => {
                    if *b == 0 {
                        return Err(MappingError::new("Division by zero."));
                    }
                    a.checked_rem(*b)
                }
                _ => unreachable!(),
            };
            match out {
                Some(v) => Ok(Value::Uint(v)),
                None => Err(range_error()),
            }
        }
        (Value::Double(a), Value::Double(b)) => {
            let out = match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => {
                    if *b == 0.0 {
                        return Err(MappingError::new("Division by zero."));
                    }
                    a / b
                }
                _ => {
                    return Err(MappingError::new(format!(
                        "Operator does not apply to a {} and a {}.",
                        left.type_name(),
                        right.type_name()
                    )))
                }
            };
            Ok(Value::Double(out))
        }
        (Value::Str(a), Value::Str(b)) if op == BinOp::Add => {
            let mut out = a.clone();
            out.push_str(b);
            Ok(Value::Str(out))
        }
        (Value::List(a), Value::List(b)) if op == BinOp::Add => {
            let mut out = a.clone();
            out.extend(b.iter().cloned());
            Ok(Value::List(out))
        }
        _ => Err(MappingError::new(format!(
            "Operator does not apply to a {} and a {}.",
            left.type_name(),
            right.type_name()
        ))),
    }
}

fn eval_call(
    name: &str,
    target: &Option<Box<Expr>>,
    args: &[Expr],
    level: &str,
) -> Result<Value, MappingError> {
    let target_value = match target {
        Some(expr) => Some(eval(expr, level)?),
        None => None,
    };
    let mut values = Vec::with_capacity(args.len());
    for arg in args {
        values.push(eval(arg, level)?);
    }
    match name {
        // dyn is the identity: it exists in the original's
        // inherited expressions to steer the CEL type
        // checker, and steers nothing here.
        "dyn" => {
            if target_value.is_none() && values.len() == 1 {
                Ok(values.into_iter().next().unwrap_or(Value::Null))
            } else {
                Err(MappingError::new("Function 'dyn' takes one argument."))
            }
        }
        "size" => {
            let subject = match (&target_value, values.len()) {
                (Some(v), 0) => v,
                (None, 1) => &values[0],
                _ => return Err(MappingError::new("Function 'size' takes one argument.")),
            };
            match subject {
                // String size counts Unicode code points.
                Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                Value::Bytes(b) => Ok(Value::Int(b.len() as i64)),
                Value::List(items) => Ok(Value::Int(items.len() as i64)),
                Value::Map(entries) => Ok(Value::Int(entries.len() as i64)),
                other => Err(MappingError::new(format!(
                    "Function 'size' does not apply to a {}.",
                    other.type_name()
                ))),
            }
        }
        "contains" | "startsWith" | "endsWith" => {
            let subject = match (&target_value, values.len()) {
                (Some(Value::Str(s)), 1) => s.clone(),
                _ => {
                    return Err(MappingError::new(format!(
                        "Function '{name}' needs a string target and one string argument."
                    )))
                }
            };
            let needle = match &values[0] {
                Value::Str(s) => s.clone(),
                _ => {
                    return Err(MappingError::new(format!(
                        "Function '{name}' needs a string target and one string argument."
                    )))
                }
            };
            Ok(Value::Bool(match name {
                "contains" => subject.contains(&needle),
                "startsWith" => subject.starts_with(&needle),
                _ => subject.ends_with(&needle),
            }))
        }
        _ => Err(MappingError::new(format!("Unknown function '{name}'."))),
    }
}

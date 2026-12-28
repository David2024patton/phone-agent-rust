//! The calculate tool: a hand written recursive descent
//! arithmetic evaluator. No eval, no dependencies.
//!
//! Grammar: numbers, + - * / % and ^ (right associative),
//! parentheses, unary minus, the functions sqrt, abs, floor,
//! ceil, round, min, and max, and the constants pi and e.

use serde_json::Value;

use crate::tools::ChatToolOutcome;

/// Run the calculate tool.
pub fn run(arguments: &Value) -> ChatToolOutcome {
    let Some(expression) = arguments.get("expression").and_then(Value::as_str) else {
        return ChatToolOutcome::error("The calculate tool needs an expression to work out.");
    };
    match evaluate(expression) {
        Ok(value) => ChatToolOutcome::ok(format_result(value)),
        Err(reason) => ChatToolOutcome::error(reason),
    }
}

/// Evaluate one arithmetic expression.
pub fn evaluate(expression: &str) -> Result<f64, String> {
    let mut parser = Parser {
        chars: expression.chars().collect(),
        pos: 0,
    };
    let value = parser.parse_expr()?;
    parser.skip_space();
    if parser.pos != parser.chars.len() {
        return Err("The expression has extra text that could not be read.".to_string());
    }
    if !value.is_finite() {
        return Err("The result is too large to be a number.".to_string());
    }
    Ok(value)
}

/// Format a result without trailing zero noise: whole numbers
/// print as integers, others with up to 10 decimal places.
pub fn format_result(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        let text = format!("{value:.10}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        text.to_string()
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, want: char) -> Result<(), String> {
        self.skip_space();
        if self.bump() == Some(want) {
            Ok(())
        } else {
            Err(format!("The expression is missing a '{want}'."))
        }
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut value = self.parse_term()?;
        loop {
            self.skip_space();
            match self.peek() {
                Some('+') => {
                    self.bump();
                    value += self.parse_term()?;
                }
                Some('-') => {
                    self.bump();
                    value -= self.parse_term()?;
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut value = self.parse_power()?;
        loop {
            self.skip_space();
            match self.peek() {
                Some('*') => {
                    self.bump();
                    value *= self.parse_power()?;
                }
                Some('/') => {
                    self.bump();
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return Err("Division by zero is not allowed.".to_string());
                    }
                    value /= rhs;
                }
                Some('%') => {
                    self.bump();
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return Err("Division by zero is not allowed.".to_string());
                    }
                    value %= rhs;
                }
                _ => return Ok(value),
            }
            if !value.is_finite() {
                return Err("The result is too large to be a number.".to_string());
            }
        }
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        let base = self.parse_unary()?;
        self.skip_space();
        if self.peek() == Some('^') {
            self.bump();
            // Right associative: the exponent is a full power.
            let exponent = self.parse_power()?;
            let value = base.powf(exponent);
            if !value.is_finite() {
                return Err("The result is too large to be a number.".to_string());
            }
            return Ok(value);
        }
        Ok(base)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        self.skip_space();
        match self.peek() {
            Some('-') => {
                self.bump();
                Ok(-self.parse_unary()?)
            }
            Some('+') => {
                self.bump();
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        self.skip_space();
        match self.peek() {
            Some('(') => {
                self.bump();
                let value = self.parse_expr()?;
                self.expect(')')?;
                Ok(value)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.parse_number(),
            Some(c) if c.is_ascii_alphabetic() => self.parse_word(),
            _ => Err("The expression has a spot that could not be read.".to_string()),
        }
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        let start = self.pos;
        let mut seen_dot = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if c == '.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        text.parse::<f64>()
            .map_err(|_| format!("The number {text} could not be read."))
    }

    fn parse_word(&mut self) -> Result<f64, String> {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.pos += 1;
        }
        let word: String = self.chars[start..self.pos].iter().collect();
        match word.as_str() {
            "pi" => return Ok(std::f64::consts::PI),
            "e" => return Ok(std::f64::consts::E),
            _ => {}
        }
        self.skip_space();
        if self.peek() != Some('(') {
            return Err(format!("The name {word} is not known."));
        }
        self.bump();
        let mut args = Vec::new();
        self.skip_space();
        if self.peek() != Some(')') {
            loop {
                args.push(self.parse_expr()?);
                self.skip_space();
                if self.peek() == Some(',') {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(')')?;
        apply_function(&word, &args)
    }
}

fn apply_function(name: &str, args: &[f64]) -> Result<f64, String> {
    let one = |args: &[f64]| -> Result<f64, String> {
        if args.len() == 1 {
            Ok(args[0])
        } else {
            Err(format!("The function {name} takes one number."))
        }
    };
    let value = match name {
        "sqrt" => {
            let x = one(args)?;
            if x < 0.0 {
                return Err(
                    "The square root of a negative number is not a real number.".to_string()
                );
            }
            x.sqrt()
        }
        "abs" => one(args)?.abs(),
        "floor" => one(args)?.floor(),
        "ceil" => one(args)?.ceil(),
        "round" => one(args)?.round(),
        "min" => {
            if args.is_empty() {
                return Err("The function min needs at least one number.".to_string());
            }
            args.iter().copied().fold(f64::INFINITY, f64::min)
        }
        "max" => {
            if args.is_empty() {
                return Err("The function max needs at least one number.".to_string());
            }
            args.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        }
        _ => return Err(format!("The function {name} is not known.")),
    };
    if !value.is_finite() {
        return Err("The result is too large to be a number.".to_string());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(evaluate("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(evaluate("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(evaluate("10 % 3").unwrap(), 1.0);
        assert_eq!(evaluate("7 / 2").unwrap(), 3.5);
        assert_eq!(evaluate("-5 + 3").unwrap(), -2.0);
        assert_eq!(evaluate("--5").unwrap(), 5.0);
    }

    #[test]
    fn power_is_right_associative() {
        assert_eq!(evaluate("2 ^ 3 ^ 2").unwrap(), 512.0);
        assert_eq!(evaluate("2 ^ 10").unwrap(), 1024.0);
    }

    #[test]
    fn functions_and_constants() {
        assert_eq!(evaluate("sqrt(16)").unwrap(), 4.0);
        assert_eq!(evaluate("abs(-3)").unwrap(), 3.0);
        assert_eq!(evaluate("floor(2.7)").unwrap(), 2.0);
        assert_eq!(evaluate("ceil(2.1)").unwrap(), 3.0);
        assert_eq!(evaluate("round(2.5)").unwrap(), 3.0);
        assert_eq!(evaluate("min(4, 2, 9)").unwrap(), 2.0);
        assert_eq!(evaluate("max(4, 2, 9)").unwrap(), 9.0);
        assert!((evaluate("pi").unwrap() - std::f64::consts::PI).abs() < 1e-12);
        assert!((evaluate("e").unwrap() - std::f64::consts::E).abs() < 1e-12);
    }

    #[test]
    fn errors_are_plain_and_never_panic() {
        assert!(evaluate("1 / 0").unwrap_err().contains("zero"));
        assert!(evaluate("1 % 0").unwrap_err().contains("zero"));
        assert!(evaluate("10 ^ 400").is_err());
        assert!(evaluate("hello world").is_err());
        assert!(evaluate("2 +").is_err());
        assert!(evaluate("").is_err());
        assert!(evaluate("sqrt(-1)").is_err());
        assert!(evaluate("(2 + 3").is_err());
    }

    #[test]
    fn result_formatting_has_no_zero_noise() {
        assert_eq!(format_result(14.0), "14");
        assert_eq!(format_result(3.5), "3.5");
        assert_eq!(format_result(0.1 + 0.2), "0.3");
        assert_eq!(format_result(-2.25), "-2.25");
    }

    #[test]
    fn run_tool_shape() {
        let outcome = run(&serde_json::json!({"expression": "6 * 7"}));
        assert_eq!(outcome.text, "42");
        assert!(!outcome.is_error);
        assert_eq!(outcome.proof, "executed");
        let outcome = run(&serde_json::json!({}));
        assert!(outcome.is_error);
    }
}

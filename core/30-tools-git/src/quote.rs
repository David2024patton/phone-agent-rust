//! Shell quoting for git arguments: the original's
//! shellQuote, one single quoted string with embedded
//! single quotes escaped the POSIX way.

/// Quote one value as a single shell word.
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_values_are_single_quoted() {
        assert_eq!(shell_quote("main"), "'main'");
        assert_eq!(shell_quote("*"), "'*'");
        assert_eq!(shell_quote(""), "''");
    }

    #[test]
    fn embedded_quotes_are_escaped() {
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }
}

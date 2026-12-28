//! The one token estimator the whole app uses: four
//! characters per token, rounding up. It counts characters,
//! not bytes, so non-ASCII text is not overcounted.

/// Estimate the token count of `text`: its character count
/// divided by 4, rounding up. Empty text is 0.
pub fn estimate_tokens(text: &str) -> u64 {
    let chars = text.chars().count() as u64;
    chars.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_zero_and_partial_groups_round_up() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("a"), 1);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
        assert_eq!(estimate_tokens("abcdefgh"), 2);
    }

    #[test]
    fn counts_characters_not_bytes() {
        // Four accented characters are 8 bytes in UTF-8 but
        // still one token by the character rule.
        assert_eq!(estimate_tokens("éééé"), 1);
    }
}

//! A tiny HTML tag stripper for work item descriptions.
//!
//! Azure DevOps stores work item descriptions as HTML. The
//! read tools show plain text, so this drops tags and turns
//! the handful of common entities back into characters. It is
//! a stripper, not a parser: anything between `<` and `>` is
//! dropped, and a lone `<` with no closing `>` is dropped too.

/// Remove HTML tags from `input` and decode common entities.
pub(crate) fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::strip_html;

    #[test]
    fn strips_tags_and_keeps_the_words() {
        assert_eq!(
            strip_html("<p>The app <b>crashes</b> on launch.</p>"),
            "The app crashes on launch."
        );
    }

    #[test]
    fn decodes_common_entities() {
        assert_eq!(
            strip_html("<div>Tom &amp; Jerry &lt;3&nbsp;it</div>"),
            "Tom & Jerry <3 it"
        );
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(strip_html("no markup here"), "no markup here");
    }
}

//! NG18: the research and image nudges and the hidden
//! mid-turn notes, in one module. The texts are the
//! original's verbatim (prep note, Gap 18): the ANSWER
//! nudge, the IMAGE nudge, the research read nudge
//! template, and the two hidden notes that ride the
//! model's copy of the newest tool result. The session
//! owns the triggers and the counters' spending; this
//! module owns the words and the pure checks (does this
//! tool result carry an image candidate, does this
//! answer already carry a picture), so each is testable
//! without a session.
//!
//! No text in this module contains an em dash; a test
//! below keeps it that way.

/// The ANSWER nudge, verbatim: appended to the history
/// as a USER message when a reply ends with thinking
/// but no visible answer.
pub const ANSWER_NUDGE: &str = "Your previous reply ended without any visible answer: it was likely cut off mid-generation. Respond now with your actual answer (or the tool calls you intended).";

/// The IMAGE nudge, verbatim: appended as a USER
/// message when an always-images chat's answer carries
/// no picture.
pub const IMAGE_NUDGE: &str = "This chat's image setting is Always, but your answer has no picture. Find a relevant image now: call web_fetch or browser_read with images=true on a relevant page, or use an image the user supplied. Then give the complete answer again with relevant pictures, honoring the user's requested count and choosing inline Markdown, rich components, or both to suit the answer. If no usable image can be found, give the same answer and say so in one short line.";

/// The hidden image reminder, verbatim: one of the
/// notes that can ride the model's copy of the newest
/// tool result in an always-images chat that has found
/// no image yet.
pub const HIDDEN_IMAGE_REMINDER: &str = "This chat shows a picture with every answer and none has been found yet. Before writing the answer, call web_fetch or browser_read with images=true on a relevant page.";

/// The tools whose results can carry an image
/// candidate, by ours' names: the original's
/// IMAGE_SOURCE_TOOLS is {web_search, web_fetch,
/// browser_read}; ours has no browser_read tool and
/// read_url is the fetch equivalent of web_fetch (see
/// DRIFT-0.36.34), so the list is web_search, read_url,
/// and web_fetch.
pub const IMAGE_SOURCE_TOOLS: &[&str] = &["web_search", "read_url", "web_fetch"];

/// The RESEARCH nudge for one retracted draft,
/// verbatim from the original's template: the pages
/// read so far, the depth's display name (lowercase,
/// underscores as spaces), and the minimum the depth
/// asks for.
pub fn research_read_nudge(pages_read: u64, depth_display: &str, minimum: u64) -> String {
    format!(
        "You have read {pages_read} page(s) with web_fetch, but this turn's {depth_display} level asks for at least {minimum} sources read before answering. Open the most relevant result pages with web_fetch, use their actual content, then answer with inline citations."
    )
}

/// The hidden research note, verbatim: rides the
/// model's copy of the newest tool result while the
/// turn owes reading.
pub fn hidden_research_note(min_reads: u64, pages_read: u64) -> String {
    format!(
        "This turn's research level needs at least {min_reads} pages read before the answer; {pages_read} so far. Keep reading (passages returned by web_search count) and write the answer only after that."
    )
}

/// Wrap one or more hidden notes in the original's
/// carriage: appended to the model's copy of the
/// newest tool result, after the result text itself,
/// as a bracketed harness note. The stored and
/// on-screen copies of the result never gain this.
pub fn wrap_hidden_notes(notes: &[String]) -> String {
    format!(
        "\n\n[Harness note for you, not the user: {}]",
        notes.join(" ")
    )
}

/// True when a tool result's output carries an image
/// candidate: a page-image marker, a display_url, or
/// an attached image, the markers the original checks.
pub fn has_image_candidate(result: &str) -> bool {
    result.contains("[page-image")
        || result.contains("display_url")
        || result.contains("image_attached")
}

/// True when an answer already carries a picture, in
/// any of the forms the original counts: a Markdown
/// image, a bare image URL on its own line, or a
/// gallery or profile component image. Ours has no
/// component renderer (see DRIFT-0.36.35), so the
/// component check covers the marker forms only.
pub fn answer_has_image(text: &str) -> bool {
    markdown_image(text) || bare_image_url_line(text) || component_image(text)
}

/// A Markdown image: ![alt](url).
fn markdown_image(text: &str) -> bool {
    text.contains("![") && text.contains("](")
}

/// A bare image URL standing on its own line: the
/// whole trimmed line is one http(s) URL whose path
/// ends in an image extension, query string aside.
fn bare_image_url_line(text: &str) -> bool {
    const EXTENSIONS: [&str; 7] = [".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp", ".svg"];
    text.lines().any(|line| {
        let line = line.trim();
        if !(line.starts_with("http://") || line.starts_with("https://")) {
            return false;
        }
        if line.chars().any(char::is_whitespace) {
            return false;
        }
        let path = line.split(['?', '#']).next().unwrap_or(line);
        let lower = path.to_ascii_lowercase();
        EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
    })
}

/// A gallery or profile component carrying an image,
/// by marker form.
fn component_image(text: &str) -> bool {
    text.contains("[gallery")
        || text.contains("[profile")
        || text.contains("\"type\": \"image\"")
        || text.contains("\"type\":\"image\"")
}

/// The per-turn nudge counters. A run is one turn, so
/// a fresh session starts from zero, the way the
/// original's counters reset each turn. Each cap is a
/// named setting (nudge_max_answer, nudge_max_research,
/// nudge_max_image, nudge_max_image_reminders_per_turn);
/// the counters only count.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NudgeCounters {
    /// ANSWER nudges spent this turn.
    pub answer: u64,
    /// RESEARCH nudges spent this turn.
    pub research: u64,
    /// IMAGE nudges spent this turn.
    pub image: u64,
    /// Hidden image reminders appended this turn.
    pub image_reminders: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_verbatim() {
        assert_eq!(
            ANSWER_NUDGE,
            "Your previous reply ended without any visible answer: it was likely cut off mid-generation. Respond now with your actual answer (or the tool calls you intended)."
        );
        assert!(IMAGE_NUDGE
            .starts_with("This chat's image setting is Always, but your answer has no picture."));
        assert!(IMAGE_NUDGE.ends_with("say so in one short line."));
        assert_eq!(
            research_read_nudge(0, "deep research", 5),
            "You have read 0 page(s) with web_fetch, but this turn's deep research level asks for at least 5 sources read before answering. Open the most relevant result pages with web_fetch, use their actual content, then answer with inline citations."
        );
        assert_eq!(
            hidden_research_note(5, 1),
            "This turn's research level needs at least 5 pages read before the answer; 1 so far. Keep reading (passages returned by web_search count) and write the answer only after that."
        );
        assert_eq!(
            HIDDEN_IMAGE_REMINDER,
            "This chat shows a picture with every answer and none has been found yet. Before writing the answer, call web_fetch or browser_read with images=true on a relevant page."
        );
    }

    #[test]
    fn wrapper_joins_notes_with_a_single_space() {
        let wrapped = wrap_hidden_notes(&["one.".to_owned(), "two.".to_owned()]);
        assert_eq!(
            wrapped,
            "\n\n[Harness note for you, not the user: one. two.]"
        );
    }

    #[test]
    fn image_candidate_markers() {
        assert!(has_image_candidate("results [page-image 1: cat]"));
        assert!(has_image_candidate(
            "{\"display_url\": \"https://x/y.png\"}"
        ));
        assert!(has_image_candidate("image_attached: true"));
        assert!(!has_image_candidate("plain text results, no pictures"));
    }

    #[test]
    fn answer_image_detectors() {
        assert!(answer_has_image("Look: ![a cat](https://x/cat.png)"));
        assert!(answer_has_image(
            "Here it is:\nhttps://x.example/cat.JPG\nNice."
        ));
        assert!(answer_has_image("https://x.example/cat.webp?w=200"));
        assert!(answer_has_image("[gallery: cats]"));
        assert!(!answer_has_image("A plain answer with no picture."));
        assert!(!answer_has_image(
            "A link [to a page](https://x.example/page)"
        ));
        assert!(!answer_has_image("Visit https://x.example/page.html today"));
    }

    #[test]
    fn no_em_dashes_in_any_text() {
        let em_dash = '\u{2014}';
        assert!(!ANSWER_NUDGE.contains(em_dash));
        assert!(!IMAGE_NUDGE.contains(em_dash));
        assert!(!HIDDEN_IMAGE_REMINDER.contains(em_dash));
        assert!(!research_read_nudge(1, "deep research", 5).contains(em_dash));
        assert!(!hidden_research_note(5, 1).contains(em_dash));
    }
}

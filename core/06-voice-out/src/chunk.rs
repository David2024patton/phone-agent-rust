//! Speech chunking: splits reply text into pieces a speech
//! engine can start on quickly and then stream.
//!
//! Sentence-aware: boundaries are `.`, `!`, `?`, and line
//! breaks. The first chunk is capped at `first_chunk_chars`
//! (cut at the last sentence or word boundary that fits) so
//! the first sound comes fast, the Jarvis pattern. Later
//! chunks are capped at `max_chunk_chars` and packed from
//! whole sentences where they fit. A single sentence longer
//! than a cap is cut at word boundaries (a hard character
//! cut only when one word alone overflows the cap). No
//! chunk is ever empty, and empty input gives no chunks.
//! All caps count characters, not bytes.

/// Split `text` into speech chunks under the first and
/// later caps described above.
pub fn chunk_for_speech(
    text: &str,
    first_chunk_chars: usize,
    max_chunk_chars: usize,
) -> Vec<String> {
    let max_cap = max_chunk_chars.max(1);
    let first_cap = if first_chunk_chars == 0 {
        max_cap
    } else {
        first_chunk_chars
    };
    let cap_for = |chunk_index: usize| {
        if chunk_index == 0 {
            first_cap
        } else {
            max_cap
        }
    };

    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    for sentence in split_sentences(text) {
        let mut rest = sentence;
        loop {
            let cap = cap_for(chunks.len());
            if current.is_empty() {
                if char_len(&rest) <= cap {
                    current = rest;
                    break;
                }
                // One sentence overflows this chunk on its
                // own: cut a piece at a word boundary and
                // carry the remainder forward.
                let (piece, tail) = cut_at_word_boundary(&rest, cap);
                chunks.push(piece);
                rest = tail;
            } else if char_len(&current) + 1 + char_len(&rest) <= cap {
                current.push(' ');
                current.push_str(&rest);
                break;
            } else {
                chunks.push(std::mem::take(&mut current));
            }
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// Split into sentences. A sentence keeps its ending
/// punctuation; a line break also ends a sentence and is
/// not kept. Sentences are trimmed and empties dropped.
fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '\n' || *c == '\r' {
            push_sentence(&mut sentences, &mut current);
            continue;
        }
        current.push(*c);
        if matches!(c, '.' | '!' | '?') {
            // A boundary only when what follows is a space
            // or the end, so "3.14" and "e.g." mid-word do
            // not split. (A trailing space after "e.g."
            // still splits; speech does not care.)
            let next = chars.get(i + 1);
            if next.is_none() || next.is_some_and(|n| n.is_whitespace()) {
                push_sentence(&mut sentences, &mut current);
            }
        }
    }
    push_sentence(&mut sentences, &mut current);
    sentences
}

fn push_sentence(sentences: &mut Vec<String>, current: &mut String) {
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        sentences.push(trimmed.to_owned());
    }
    current.clear();
}

/// Cut `text` to at most `cap_chars` characters at the
/// last word boundary that fits, returning the piece and
/// the trimmed remainder. With no word boundary inside the
/// cap, the cut is a hard character cut.
fn cut_at_word_boundary(text: &str, cap_chars: usize) -> (String, String) {
    let head: String = text.chars().take(cap_chars).collect();
    if char_len(text) <= cap_chars {
        return (head, String::new());
    }
    if let Some(at) = head.rfind(' ') {
        if at > 0 {
            let piece = head[..at].trim_end().to_owned();
            let rest = text[at..].trim_start().to_owned();
            return (piece, rest);
        }
    }
    let rest: String = text.chars().skip(cap_chars).collect();
    (head, rest.trim_start().to_owned())
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_gives_no_chunks() {
        assert!(chunk_for_speech("", 60, 240).is_empty());
        assert!(chunk_for_speech("   \n  ", 60, 240).is_empty());
    }

    #[test]
    fn short_text_is_one_chunk() {
        assert_eq!(
            chunk_for_speech("The answer is forty two.", 60, 240),
            vec!["The answer is forty two.".to_owned()]
        );
    }

    #[test]
    fn sentences_pack_into_later_chunks() {
        // First cap 20 takes the first sentence alone;
        // later cap 40 packs two short sentences together.
        let text = "One is here. Two is here. Three is here. Four is here.";
        let chunks = chunk_for_speech(text, 20, 40);
        assert_eq!(
            chunks,
            vec![
                "One is here.".to_owned(),
                "Two is here. Three is here.".to_owned(),
                "Four is here.".to_owned(),
            ]
        );
    }

    #[test]
    fn chunk_sizes_are_respected() {
        let text = "Alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima mike november oscar papa quebec romeo sierra tango.";
        let chunks = chunk_for_speech(text, 30, 50);
        assert!(chunks.len() > 2, "chunks: {chunks:?}");
        assert!(char_len(&chunks[0]) <= 30, "first: {}", chunks[0]);
        for chunk in &chunks[1..] {
            assert!(char_len(chunk) <= 50, "chunk: {chunk}");
        }
        for chunk in &chunks {
            assert!(!chunk.trim().is_empty());
        }
    }

    #[test]
    fn first_chunk_is_shorter_than_the_rest_on_a_long_reply() {
        let sentence = "This is a sentence with a fair number of words in it.";
        let text = [sentence; 8].join(" ");
        let chunks = chunk_for_speech(&text, 60, 240);
        assert!(chunks.len() >= 2, "chunks: {chunks:?}");
        assert!(char_len(&chunks[0]) <= 60);
        assert!(char_len(&chunks[1]) > char_len(&chunks[0]));
    }

    #[test]
    fn over_long_sentence_is_cut_at_word_boundaries() {
        let text = "word ".repeat(30).trim_end().to_owned();
        let chunks = chunk_for_speech(&text, 25, 25);
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(char_len(chunk) <= 25, "chunk: {chunk}");
            // No chunk starts or ends mid-word.
            assert!(!chunk.starts_with(' '));
            assert!(!chunk.ends_with(' '));
        }
        // Nothing is lost: the chunks rejoin to the input.
        assert_eq!(chunks.join(" "), text);
    }

    #[test]
    fn line_breaks_are_sentence_boundaries() {
        let chunks = chunk_for_speech("First line here\nSecond line here", 240, 240);
        assert_eq!(chunks, vec!["First line here Second line here".to_owned()]);
        let chunks = chunk_for_speech("First line here\nSecond line here", 16, 240);
        assert_eq!(chunks[0], "First line here");
        assert_eq!(chunks[1], "Second line here");
    }

    #[test]
    fn decimal_points_do_not_split_sentences() {
        let chunks = chunk_for_speech("Pi is 3.14 roughly. Done.", 240, 240);
        assert_eq!(chunks, vec!["Pi is 3.14 roughly. Done.".to_owned()]);
    }
}

//! Streaming filter that hides the model's think block.
//!
//! Port of ThinkFilter.java from the 0.6.0 app, with one
//! deliberate, evidence-driven change: the filter works on raw
//! bytes, not decoded text. Token pieces can split a multi-byte
//! UTF-8 character across two pieces, and any consumer that
//! decodes piece by piece corrupts those characters into
//! replacement glyphs (measured on the host smoke: 32 replacement
//! characters in one short reply decoded per piece, zero when the
//! same stream was decoded whole). So the filter holds back a
//! trailing incomplete UTF-8 sequence and only emits bytes that
//! decode cleanly on their own; the tags are ASCII, so byte-level
//! matching loses nothing.
//!
//! Tag handling matches the Java exactly: pieces can split the
//! `<think>` and `</think>` tags across calls, so a small tail of
//! unprocessed bytes is always held back until it is safe.

/// The opening tag that starts a hidden think block.
const OPEN: &[u8] = b"<think>";
/// The closing tag that ends a hidden think block.
const CLOSE: &[u8] = b"</think>";

/// Stateful filter for one generation. Feed pieces as they stream
/// in; each call returns the answer bytes that became visible.
#[derive(Debug, Default)]
pub struct ThinkFilter {
    buf: Vec<u8>,
    /// A trailing incomplete UTF-8 sequence from the last emitted
    /// chunk, prepended to the next chunk before it goes out.
    pending: Vec<u8>,
    in_think: bool,
    ever_thought: bool,
    /// Bytes of think-block content dropped so far (the
    /// tags themselves are not counted). A length only:
    /// the text is never kept, so a caller can size an
    /// honest estimate of the thinking without ever
    /// holding the thinking itself.
    thought_bytes: usize,
}

impl ThinkFilter {
    /// A fresh filter, not inside a think block.
    pub fn new() -> Self {
        Self::default()
    }

    /// Start the stream already inside a think block. This is
    /// the prefill case (R3b): when the rendered prompt itself
    /// ends with an opening think tag, the model continues
    /// inside the block and only the closing tag appears in
    /// the stream. The original's bridge detects the same
    /// shape on its rendered prompt and tells its UI through
    /// a thinking_prefill event; here the filter simply
    /// starts in the state the stream is really in.
    pub fn start_in_thought(&mut self) {
        self.in_think = true;
        self.ever_thought = true;
    }

    /// True while the stream is inside a think block.
    pub fn is_thinking(&self) -> bool {
        self.in_think
    }

    /// True if any think block was seen during this generation.
    pub fn ever_thought(&self) -> bool {
        self.ever_thought
    }

    /// Bytes of think-block content dropped so far, tags
    /// excluded. See the field note: a length, never text.
    pub fn thought_bytes(&self) -> usize {
        self.thought_bytes
    }

    /// Feed one streamed piece (raw bytes). Returns answer bytes
    /// that became visible (possibly empty). The returned bytes
    /// never end inside a multi-byte character, so the caller can
    /// decode each return value on its own.
    pub fn feed(&mut self, piece: &[u8]) -> Vec<u8> {
        self.buf.extend_from_slice(piece);
        let mut visible: Vec<u8> = Vec::new();
        loop {
            if !self.in_think {
                if let Some(idx) = find_subslice(&self.buf, OPEN) {
                    visible.extend_from_slice(&self.buf[..idx]);
                    self.buf.drain(..idx + OPEN.len());
                    self.in_think = true;
                    self.ever_thought = true;
                } else if self.buf.len() > OPEN.len() {
                    // Emit all but a tail that could be the start of
                    // a split opening tag.
                    let emit = self.buf.len() - OPEN.len();
                    visible.extend_from_slice(&self.buf[..emit]);
                    self.buf.drain(..emit);
                } else {
                    break;
                }
            } else if let Some(idx) = find_subslice(&self.buf, CLOSE) {
                self.thought_bytes += idx;
                self.buf.drain(..idx + CLOSE.len());
                self.in_think = false;
            } else if self.buf.len() > CLOSE.len() {
                // Drop all but a tail that could be the start of a
                // split closing tag.
                let cut = self.buf.len() - CLOSE.len();
                self.thought_bytes += cut;
                self.buf.drain(..cut);
            } else {
                break;
            }
        }
        // Join the held incomplete sequence from last time, then
        // hold back this chunk's own incomplete tail.
        self.pending.extend_from_slice(&visible);
        let cut = valid_prefix_len(&self.pending);
        let out: Vec<u8> = self.pending.drain(..cut).collect();
        out
    }

    /// End of stream: whatever is left counts only if we are not
    /// inside a think block. Includes any held incomplete bytes;
    /// at end of stream the caller decodes them as-is.
    pub fn flush(&mut self) -> Vec<u8> {
        let mut out = std::mem::take(&mut self.pending);
        if !self.in_think {
            out.extend_from_slice(&self.buf);
        } else {
            // A think block the stream ended inside: its
            // remaining bytes are thought content too.
            self.thought_bytes += self.buf.len();
        }
        self.buf.clear();
        out
    }
}

/// Index of the first occurrence of `needle` in `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Length of the longest prefix of `bytes` that is valid UTF-8
/// and does not end inside a multi-byte character. A genuinely
/// invalid byte (not just an incomplete tail) counts as
/// pass-through: the whole input is returned, and the caller's
/// decoder will replace the bad byte, which is the honest
/// end-of-the-line behavior for corrupt data.
fn valid_prefix_len(bytes: &[u8]) -> usize {
    match std::str::from_utf8(bytes) {
        Ok(_) => bytes.len(),
        Err(e) => match e.error_len() {
            None => e.valid_up_to(),
            Some(_) => bytes.len(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pieces: &[&[u8]]) -> (String, bool) {
        let mut f = ThinkFilter::new();
        let mut out: Vec<u8> = Vec::new();
        for piece in pieces {
            out.extend_from_slice(&f.feed(piece));
        }
        out.extend_from_slice(&f.flush());
        (
            String::from_utf8(out).expect("filter output must be valid UTF-8"),
            f.ever_thought(),
        )
    }

    #[test]
    fn plain_answer_passes_through() {
        let (out, thought) = run(&[b"Hello there."]);
        assert_eq!(out, "Hello there.");
        assert!(!thought);
    }

    #[test]
    fn thought_bytes_count_content_not_tags() {
        // "hidden words" is 12 bytes; the tags add nothing,
        // and a block split across feeds counts whole.
        let mut f = ThinkFilter::new();
        f.feed(b"<think>hidden");
        f.feed(b" words</think>Answer");
        f.flush();
        assert_eq!(f.thought_bytes(), 12);
        // An unclosed block counts what arrived by flush.
        let mut g = ThinkFilter::new();
        g.feed(b"<think>abc");
        g.flush();
        assert_eq!(g.thought_bytes(), 3);
        // No thinking, no count.
        let mut h = ThinkFilter::new();
        h.feed(b"plain");
        h.flush();
        assert_eq!(h.thought_bytes(), 0);
    }

    #[test]
    fn think_block_is_hidden() {
        let (out, thought) = run(&[b"<think>secret reasoning</think>The answer."]);
        assert_eq!(out, "The answer.");
        assert!(thought);
    }

    #[test]
    fn tags_split_across_pieces() {
        let (out, thought) = run(&[b"<thi", b"nk>hidden", b" stuff</th", b"ink>Shown"]);
        assert_eq!(out, "Shown");
        assert!(thought);
    }

    #[test]
    fn answer_before_think_is_kept() {
        let (out, _) = run(&[b"Start. <think>ponder</think> End."]);
        assert_eq!(out, "Start.  End.");
    }

    #[test]
    fn unterminated_think_stays_hidden_at_flush() {
        let mut f = ThinkFilter::new();
        assert!(f.feed(b"<think>never closed").is_empty());
        assert!(f.flush().is_empty());
        assert!(f.is_thinking());
    }

    #[test]
    fn emoji_split_across_pieces_survive() {
        // The grinning face is 4 bytes (f0 9f 98 80). Feed it split
        // in the middle, the way token pieces actually arrive.
        let mut f = ThinkFilter::new();
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(&f.feed(b"Hi \xf0\x9f"));
        out.extend_from_slice(&f.feed(b"\x98\x80 there"));
        out.extend_from_slice(&f.flush());
        assert_eq!(String::from_utf8(out).unwrap(), "Hi \u{1F600} there");
    }

    #[test]
    fn no_feed_ends_inside_a_character() {
        let mut f = ThinkFilter::new();
        for piece in [&b"\xf0"[..], b"\x9f\x98", b"\x80 ok"] {
            let out = f.feed(piece);
            assert!(
                std::str::from_utf8(&out).is_ok(),
                "feed returned bytes that do not decode on their own: {out:?}"
            );
        }
    }

    #[test]
    fn thinking_state_tracks_the_block() {
        let mut f = ThinkFilter::new();
        f.feed(b"<think>still going");
        assert!(f.is_thinking());
        f.feed(b"done</think>");
        assert!(!f.is_thinking());
    }
}

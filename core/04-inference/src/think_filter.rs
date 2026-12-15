//! Streaming filter that hides the model's think block.
//!
//! Port of ThinkFilter.java from the 0.6.0 app, behavior matched
//! exactly: pieces can split the `<think>` and `</think>` tags
//! across calls, so a small tail of unprocessed text is always held
//! back until it is safe to emit.

/// Largest char boundary at or before `idx`.
fn floor_boundary(s: &str, mut idx: usize) -> usize {
    if idx > s.len() {
        idx = s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

/// Smallest char boundary at or after `idx`.
fn ceil_boundary(s: &str, mut idx: usize) -> usize {
    if idx > s.len() {
        idx = s.len();
    }
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

/// The opening tag that starts a hidden think block.
const OPEN: &str = "<think>";
/// The closing tag that ends a hidden think block.
const CLOSE: &str = "</think>";

/// Stateful filter for one generation. Feed pieces as they stream
/// in; each call returns the answer text that became visible.
#[derive(Debug, Default)]
pub struct ThinkFilter {
    buf: String,
    in_think: bool,
    ever_thought: bool,
}

impl ThinkFilter {
    /// A fresh filter, not inside a think block.
    pub fn new() -> Self {
        Self::default()
    }

    /// True while the stream is inside a think block.
    pub fn is_thinking(&self) -> bool {
        self.in_think
    }

    /// True if any think block was seen during this generation.
    pub fn ever_thought(&self) -> bool {
        self.ever_thought
    }

    /// Feed one streamed piece. Returns answer text that became
    /// visible (possibly empty).
    pub fn feed(&mut self, piece: &str) -> String {
        self.buf.push_str(piece);
        let mut out = String::new();
        loop {
            if !self.in_think {
                if let Some(idx) = self.buf.find(OPEN) {
                    out.push_str(&self.buf[..idx]);
                    self.buf.drain(..idx + OPEN.len());
                    self.in_think = true;
                    self.ever_thought = true;
                } else if self.buf.len() > OPEN.len() {
                    // Emit all but a tail that could be the start of
                    // a split opening tag. The tag is ASCII, but the
                    // text around it may not be: cut on a char
                    // boundary at or before the target, never inside
                    // a multi-byte character.
                    let emit = floor_boundary(&self.buf, self.buf.len() - OPEN.len());
                    out.push_str(&self.buf[..emit]);
                    self.buf.drain(..emit);
                } else {
                    break;
                }
            } else if let Some(idx) = self.buf.find(CLOSE) {
                self.buf.drain(..idx + CLOSE.len());
                self.in_think = false;
            } else if self.buf.len() > CLOSE.len() {
                // Drop all but a tail that could be the start of a
                // split closing tag, cutting on a char boundary.
                let cut = ceil_boundary(&self.buf, self.buf.len() - CLOSE.len());
                self.buf.drain(..cut);
            } else {
                break;
            }
        }
        out
    }

    /// End of stream: whatever is left counts only if we are not
    /// inside a think block.
    pub fn flush(&mut self) -> String {
        let rest = if self.in_think {
            String::new()
        } else {
            std::mem::take(&mut self.buf)
        };
        self.buf.clear();
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_answer_passes_through() {
        let mut f = ThinkFilter::new();
        let mut out = f.feed("Hello there.");
        out.push_str(&f.flush());
        assert_eq!(out, "Hello there.");
        assert!(!f.ever_thought());
    }

    #[test]
    fn think_block_is_hidden() {
        let mut f = ThinkFilter::new();
        let mut out = f.feed("<think>secret reasoning</think>The answer.");
        out.push_str(&f.flush());
        assert_eq!(out, "The answer.");
        assert!(f.ever_thought());
        assert!(!f.is_thinking());
    }

    #[test]
    fn tags_split_across_pieces() {
        let mut f = ThinkFilter::new();
        let mut out = String::new();
        for piece in ["<thi", "nk>hidden", " stuff</th", "ink>Shown"] {
            out.push_str(&f.feed(piece));
        }
        out.push_str(&f.flush());
        assert_eq!(out, "Shown");
        assert!(f.ever_thought());
    }

    #[test]
    fn answer_before_think_is_kept() {
        let mut f = ThinkFilter::new();
        let mut out = f.feed("Start. <think>ponder</think> End.");
        out.push_str(&f.flush());
        assert_eq!(out, "Start.  End.");
    }

    #[test]
    fn unterminated_think_stays_hidden_at_flush() {
        let mut f = ThinkFilter::new();
        let out = f.feed("<think>never closed");
        assert_eq!(out, "");
        assert_eq!(f.flush(), "");
        assert!(f.is_thinking());
    }

    #[test]
    fn emoji_survive_the_filter() {
        let mut f = ThinkFilter::new();
        let mut out = f.feed("Hi \u{1F600} there");
        out.push_str(&f.flush());
        assert_eq!(out, "Hi \u{1F600} there");
    }

    #[test]
    fn thinking_state_tracks_the_block() {
        let mut f = ThinkFilter::new();
        f.feed("<think>still going");
        assert!(f.is_thinking());
        f.feed("done</think>");
        assert!(!f.is_thinking());
    }
}

package net.itak.phoneagent;

/** Streaming filter that hides the model's think block.
 *  Pieces can split the tags across calls, so a small tail of
 *  unprocessed text is always held back until it is safe. */
public final class ThinkFilter {
    private static final String OPEN = "<think>";
    private static final String CLOSE = "</think>";

    private final StringBuilder buf = new StringBuilder();
    private boolean inThink = false;
    private boolean everThought = false;

    public synchronized boolean isThinking() { return inThink; }
    public synchronized boolean everThought() { return everThought; }

    /** Feed one streamed piece. Returns answer text that became
     *  visible (possibly empty). */
    public synchronized String feed(String piece) {
        buf.append(piece);
        StringBuilder out = new StringBuilder();
        boolean progressed = true;
        while (progressed) {
            progressed = false;
            if (!inThink) {
                int idx = buf.indexOf(OPEN);
                if (idx >= 0) {
                    out.append(buf, 0, idx);
                    buf.delete(0, idx + OPEN.length());
                    inThink = true;
                    everThought = true;
                    progressed = true;
                } else if (buf.length() > OPEN.length()) {
                    int emit = buf.length() - OPEN.length();
                    out.append(buf, 0, emit);
                    buf.delete(0, emit);
                }
            } else {
                int idx = buf.indexOf(CLOSE);
                if (idx >= 0) {
                    buf.delete(0, idx + CLOSE.length());
                    inThink = false;
                    progressed = true;
                } else if (buf.length() > CLOSE.length()) {
                    buf.delete(0, buf.length() - CLOSE.length());
                }
            }
        }
        return out.toString();
    }

    /** End of stream: whatever is left counts only if we are not
     *  inside a think block. */
    public synchronized String flush() {
        String rest = inThink ? "" : buf.toString();
        buf.setLength(0);
        return rest;
    }
}

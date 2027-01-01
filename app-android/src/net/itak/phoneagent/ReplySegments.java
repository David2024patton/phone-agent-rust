package net.itak.phoneagent;

import java.util.ArrayList;
import java.util.List;

/**
 * Splits one finished assistant reply into the segments ChatLog
 * renders: plain text runs, inline code spans (single backticks),
 * bold spans (double asterisks), and fenced code blocks (triple
 * backtick lines, with an optional language word on the opening
 * fence).
 *
 * The parser is deliberately conservative. Bold is now known;
 * headers and lists are still not. An inline backtick with no
 * closing backtick on the same line stays literal text.
 *
 * A fence with no closing fence (0.36.139) becomes a code
 * block segment carrying the content it has, never a
 * whole-reply plain fallback: the old fallback is what put
 * a wall of raw HTML in the chat when a reply ended
 * mid-block, and the box loses no text (its copy control
 * carries the block whole). Parsed for streaming, the same
 * segment is flagged open, so the live renderer can show
 * the box in progress instead of raw text flooding in.
 *
 * File references in the text (0.36.139) become FILE_REF
 * segments: a markdown link whose target names a known
 * file kind, or a bare path or file name doing the same.
 * A reference is only a candidate; the renderer checks
 * the file exists before building its box and leaves the
 * original text standing when it does not.
 *
 * Pure Java, no Android types, so the split can be tested off
 * device.
 */
public final class ReplySegments {
    private ReplySegments() {}

    /** Fallback header word for a fence with no usable language. */
    public static final String DEFAULT_LANGUAGE = "code";

    public enum Kind { TEXT, INLINE_CODE, CODE_BLOCK, BOLD, FILE_REF }

    /** One piece of a reply. language is set only for
     *  CODE_BLOCK. open is set only for a CODE_BLOCK whose
     *  fence has not closed yet in a streaming parse.
     *  refTarget and refLabel are set only for FILE_REF:
     *  the target as written, and the words for it (the
     *  link label, or the target's file name). A FILE_REF
     *  segment's text is the original matched text, which
     *  the renderer puts back verbatim when the named
     *  file does not resolve. */
    public static final class Segment {
        public final Kind kind;
        public final String text;
        public final String language;
        public final boolean open;
        public final String refTarget;
        public final String refLabel;

        Segment(Kind kind, String text, String language) {
            this(kind, text, language, false, null, null);
        }

        Segment(Kind kind, String text, String language,
                boolean open, String refTarget, String refLabel) {
            this.kind = kind;
            this.text = text;
            this.language = language;
            this.open = open;
            this.refTarget = refTarget;
            this.refLabel = refLabel;
        }
    }

    /** True when the reply carries anything worth rich
     *  rendering: code of any kind, or a file reference. */
    public static boolean hasCode(List<Segment> segments) {
        for (Segment s : segments) {
            if (s.kind != Kind.TEXT) return true;
        }
        return false;
    }

    /** Parses a finished reply. */
    public static List<Segment> parse(String input) {
        return parse(input, false);
    }

    /** Parses a reply still streaming in: an unclosed
     *  fence yields its block segment flagged open. */
    public static List<Segment> parseStreaming(String input) {
        return parse(input, true);
    }

    public static List<Segment> parse(String input, boolean streaming) {
        List<Segment> out = new ArrayList<>();
        if (input == null || input.isEmpty()) {
            out.add(new Segment(Kind.TEXT, input == null ? "" : input, null));
            return out;
        }
        StringBuilder cur = new StringBuilder();
        int n = input.length();
        int i = 0;
        boolean atLineStart = true;
        while (i < n) {
            if (atLineStart && input.startsWith("```", i)) {
                int openEnd = input.indexOf('\n', i);
                if (openEnd < 0) openEnd = n;
                String language = languageOf(input.substring(i + 3, openEnd));
                int contentStart = openEnd < n ? openEnd + 1 : n;
                int closeStart = -1;
                int closeEnd = -1;
                int ls = contentStart;
                while (ls <= n) {
                    int le = input.indexOf('\n', ls);
                    if (le < 0) le = n;
                    String line = input.substring(ls, le).trim();
                    if (line.startsWith("```")) {
                        closeStart = ls;
                        closeEnd = le;
                        break;
                    }
                    if (le >= n) break;
                    ls = le + 1;
                }
                if (closeStart < 0) {
                    // Unclosed fence: the block segment
                    // carries what it has (flagged open
                    // while streaming), and the reply ends
                    // there. Never a whole-reply plain
                    // fallback: that fallback is what
                    // flooded the chat with raw code.
                    String partial = input.substring(contentStart);
                    if (partial.endsWith("\r\n")) {
                        partial = partial.substring(
                            0, partial.length() - 2);
                    } else if (partial.endsWith("\n")) {
                        partial = partial.substring(
                            0, partial.length() - 1);
                    }
                    flushText(out, cur);
                    out.add(new Segment(Kind.CODE_BLOCK, partial,
                        language, streaming, null, null));
                    i = n;
                    continue;
                }
                String code = input.substring(contentStart, closeStart);
                if (code.endsWith("\r\n")) {
                    code = code.substring(0, code.length() - 2);
                } else if (code.endsWith("\n")) {
                    code = code.substring(0, code.length() - 1);
                }
                flushText(out, cur);
                out.add(new Segment(Kind.CODE_BLOCK, code, language));
                i = closeEnd < n ? closeEnd + 1 : n;
                atLineStart = true;
                continue;
            }
            char c = input.charAt(i);
            if (c == '[' || (c == '!' && i + 1 < n
                    && input.charAt(i + 1) == '[')) {
                LinkMatch link = matchLink(input, i);
                if (link != null) {
                    flushText(out, cur);
                    out.add(new Segment(Kind.FILE_REF,
                        input.substring(i, link.end), null, false,
                        link.target, link.label));
                    i = link.end;
                    atLineStart = false;
                    continue;
                }
            }
            if (atTokenStart(input, i)) {
                int refEnd = matchBareRef(input, i);
                if (refEnd > i) {
                    String target = input.substring(i, refEnd);
                    flushText(out, cur);
                    out.add(new Segment(Kind.FILE_REF, target,
                        null, false, target,
                        ContentBoxes.baseName(target)));
                    i = refEnd;
                    atLineStart = false;
                    continue;
                }
            }
            if (c == '*' && input.startsWith("**", i)) {
                int close = -1;
                for (int j = i + 2; j + 1 < n; j++) {
                    char cj = input.charAt(j);
                    if (cj == '\n') break;
                    if (cj == '*' && input.charAt(j + 1) == '*') {
                        close = j;
                        break;
                    }
                }
                if (close > i + 2) {
                    flushText(out, cur);
                    out.add(new Segment(Kind.BOLD,
                        input.substring(i + 2, close), null));
                    i = close + 2;
                    atLineStart = false;
                    continue;
                }
                cur.append("**");
                i += 2;
                atLineStart = false;
                continue;
            }
            if (c == '`') {
                int close = -1;
                for (int j = i + 1; j < n; j++) {
                    char cj = input.charAt(j);
                    if (cj == '\n') break;
                    if (cj == '`') { close = j; break; }
                }
                if (close > i + 1) {
                    flushText(out, cur);
                    out.add(new Segment(Kind.INLINE_CODE,
                        input.substring(i + 1, close), null));
                    i = close + 1;
                    atLineStart = false;
                    continue;
                }
                cur.append(c);
                i++;
                atLineStart = false;
                continue;
            }
            cur.append(c);
            atLineStart = c == '\n';
            i++;
        }
        flushText(out, cur);
        if (out.isEmpty()) {
            out.add(new Segment(Kind.TEXT, "", null));
        }
        return out;
    }

    private static void flushText(List<Segment> out, StringBuilder cur) {
        if (cur.length() == 0) return;
        out.add(new Segment(Kind.TEXT, cur.toString(), null));
        cur.setLength(0);
    }

    // ---- File references ------------------------------------

    /** A matched markdown link: where it ends, its
     *  target, and the words for it. */
    private static final class LinkMatch {
        final int end;
        final String target;
        final String label;

        LinkMatch(int end, String target, String label) {
            this.end = end;
            this.target = target;
            this.label = label;
        }
    }

    /**
     * Matches a markdown link at i (which may point at
     * the bang of an image embed) whose target names a
     * known file kind: [label](target). Web links, in-page
     * anchors, and targets with spaces never match; the
     * text then stands as written.
     */
    private static LinkMatch matchLink(String input, int i) {
        int n = input.length();
        int open = input.charAt(i) == '!' ? i + 1 : i;
        if (open >= n || input.charAt(open) != '[') return null;
        int mid = input.indexOf("](", open + 1);
        if (mid < 0) return null;
        int close = input.indexOf(')', mid + 2);
        if (close < 0) return null;
        String target = input.substring(mid + 2, close).trim();
        if (!isFileTarget(target)) return null;
        String label = input.substring(open + 1, mid).trim();
        if (label.isEmpty()) label = ContentBoxes.baseName(target);
        return new LinkMatch(close + 1, target, label);
    }

    /** True when a target can name a file on the phone:
     *  no scheme, no spaces, and a known file extension. */
    private static boolean isFileTarget(String target) {
        if (target == null || target.isEmpty()) return false;
        if (target.indexOf(' ') >= 0 || target.indexOf('\t') >= 0) {
            return false;
        }
        if (target.contains("://") || target.startsWith("#")
                || target.startsWith("mailto:")) {
            return false;
        }
        return ContentBoxes.isKnownFileTarget(target);
    }

    /** True when a fresh token can start at i: the start
     *  of the text, or just after whitespace or an
     *  opening mark. Mid-word positions never start a
     *  reference, so prose like array[0] or a/b testing
     *  is left alone unless it truly names a file. */
    private static boolean atTokenStart(String input, int i) {
        if (i == 0) return true;
        char p = input.charAt(i - 1);
        return Character.isWhitespace(p) || p == '(' || p == '"'
            || p == '\'' || p == '*' || p == '>' || p == '-';
    }

    /**
     * Matches a bare file reference at i: a path or file
     * name token naming a known file kind. Returns the
     * end of the reference (trailing sentence punctuation
     * is not part of it), or -1 when the token names no
     * file. Mentions and email-shaped tokens never match.
     */
    private static int matchBareRef(String input, int i) {
        int n = input.length();
        int j = i;
        while (j < n) {
            char c = input.charAt(j);
            if (Character.isWhitespace(c) || c == ')' || c == ']'
                    || c == '}' || c == '"' || c == '\''
                    || c == '<' || c == '>' || c == '`'
                    || c == '*') {
                break;
            }
            j++;
        }
        int eff = j;
        while (eff > i && ".,;:!?".indexOf(input.charAt(eff - 1)) >= 0) {
            eff--;
        }
        if (eff - i < 5) return -1;
        String token = input.substring(i, eff);
        if (token.indexOf('@') >= 0) return -1;
        if (!isFileTarget(token)) return -1;
        return eff;
    }

    /**
     * The language word from an opening fence line: the first
     * word, kept only when it is made of plain word characters,
     * otherwise the fallback word.
     */
    private static String languageOf(String info) {
        String trimmed = info == null ? "" : info.trim();
        if (trimmed.isEmpty()) return DEFAULT_LANGUAGE;
        String word = trimmed.split("\\s+")[0];
        for (int k = 0; k < word.length(); k++) {
            char c = word.charAt(k);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                || (c >= '0' && c <= '9') || c == '+' || c == '#'
                || c == '.' || c == '_' || c == '-';
            if (!ok) return DEFAULT_LANGUAGE;
        }
        return word;
    }
}

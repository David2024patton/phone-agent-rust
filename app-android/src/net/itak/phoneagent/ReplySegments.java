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
 * headers and lists are still not. A fence with no
 * closing fence makes the whole reply fall back to one plain
 * text segment, so malformed input never crashes, never loses
 * text, and never renders half rich. An inline backtick with no
 * closing backtick on the same line stays literal text.
 *
 * Pure Java, no Android types, so the split can be tested off
 * device.
 */
public final class ReplySegments {
    private ReplySegments() {}

    /** Fallback header word for a fence with no usable language. */
    public static final String DEFAULT_LANGUAGE = "code";

    public enum Kind { TEXT, INLINE_CODE, CODE_BLOCK, BOLD }

    /** One piece of a reply. language is set only for CODE_BLOCK. */
    public static final class Segment {
        public final Kind kind;
        public final String text;
        public final String language;

        Segment(Kind kind, String text, String language) {
            this.kind = kind;
            this.text = text;
            this.language = language;
        }
    }

    /** True when the reply carries any code worth rich rendering. */
    public static boolean hasCode(List<Segment> segments) {
        for (Segment s : segments) {
            if (s.kind != Kind.TEXT) return true;
        }
        return false;
    }

    public static List<Segment> parse(String input) {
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
                    // Unclosed fence: the whole reply stays plain.
                    List<Segment> plain = new ArrayList<>();
                    plain.add(new Segment(Kind.TEXT, input, null));
                    return plain;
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

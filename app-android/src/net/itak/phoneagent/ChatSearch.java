package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;

/**
 * The Java side of chat search: the query token and snippet
 * helpers the home drawer renders message hits with, and the
 * one call into the Rust thread store that finds the hits.
 * The matching itself (word-prefix in word mode, plain
 * substring in fuzzy mode) lives in the Rust store behind
 * Core.nativeSearchMessages; this file owns only the shapes
 * the drawer needs: tokens, highlight needles, snippets, and
 * parsed hits. One job per file: nothing here renders views
 * or touches storage beyond that one native call.
 */
public final class ChatSearch {
    private ChatSearch() {}

    /** Drawer message hits are capped at this many, newest first. */
    public static final int SEARCH_HIT_LIMIT = 80;
    /** A hit snippet runs at most this many characters. */
    public static final int SNIPPET_MAX_CHARS = 180;
    /** The drawer search box debounces keystrokes by this long. */
    public static final int SEARCH_DEBOUNCE_MS = 250;

    private static final String ELLIPSIS = "\u2026";

    /**
     * The query tokens: trimmed, split on whitespace runs,
     * empties dropped, deduped preserving order.
     */
    public static List<String> tokens(String query) {
        List<String> out = new ArrayList<>();
        if (query == null) return out;
        LinkedHashSet<String> seen = new LinkedHashSet<>();
        for (String part : query.trim().split("\\s+")) {
            if (!part.isEmpty()) seen.add(part);
        }
        out.addAll(seen);
        return out;
    }

    /**
     * The needles a snippet highlights for this query: in word
     * mode the deduped tokens, in fuzzy mode the single whole
     * trimmed query. An empty list when the query is blank.
     */
    public static List<String> highlightNeedles(String query, boolean fuzzy) {
        if (fuzzy) {
            List<String> out = new ArrayList<>();
            String whole = query == null ? "" : query.trim();
            if (!whole.isEmpty()) out.add(whole);
            return out;
        }
        return tokens(query);
    }

    /** One snippet: the display text and the highlight ranges
     *  (start, end) indexing into that text. */
    public static final class Snippet {
        public final String text;
        public final List<int[]> ranges;

        public Snippet(String text, List<int[]> ranges) {
            this.text = text;
            this.ranges = ranges;
        }
    }

    /**
     * The snippet of `full` around the earliest needle hit:
     * newlines collapse to spaces; the window starts at the
     * first occurrence minus a third of maxLen (clamped to 0)
     * and runs maxLen characters; every occurrence of every
     * needle inside the window becomes a range, ranges merged
     * when the next starts at most one past the current end;
     * an ellipsis marks each side the window cut, and ranges
     * shift by the leading ellipsis length so they index into
     * the returned string. With no needles the snippet is the
     * first maxLen characters with no ranges and no ellipsis;
     * with needles but no occurrence it is the first maxLen
     * characters plus a trailing ellipsis and no ranges.
     */
    public static Snippet snippet(String full, List<String> needles, int maxLen) {
        String collapsed = full == null ? ""
            : full.replace("\r\n", " ").replace('\n', ' ').replace('\r', ' ');
        List<int[]> noRanges = new ArrayList<>();
        if (maxLen <= 0) return new Snippet("", noRanges);
        List<String> usable = new ArrayList<>();
        if (needles != null) {
            for (String n : needles) {
                if (n != null && !n.isEmpty()) usable.add(n);
            }
        }
        int headLen = Math.min(maxLen, collapsed.length());
        if (usable.isEmpty()) {
            return new Snippet(collapsed.substring(0, headLen), noRanges);
        }
        String folded = collapsed.toLowerCase(Locale.ROOT);
        int firstAt = -1;
        for (String n : usable) {
            int at = folded.indexOf(n.toLowerCase(Locale.ROOT));
            if (at >= 0 && (firstAt < 0 || at < firstAt)) firstAt = at;
        }
        if (firstAt < 0) {
            return new Snippet(collapsed.substring(0, headLen) + ELLIPSIS, noRanges);
        }
        int start = Math.max(0, firstAt - maxLen / 3);
        int end = Math.min(collapsed.length(), start + maxLen);
        String window = collapsed.substring(start, end);
        String windowFolded = window.toLowerCase(Locale.ROOT);
        List<int[]> raw = new ArrayList<>();
        for (String n : usable) {
            String needle = n.toLowerCase(Locale.ROOT);
            int from = 0;
            while (true) {
                int at = windowFolded.indexOf(needle, from);
                if (at < 0) break;
                raw.add(new int[]{at, at + needle.length()});
                from = at + 1;
            }
        }
        Collections.sort(raw, new Comparator<int[]>() {
            @Override public int compare(int[] a, int[] b) {
                return a[0] != b[0] ? Integer.compare(a[0], b[0])
                    : Integer.compare(a[1], b[1]);
            }
        });
        List<int[]> merged = new ArrayList<>();
        for (int[] r : raw) {
            if (!merged.isEmpty()) {
                int[] cur = merged.get(merged.size() - 1);
                if (r[0] <= cur[1] + 1) {
                    if (r[1] > cur[1]) cur[1] = r[1];
                    continue;
                }
            }
            merged.add(new int[]{r[0], r[1]});
        }
        String prefix = start > 0 ? ELLIPSIS : "";
        String suffix = end < collapsed.length() ? ELLIPSIS : "";
        int shift = prefix.length();
        if (shift > 0) {
            for (int[] r : merged) {
                r[0] += shift;
                r[1] += shift;
            }
        }
        return new Snippet(prefix + window + suffix, merged);
    }

    /** One message hit from the Rust store. The index is the
     *  message's position inside its thread, the anchor a tap
     *  opens the thread at. */
    public static final class Hit {
        public final String threadId;
        public final String title;
        public final int index;
        public final String role;
        public final String text;
        public final long tsMs;

        public Hit(String threadId, String title, int index,
                   String role, String text, long tsMs) {
            this.threadId = threadId;
            this.title = title;
            this.index = index;
            this.role = role;
            this.text = text;
            this.tsMs = tsMs;
        }
    }

    /**
     * The message hits for `query` across the eligible thread
     * ids, newest first, capped at SEARCH_HIT_LIMIT. An empty
     * or unparseable native answer reads as no hits.
     */
    public static List<Hit> search(Context ctx, String query, boolean fuzzy,
                                   JSONArray eligibleIds) {
        List<Hit> out = new ArrayList<>();
        if (eligibleIds == null) return out;
        try {
            String json = Core.nativeSearchMessages(
                query == null ? "" : query, fuzzy,
                eligibleIds.toString(), SEARCH_HIT_LIMIT);
            if (json == null || json.trim().isEmpty()) return out;
            JSONArray arr = new JSONArray(json.trim());
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                out.add(new Hit(
                    o.optString("threadId", ""),
                    o.optString("title", ""),
                    o.optInt("index", 0),
                    o.optString("role", ""),
                    o.optString("text", ""),
                    o.optLong("tsMs", 0)));
            }
        } catch (Exception e) {
            Core.nativeDiag("chat search failed: " + e);
            out.clear();
        }
        return out;
    }
}

package net.itak.phoneagent;

/**
 * Pure decision logic for back and forward, ported from
 * the original's HistoryStep.kt (KG20), including
 * redirect bounces and overshoot correction. The same
 * rules live in the Rust crate (pa-tools-browser's
 * history module) with tests; this is the shell side the
 * live WebView steps are judged by.
 */
final class BrowserHistory {

    /** Where the WebView is in its own back/forward list.
     *  Index and url come straight from
     *  copyBackForwardList, which is why they can be
     *  trusted where reading location.href could not. */
    static final class Position {
        final int index;
        final int size;
        final String url;

        Position(int index, int size, String url) {
            this.index = index;
            this.size = size;
            this.url = url;
        }
    }

    static final int LANDED = 0;
    static final int CORRECT = 1;
    static final int BOUNCE = 2;
    static final int STALLED = 3;

    /** What to do after one step through WebView history. */
    static final class Outcome {
        final int kind;
        final int index;
        final String url;
        final String reason;

        Outcome(int kind, int index, String url, String reason) {
            this.kind = kind;
            this.index = index;
            this.url = url;
            this.reason = reason;
        }
    }

    /**
     * Decides the next move after a history step.
     * reachedTarget means the back/forward list was
     * OBSERVED at the target entry, even if it has since
     * moved off it: that is what makes a redirect bounce
     * safe to retry, because the entry really was visited
     * and stepping again cannot skip anything.
     */
    static Outcome decide(String startUrl, int targetIndex, Position position,
                          boolean reachedTarget, boolean back, int attempts,
                          int maxAttempts, boolean canStepFurther) {
        if (!reachedTarget) {
            boolean overshot = back
                ? position.index < targetIndex
                : position.index > targetIndex;
            if (position.index == targetIndex) {
                return new Outcome(LANDED, position.index, position.url, null);
            }
            if (overshot) {
                return new Outcome(CORRECT, targetIndex, null, null);
            }
            return new Outcome(STALLED, position.index, position.url,
                "the history step did not complete in time (still at entry "
                    + position.index + " of " + position.size + ")");
        }
        String landed = position.url;
        if (landed == null || landed.isEmpty()) {
            return new Outcome(STALLED, position.index, position.url,
                "the browser did not report a URL for history entry " + position.index);
        }
        if (!sameDocument(landed, startUrl)) {
            return new Outcome(LANDED, position.index, landed, null);
        }
        if (attempts >= maxAttempts) {
            return new Outcome(STALLED, position.index, position.url,
                "the page kept returning to '" + startUrl + "' after "
                    + attempts + " attempts");
        }
        if (!canStepFurther) {
            return new Outcome(STALLED, position.index, position.url,
                "there is no further entry to step to before '" + startUrl + "'");
        }
        return new Outcome(BOUNCE, position.index, position.url, null);
    }

    /**
     * True when two URLs address the same document. The
     * query string and fragment are part of a document's
     * identity; only a trailing slash and an empty query
     * are ignored.
     */
    static boolean sameDocument(String urlA, String urlB) {
        return normalize(urlA).equalsIgnoreCase(normalize(urlB));
    }

    private static String normalize(String url) {
        String trimmed = url.trim();
        if (trimmed.endsWith("/")) trimmed = trimmed.substring(0, trimmed.length() - 1);
        if (trimmed.endsWith("?")) trimmed = trimmed.substring(0, trimmed.length() - 1);
        return trimmed;
    }

    /** The entry a step from startIndex aims for. */
    static int targetIndex(int startIndex, boolean back) {
        return back ? startIndex - 1 : startIndex + 1;
    }
}

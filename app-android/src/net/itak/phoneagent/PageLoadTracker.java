package net.itak.phoneagent;

/**
 * Navigation lifecycle of the WebView the agent is
 * driving, fed by the WebViewClient callbacks. Ported
 * from the original's PageLoadTracker.kt (KG20); the
 * decision half also lives in the Rust crate
 * (pa-tools-browser's load_tracker) with the same rules.
 *
 * The generation counter separates the two facts an
 * action needs: a navigation BEGAN (didStart), and the
 * document it produced has COMMITTED and finished
 * loading (isSettled). WebView.url goes provisional the
 * moment a navigation starts, so it cannot tell the two
 * apart; these callbacks and the in-page document probe
 * can.
 */
final class PageLoadTracker {

    /** The page's own view of its document, read from
     *  inside the page. */
    static final class DocumentProbe {
        final String url;
        final boolean ready;

        DocumentProbe(String url, boolean ready) {
            this.url = url;
            this.ready = ready;
        }
    }

    /** Everything the settle decision needs. */
    static final class Snapshot {
        final int generation;
        final int finishedGeneration;
        final boolean loading;
        final String committedUrl;
        final String documentUrl;
        final boolean documentReady;
        final String error;

        Snapshot(int generation, int finishedGeneration, boolean loading,
                 String committedUrl, String documentUrl, boolean documentReady,
                 String error) {
            this.generation = generation;
            this.finishedGeneration = finishedGeneration;
            this.loading = loading;
            this.committedUrl = committedUrl;
            this.documentUrl = documentUrl;
            this.documentReady = documentReady;
            this.error = error;
        }
    }

    private volatile int generation = 0;
    private volatile int finishedGeneration = 0;
    private volatile boolean loading = false;
    private volatile String committedUrl = null;
    private volatile String error = null;
    private volatile String download = null;

    /** Baseline an action captures before it triggers a
     *  navigation. */
    int currentGeneration() {
        return generation;
    }

    boolean isLoading() {
        return loading;
    }

    /** A main-frame navigation began: onPageStarted. */
    void onStarted() {
        generation++;
        loading = true;
        error = null;
        // A download report is NOT cleared here: a
        // main-frame navigation starts first and only
        // then does the response turn out to be an
        // attachment, so clearing on start would throw
        // away the only explanation the action gets. It
        // is cleared when the next action targets the
        // WebView.
    }

    /** Forgets the previous action's download report. */
    void clearDownload() {
        download = null;
    }

    /**
     * The main-frame document finished loading:
     * onPageFinished. Only counted while a load is in
     * flight, so the duplicate finishes WebView emits for
     * one navigation cannot each advance the marker and
     * settle a navigation that has not happened.
     */
    void onFinished(String url) {
        if (!loading) return;
        finishedGeneration = generation;
        loading = false;
        if (url != null && !url.isEmpty()) committedUrl = url;
    }

    /** The main-frame navigation failed:
     *  onReceivedError(isForMainFrame). */
    void onError(String description) {
        error = description;
        loading = false;
        // An error page is still a committed document;
        // without this the caller would wait out the
        // whole finish timeout for a page that never
        // loads.
        finishedGeneration = generation;
    }

    /**
     * The main-frame response is a download rather than a
     * document, so no page will ever appear. Terminal for
     * the wait, because some WebViews still fire
     * onPageStarted first and would otherwise leave the
     * action waiting out its whole finish timeout.
     */
    void onDownload(String description) {
        download = description;
        loading = false;
        finishedGeneration = generation;
    }

    boolean hasDownload() {
        return download != null;
    }

    /** Reads and clears the pending download report, so
     *  it cannot leak across actions. */
    String takeDownload() {
        String reported = download;
        download = null;
        return reported;
    }

    Snapshot snapshot(DocumentProbe probe) {
        return new Snapshot(
            generation, finishedGeneration, loading, committedUrl,
            probe == null ? null : probe.url,
            probe != null && probe.ready,
            error);
    }

    /** True when the action's navigation actually began. */
    static boolean didStart(Snapshot snapshot, int generationBefore, String urlBefore) {
        return snapshot.generation > generationBefore
            || documentChanged(snapshot, urlBefore);
    }

    /**
     * True when the document the action triggered is on
     * screen and done loading. A committed-then-finished
     * callback is authoritative. The in-page fallback
     * requires a DIFFERENT document that reports
     * readyState complete: while a page is still loading
     * the previous document keeps reporting its own href,
     * which is exactly the stale state that used to be
     * published as a successful navigation.
     */
    static boolean isSettled(Snapshot snapshot, int generationBefore, String urlBefore) {
        if (snapshot.finishedGeneration > generationBefore) return true;
        if (snapshot.documentUrl == null || !snapshot.documentReady) return false;
        return urlBefore == null || documentChanged(snapshot, urlBefore);
    }

    private static boolean documentChanged(Snapshot snapshot, String urlBefore) {
        return urlBefore != null
            && snapshot.documentUrl != null
            && !snapshot.documentUrl.equals(urlBefore);
    }
}

package net.itak.phoneagent;

/**
 * The opening splash's handoff decision (0.36.128), as a
 * pure state machine the shell drives and the standalone
 * suite pins: the splash hands off at the LATER of the
 * animated emblem finishing its pass and startup loading
 * reporting ready. Neither side alone hands off. Loading
 * that finishes as ready-with-failures still reports
 * ready: a failed startup step is an exit, not a trap,
 * and its failure surfaces inside the app as it always
 * has. Each mark returns true exactly once, for the call
 * that completes the gate, so the activity hands off
 * once and only once however the two sides race.
 *
 * The class is deliberately free of Android types: the
 * activity feeds it events (emblem completion, error,
 * tap, playback fallback on one side; the loading
 * waiter's landing on the other) and acts on the one
 * true return.
 */
public final class OpeningGate {
    private boolean emblemDone;
    private boolean loadingReady;
    private boolean handedOff;

    /** The emblem side finished: the clip completed, a
     *  tap skipped the rest of it, playback errored, or
     *  the playback fallback fired. Returns true when
     *  this call completes the gate and the handoff
     *  should run now. */
    public synchronized boolean emblemDone() {
        emblemDone = true;
        return completeIfReady();
    }

    /** Startup loading reported ready, including
     *  ready-with-failures. Returns true when this call
     *  completes the gate and the handoff should run
     *  now. */
    public synchronized boolean loadingReady() {
        loadingReady = true;
        return completeIfReady();
    }

    private boolean completeIfReady() {
        if (handedOff) return false;
        if (emblemDone && loadingReady) {
            handedOff = true;
            return true;
        }
        return false;
    }

    public synchronized boolean isEmblemDone() {
        return emblemDone;
    }

    public synchronized boolean isLoadingReady() {
        return loadingReady;
    }

    public synchronized boolean isHandedOff() {
        return handedOff;
    }
}

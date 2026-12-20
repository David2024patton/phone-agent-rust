package net.itak.phoneagent;

import android.content.Context;

import java.io.File;

/**
 * The engine layer: executes chat turns against the current
 * provider. It is the sole caller of the provider, owns the busy
 * state, measures turn duration, accumulates the full reply, and
 * emits the load and generate diagnostics and pulses. It never
 * touches views and never touches ChatStore; the run layer above
 * it owns state and persistence.
 */
public class ChatEngine {

    public interface LoadCallback {
        void onLoaded(boolean ok);
    }

    public interface ExecListener {
        void onPiece(String piece);
        void onDone(boolean ok, long durationMs, String finalText);
    }

    public static final String DIAG_FILE_NAME = "last-step.txt";

    private Provider provider;
    private ModelEntry current;
    private volatile boolean busy = false;
    private volatile boolean loading = false;

    // Session counters for the Context & limits sheet: cumulative
    // input and reply characters and a count of completed turns,
    // accumulated here because this layer sees every turn. The
    // sheet turns characters into token estimates; the engine
    // itself reports no token counts.
    private long sessionInputChars = 0;
    private long sessionOutputChars = 0;
    private long sessionActiveMs = 0;
    private int sessionRequests = 0;

    public synchronized long sessionInputChars() {
        return sessionInputChars;
    }

    public synchronized long sessionOutputChars() {
        return sessionOutputChars;
    }

    public synchronized long sessionActiveMs() {
        return sessionActiveMs;
    }

    public synchronized int sessionRequests() {
        return sessionRequests;
    }

    private synchronized void recordTurn(int inputChars, int outputChars,
                                         long durationMs) {
        sessionInputChars += inputChars;
        sessionOutputChars += outputChars;
        sessionActiveMs += durationMs;
        sessionRequests++;
    }

    public boolean isReady() {
        return provider != null && provider.isReady();
    }

    public boolean isBusy() {
        return busy;
    }

    public ModelEntry current() {
        return current;
    }

    /** File name of the loaded model, or "" when none is loaded. */
    public String currentFile() {
        return current != null ? current.fileName : "";
    }

    /**
     * Builds a LocalProvider for the entry and loads it. On
     * success the new provider becomes current and the old one is
     * released; on failure the previous provider stays current.
     * The callback may arrive on a background thread.
     */
    public void loadModel(Context ctx, final ModelEntry e, final LoadCallback cb) {
        if (e == null) {
            Core.nativeDiag("load refused: no model entry");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        if (loading) {
            Core.nativeDiag("load refused: a load is already running");
            if (cb != null) cb.onLoaded(false);
            return;
        }
        loading = true;
        Core.nativeDiag("load start");
        File filesDir = ctx.getFilesDir();
        final LocalProvider next = new LocalProvider(e,
            LocalProvider.modelPathFor(filesDir, e),
            new File(filesDir, DIAG_FILE_NAME).getAbsolutePath());
        next.load(ok -> {
            loading = false;
            Core.nativeDiag("load result ok=" + ok);
            Core.nativePulse(ok ? "load_ok" : "load_error");
            if (ok) {
                Provider old = provider;
                provider = next;
                current = e;
                if (old != null && old != next) old.release();
            } else {
                next.release();
            }
            if (cb != null) cb.onLoaded(ok);
        });
    }

    /**
     * Runs one turn. Refuses, with a diagnostic, while busy or not
     * ready; the refusal still reports through onDone so callers
     * settle their state. Pieces and the final callback may arrive
     * on a background thread.
     */
    public void execute(final String userText, final ExecListener l) {
        if (busy) {
            Core.nativeDiag("generate refused: engine already busy");
            safeDone(l, false, 0, "");
            return;
        }
        if (!isReady()) {
            Core.nativeDiag("generate refused: no model ready");
            safeDone(l, false, 0, "");
            return;
        }
        busy = true;
        Core.nativeDiag("generate start, chars=" + userText.length());
        final long startNs = System.nanoTime();
        final StringBuilder full = new StringBuilder();
        try {
            provider.generate(userText, new Provider.GenListener() {
                @Override
                public void onPiece(String piece) {
                    if (piece == null || piece.isEmpty()) return;
                    full.append(piece);
                    if (l != null) {
                        try { l.onPiece(piece); } catch (Throwable ignored) {}
                    }
                }

                @Override
                public void onDone(boolean ok) {
                    long durationMs =
                        (System.nanoTime() - startNs) / 1_000_000L;
                    recordTurn(userText.length(), full.length(), durationMs);
                    Core.nativeDiag("generate result ok=" + ok
                        + ", thought=" + Core.nativeLastGenerateThought());
                    Core.nativePulse(ok ? "generate_ok" : "generate_error");
                    busy = false;
                    safeDone(l, ok, durationMs, full.toString());
                }
            });
        } catch (Throwable t) {
            Core.nativeDiag("generate ERROR: " + t);
            Core.nativePulse("generate_error");
            busy = false;
            long durationMs = (System.nanoTime() - startNs) / 1_000_000L;
            recordTurn(userText.length(), full.length(), durationMs);
            safeDone(l, false, durationMs, full.toString());
        }
    }

    private void safeDone(ExecListener l, boolean ok, long durationMs,
                          String finalText) {
        if (l == null) return;
        try {
            l.onDone(ok, durationMs, finalText);
        } catch (Throwable t) {
            Core.nativeDiag("engine listener ERROR: " + t);
        }
    }
}

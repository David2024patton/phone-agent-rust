package net.itak.phoneagent;

import android.os.SystemClock;

import org.json.JSONObject;

import java.io.IOException;
import java.net.HttpURLConnection;

/**
 * The shell half of the KG18 stream stall guard: a
 * watchdog thread wrapped around one streaming reply's
 * read loop.
 *
 * The decision and the wording live in the core
 * (pa-cloud-brain's stall module, armed on the stream
 * session through Core.nativeStreamStallArm): every byte
 * read is fed through the guard's session feed, which is
 * the proof of life, and this thread only asks the core,
 * on the named check interval, whether the stream has
 * been silent for the whole window. When the core says
 * the guard fired, this thread disconnects the connection
 * so the blocked read wakes up, and the read loop settles
 * the turn with the fired stall's plain-words cause
 * through StalledException, never a bare marker.
 *
 * The guard is an activity watchdog, not a clock on the
 * run: a slow stream that keeps arriving resets it with
 * every read and never fires it. It fires only on a
 * stream that has stopped arriving at all, which is the
 * original's own behavior for a dead stream. A user stop
 * still wins: cancel disconnects first and the cancelled
 * flag outranks the stall in the caller's settle.
 */
final class StreamStallGuard {

    /** A stall the guard fired, carrying the plain-words
     *  cause the thread shows. An IOException so the
     *  existing generate catches route it, with its own
     *  branch ahead of the unreachable branch. */
    static final class StalledException extends IOException {
        StalledException(String plain) {
            super(plain);
        }
    }

    private final long handle;
    private final HttpURLConnection conn;
    private volatile boolean stopped;
    private volatile String firedPlain;
    private volatile String firedMessage;
    private Thread watchdog;

    private StreamStallGuard(long handle, HttpURLConnection conn) {
        this.handle = handle;
        this.conn = conn;
    }

    /** Monotonic milliseconds for the guard's clock. */
    static long nowMs() {
        return SystemClock.elapsedRealtime();
    }

    /**
     * Arm the core guard on the session and start the
     * watchdog. `who` names who went quiet in the
     * plain-words cause (the model for this stream).
     * Never throws: a guard that cannot start leaves the
     * stream exactly as it was before KG18.
     */
    static StreamStallGuard start(HttpURLConnection conn, long handle,
                                  String baseUrl, boolean thinking,
                                  String who) {
        StreamStallGuard guard = new StreamStallGuard(handle, conn);
        try {
            Core.nativeStreamStallArm(handle,
                baseUrl == null ? "" : baseUrl, thinking,
                who == null ? "" : who, nowMs());
            long interval = ProviderPresets.streamStallCheckIntervalMs();
            guard.watchdog = new Thread(() -> guard.watch(interval),
                "stream-stall-guard");
            guard.watchdog.setDaemon(true);
            guard.watchdog.start();
        } catch (Throwable t) {
            Core.nativeDiag("stream stall guard: start failed ("
                + t.getClass().getSimpleName() + "), stream unguarded");
        }
        return guard;
    }

    /** The watchdog loop: ask the core on the interval,
     *  and on a fired stall, record the cause and cut the
     *  connection so the blocked read wakes up. */
    private void watch(long intervalMs) {
        while (!stopped) {
            try {
                Thread.sleep(Math.max(50L, intervalMs));
            } catch (InterruptedException e) {
                return;
            }
            if (stopped) return;
            String json;
            try {
                json = Core.nativeStreamStallCheckJson(handle, nowMs());
            } catch (Throwable t) {
                return;
            }
            if (json == null || json.isEmpty()) continue;
            try {
                JSONObject o = new JSONObject(json);
                if (!o.optBoolean("fired", false)) continue;
                firedMessage = o.optString("message", "");
                firedPlain = o.optString("plain", "");
            } catch (Throwable t) {
                return;
            }
            Core.nativeDiag("stream stall guard fired: " + firedMessage);
            Core.nativePulse("provider_stream_stalled");
            try { conn.disconnect(); } catch (Throwable ignored) {}
            return;
        }
    }

    /** Feed one read chunk through the guard's session
     *  feed: the proof of life and the visible text in one
     *  call, the same answer the plain stream feed gives. */
    String feed(byte[] chunk) {
        return Core.nativeProviderStreamFeedAt(handle, chunk, nowMs());
    }

    /** True once the guard has fired on this stream. */
    boolean fired() {
        return firedPlain != null;
    }

    /** Settle a read that ended because the guard fired:
     *  throws the stall as its plain-words cause. A read
     *  that ended for any other reason passes through. */
    void throwIfFired() throws StalledException {
        if (firedPlain != null) {
            throw new StalledException(firedPlain);
        }
    }

    /** Stop the watchdog. The session itself is freed by
     *  the caller, as before. */
    void stop() {
        stopped = true;
        Thread t = watchdog;
        if (t != null) {
            t.interrupt();
        }
    }
}

package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * The foreground update check cadence, a one for one port of
 * the original's ForegroundUpdateChecks (data/update/
 * ForegroundUpdateChecks.kt, NG36): "One foreground session
 * retries transient failures; only successful checks get a
 * cooldown."
 *
 * One run makes at most as many attempts as the retry delay
 * list holds, sleeping each delay before its attempt (the
 * original's list starts at 0, so the first attempt is
 * immediate). A check that returns true is a success: the
 * success time is recorded, and any run that starts inside
 * the success cooldown window returns without a single
 * network call. A failed check earns no cooldown, so the
 * next foregrounding retries from the top of the list. A
 * second run requested while one is already in flight
 * returns at once (the original's Mutex.tryLock), so
 * overlapping resumes produce one run, never two.
 *
 * The instance is app scoped (the shared() singleton), not
 * per activity, so the guard and the cooldown survive
 * activity recreation, the way the original holds them in
 * the app scoped UpdateManager.
 *
 * Every value comes from the named settings in the Rust
 * core (update_foreground_initial_delay_ms,
 * update_foreground_retry_delays_ms,
 * update_foreground_success_cooldown_ms,
 * update_release_base_url), read once through
 * Core.nativeUpdateForegroundJson. The FALLBACK constants
 * below are the original's own defaults, used only if the
 * settings JSON cannot be read at all. Every run, skip, and
 * retry writes a diagnostics line, and each run that
 * actually starts fires one telemetry pulse.
 */
public final class ForegroundUpdateChecks {

    /** One check attempt. True means success (the original's
     *  check() Boolean): an up to date answer, an available
     *  update, or a state that short-circuits the check all
     *  count; only a failed fetch returns false. */
    public interface Check {
        boolean run();
    }

    /** The clock, injected so the cadence is testable. The
     *  original reads System.nanoTime() / 1_000_000. */
    public interface Clock {
        long nowMs();
    }

    /** The sleep between attempts, injected for tests. */
    public interface Sleeper {
        void sleep(long ms) throws InterruptedException;
    }

    // The original's defaults (ForegroundUpdateChecks.kt and
    // MainActivity.kt), used only when the settings JSON
    // cannot be read. The live values come from settings.
    static final long FALLBACK_INITIAL_DELAY_MS = 2000;
    static final long[] FALLBACK_RETRY_DELAYS_MS = {0, 10_000, 30_000};
    static final long FALLBACK_COOLDOWN_MS = 60_000;
    static final String FALLBACK_RELEASE_BASE_URL =
        "https://pulse.itak.live/feed/";

    private static ForegroundUpdateChecks shared;

    /** The app scoped instance, built from the live settings. */
    public static synchronized ForegroundUpdateChecks shared() {
        if (shared == null) shared = fromSettings();
        return shared;
    }

    private static ForegroundUpdateChecks fromSettings() {
        long initial = FALLBACK_INITIAL_DELAY_MS;
        long[] delays = FALLBACK_RETRY_DELAYS_MS;
        long cooldown = FALLBACK_COOLDOWN_MS;
        String base = FALLBACK_RELEASE_BASE_URL;
        try {
            JSONObject j = new JSONObject(Core.nativeUpdateForegroundJson());
            initial = j.optLong("initialDelayMs", initial);
            cooldown = j.optLong("successCooldownMs", cooldown);
            String b = j.optString("releaseBaseUrl", "");
            if (!b.isEmpty()) base = b;
            JSONArray arr = j.optJSONArray("retryDelaysMs");
            if (arr != null && arr.length() > 0) {
                long[] parsed = new long[arr.length()];
                for (int i = 0; i < arr.length(); i++) {
                    parsed[i] = arr.optLong(i, 0);
                }
                delays = parsed;
            }
        } catch (Exception e) {
            Core.nativeDiag("foreground update checks: settings read"
                + " failed, using the original's defaults: " + e);
        }
        return new ForegroundUpdateChecks(
            () -> System.nanoTime() / 1_000_000,
            ms -> Thread.sleep(ms),
            delays, cooldown, initial, base);
    }

    private final Clock clock;
    private final Sleeper sleeper;
    private final long[] retryDelaysMs;
    private final long cooldownMs;
    private final long initialDelayMs;
    private final String releaseBaseUrl;
    private final AtomicBoolean running = new AtomicBoolean(false);
    private long lastSuccessMs = -1;

    ForegroundUpdateChecks(Clock clock, Sleeper sleeper,
                           long[] retryDelaysMs, long cooldownMs,
                           long initialDelayMs, String releaseBaseUrl) {
        this.clock = clock;
        this.sleeper = sleeper;
        this.retryDelaysMs = retryDelaysMs.clone();
        this.cooldownMs = cooldownMs;
        this.initialDelayMs = initialDelayMs;
        this.releaseBaseUrl = releaseBaseUrl;
    }

    /** The delay after a resume before a run starts, from
     *  settings (the original's 2,000 ms in MainActivity). */
    public long initialDelayMs() { return initialDelayMs; }

    /** The base relative changelog and release links resolve
     *  against, from settings. */
    public String releaseBaseUrl() { return releaseBaseUrl; }

    /**
     * Run one foreground session on a worker thread. The
     * caller (HomeActivity.onResume) waits initialDelayMs
     * before calling this, matching the original's resume
     * delay. A call while a run is in flight returns at once.
     */
    public void runAsync(Check check) {
        new Thread(() -> run(check), "foreground-update-check").start();
    }

    /** One foreground session, blocking. Package private
     *  logic kept whole so a test can drive it with a fake
     *  clock and sleeper. */
    void run(Check check) {
        if (!running.compareAndSet(false, true)) {
            Core.nativeDiag("foreground update check skipped:"
                + " a run is already in flight");
            return;
        }
        try {
            long last;
            synchronized (this) { last = lastSuccessMs; }
            if (last >= 0) {
                long since = clock.nowMs() - last;
                if (since >= 0 && since < cooldownMs) {
                    Core.nativeDiag("foreground update check skipped:"
                        + " last success " + since + " ms ago is inside"
                        + " the " + cooldownMs + " ms cooldown");
                    return;
                }
            }
            Core.nativePulse("update_check_foreground");
            int attempt = 0;
            for (long wait : retryDelaysMs) {
                attempt++;
                if (wait > 0) {
                    try {
                        sleeper.sleep(wait);
                    } catch (InterruptedException e) {
                        Thread.currentThread().interrupt();
                        Core.nativeDiag("foreground update check"
                            + " interrupted before attempt " + attempt);
                        return;
                    }
                }
                Core.nativeDiag("foreground update check attempt "
                    + attempt + " of " + retryDelaysMs.length);
                boolean ok;
                try {
                    ok = check.run();
                } catch (Exception e) {
                    Core.nativeDiag("foreground update check attempt "
                        + attempt + " threw: " + e);
                    ok = false;
                }
                if (ok) {
                    synchronized (this) { lastSuccessMs = clock.nowMs(); }
                    Core.nativeDiag("foreground update check succeeded"
                        + " on attempt " + attempt);
                    return;
                }
                Core.nativeDiag("foreground update check attempt "
                    + attempt + " failed"
                    + (attempt < retryDelaysMs.length
                        ? ", retrying" : ", no attempts left"));
            }
        } finally {
            running.set(false);
        }
    }
}

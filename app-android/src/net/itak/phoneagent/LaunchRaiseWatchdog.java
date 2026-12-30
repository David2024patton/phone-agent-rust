package net.itak.phoneagent;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * The watchdog over the privilege bridge's launch raise
 * (0.36.129): a thread of its own that waits on the
 * raise's landed latch (0.36.128) with a bound, so the
 * cold-start splash can never hold forever on a raise
 * that hangs below the Java layer.
 *
 * The decisions live in OpeningWatchdogPolicy; this
 * class is only the mechanism, and it carries no
 * Android types, so the standalone suite drives it with
 * fake actions on a plain JVM. The shell
 * (Alpha83PrivilegeAutoStart) supplies the actions: the
 * diag and persisted-state writes, the process restart,
 * and the boot markers.
 *
 * When the latch lands inside the bound, the watchdog
 * does nothing at all: a healthy raise, however slow,
 * never hears from it. When the bound passes with the
 * latch still up, the recovery ladder runs in order,
 * each step once for this incident:
 *
 *   1. record the timeout (the caller writes the
 *      watchdog_timeout raise outcome and the diag
 *      line),
 *   2. interrupt the raise thread, which clears any
 *      Java-level wait it sits in,
 *   3. destroy the privilege server child process
 *      where the app holds a handle,
 *   4. release the gate: the latch is counted down, the
 *      splash exits, and the app enters. The raise's
 *      outcome surfaces inside the app under the
 *      existing rules, and the bridge's own backoff
 *      re-raise (0.36.127) proceeds after entry on its
 *      existing road; the watchdog adds no retry of its
 *      own.
 *
 * Then, and only then, the last rung: the watchdog
 * gives the interrupted thread a grace to die (the
 * caller derives it from the starter road's connect
 * timeout, the longest any single native network call
 * there may run). A thread still alive after the grace
 * is inside a call no interrupt can reach, so the
 * policy decides: restart the app process once per
 * boot, or fail the gate open for the rest of the boot.
 * The caller performs the decision and owns the
 * markers; this class only guarantees the decision is
 * reached at most once per incident and that the
 * restart is never the first resort.
 *
 * One honest limit, stated in the DRIFT: the watchdog
 * thread is itself Java. A hang that wedged the whole
 * process (not just the raise thread) is outside what
 * any in-process watchdog can see; that class of
 * failure is the platform's own app-not-responding
 * road, not this one's.
 */
public final class LaunchRaiseWatchdog {

    /** The shell's half of the ladder. Every method is
     *  called at most once per incident, in the order
     *  the ladder lists, on the watchdog thread. */
    public interface Actions {
        /** Ladder step 1: record the timeout on the
         *  diag channel and in the persisted raise
         *  state, with the watchdog_timeout word. */
        void recordTimeout();

        /** Ladder step 2: interrupt the raise thread. */
        void interruptRaise();

        /** Ladder step 3: destroy the privilege server
         *  child process if the app holds its handle;
         *  a no-op where it holds none. */
        void destroyChildProcess();

        /** Ladder step 4: count the gate latch down so
         *  the splash exits and the app enters. */
        void releaseGate();

        /** Whether the named switch
         *  opening_gate_restart_enabled is on. */
        boolean restartEnabled();

        /** Whether this boot has already spent its one
         *  app-process restart (the caller's persisted
         *  once-per-boot marker). */
        boolean restartUsedThisBoot();

        /** The last rung, restart form: the caller
         *  persists the once-per-boot marker, schedules
         *  the relaunch, and kills the app process. The
         *  stuck native call lives in the app process,
         *  so the kill clears it. */
        void restartAppProcess();

        /** The last rung, fail-open form: the caller
         *  persists the boot's fail-open marker, so the
         *  gate stops waiting on the bridge for the rest
         *  of the boot and the app enters without it. */
        void failOpenForBoot();
    }

    private LaunchRaiseWatchdog() {}

    /**
     * Arms the watchdog on its own daemon thread and
     * returns that thread. The thread ends when the
     * latch lands, when the ladder has run, or when it
     * is itself interrupted (process teardown); it
     * never outlives the incident it guards.
     */
    public static Thread start(final CountDownLatch latch,
                               final Thread raiseThread,
                               final long boundMs,
                               final long graceMs,
                               final Actions actions) {
        Thread watchdog = new Thread(() -> {
            boolean landed;
            try {
                landed = latch.await(
                    Math.max(1L, boundMs),
                    TimeUnit.MILLISECONDS);
            } catch (InterruptedException e) {
                // The watchdog itself was asked to stop;
                // the incident is over either way.
                return;
            }
            if (landed) return;
            runLadder(raiseThread, graceMs, actions);
        });
        watchdog.setDaemon(true);
        watchdog.setName("alpha83-opening-gate-watchdog");
        watchdog.start();
        return watchdog;
    }

    /** The ladder, in order. Visible for the suite. */
    static void runLadder(Thread raiseThread, long graceMs,
                          Actions actions) {
        actions.recordTimeout();
        actions.interruptRaise();
        actions.destroyChildProcess();
        actions.releaseGate();
        // The last rung waits for the interrupt to do
        // its work: a Java-level wait dies at once, and
        // a native network call dies by its own timeout,
        // inside the grace. Only a thread still alive
        // after that is in a call nothing can reach.
        if (raiseThread != null) {
            try {
                raiseThread.join(Math.max(0L, graceMs));
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
            if (!raiseThread.isAlive()) return;
        }
        int decision = OpeningWatchdogPolicy.stuckDecision(
            actions.restartEnabled(),
            actions.restartUsedThisBoot());
        if (decision == OpeningWatchdogPolicy.STUCK_RESTART) {
            actions.restartAppProcess();
        } else {
            actions.failOpenForBoot();
        }
    }
}

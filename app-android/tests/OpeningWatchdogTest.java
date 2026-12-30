package net.itak.phoneagent;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Seam tests for the opening gate watchdog (0.36.129),
 * run on a plain JVM with no Android runtime:
 *
 *   javac -encoding UTF-8 -d /tmp/opening-watchdog-test \
 *     app-android/src/net/itak/phoneagent/OpeningWatchdogPolicy.java \
 *     app-android/src/net/itak/phoneagent/LaunchRaiseWatchdog.java \
 *     app-android/tests/OpeningWatchdogTest.java
 *   java -cp /tmp/opening-watchdog-test \
 *     net.itak.phoneagent.OpeningWatchdogTest
 *
 * They pin the fail-open invariant David ordered: the
 * splash gate can never hold forever. A raise that
 * lands, even slowly, never hears from the watchdog. A
 * raise that never lands is recorded, interrupted,
 * stripped of any child process, and released at the
 * bound; a thread still stuck after the interrupt gets
 * exactly one app-process restart per boot, and a
 * second hang in the same boot fails the gate open
 * instead of restarting again.
 */
public final class OpeningWatchdogTest {

    private static int failures = 0;

    private static void expectTrue(String label, boolean value) {
        if (value) {
            System.out.println("PASS " + label);
        } else {
            failures++;
            System.out.println("FAIL " + label + ": expected true");
        }
    }

    private static void expectEquals(String label, Object want,
                                     Object got) {
        if (want.equals(got)) {
            System.out.println("PASS " + label);
        } else {
            failures++;
            System.out.println("FAIL " + label + ": want "
                + want + " got " + got);
        }
    }

    /** The shell's half of the ladder, faked: it records
     *  the order the steps ran in, carries the boot's
     *  restart marker the way the persisted prefs do
     *  (the restart spends it), and really counts the
     *  gate latch down on release, as the shell does. */
    private static final class FakeActions
            implements LaunchRaiseWatchdog.Actions {
        final List<String> order =
            Collections.synchronizedList(new ArrayList<>());
        final CountDownLatch latch;
        volatile Thread raiseThread;
        volatile boolean restartEnabled = true;
        volatile boolean restartUsed = false;
        volatile int restartCount = 0;
        volatile long releasedAtNanos = -1;

        FakeActions(CountDownLatch latch) {
            this.latch = latch;
        }

        @Override public void recordTimeout() {
            order.add("record");
        }

        @Override public void interruptRaise() {
            order.add("interrupt");
            Thread t = raiseThread;
            if (t != null) t.interrupt();
        }

        @Override public void destroyChildProcess() {
            order.add("destroy");
        }

        @Override public void releaseGate() {
            order.add("release");
            releasedAtNanos = System.nanoTime();
            latch.countDown();
        }

        @Override public boolean restartEnabled() {
            return restartEnabled;
        }

        @Override public boolean restartUsedThisBoot() {
            return restartUsed;
        }

        @Override public void restartAppProcess() {
            order.add("restart");
            restartCount++;
            // The shell persists the once-per-boot
            // marker before it kills the process.
            restartUsed = true;
        }

        @Override public void failOpenForBoot() {
            order.add("failopen");
        }

        List<String> orderSnapshot() {
            synchronized (order) {
                return new ArrayList<>(order);
            }
        }
    }

    /** A raise thread stuck the Java way: it sleeps and
     *  the interrupt ends it. It never lands the latch
     *  itself, so only the watchdog can release it. */
    private static Thread interruptibleRaise() {
        Thread t = new Thread(() -> {
            try {
                Thread.sleep(60_000);
            } catch (InterruptedException e) {
                // The interrupt cleared the wait; the
                // raise is over, without landing.
            }
        });
        t.setDaemon(true);
        return t;
    }

    /** A raise thread stuck the native way: the
     *  interrupt lands and changes nothing, the call
     *  never returns. The test's stop flag is the only
     *  way out, standing in for the process kill the
     *  real ladder answers with. */
    private static Thread stuckRaise(AtomicBoolean stop) {
        Thread t = new Thread(() -> {
            while (!stop.get()) {
                try {
                    Thread.sleep(25);
                } catch (InterruptedException ignored) {
                    // Swallowed on purpose: this is the
                    // hang the watchdog exists for.
                }
            }
        });
        t.setDaemon(true);
        return t;
    }

    private static void joinQuietly(Thread t, long ms) {
        try {
            t.join(ms);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    public static void main(String[] args) {
        // ---- The policy pins --------------------------
        expectEquals("watchdog word is the raise word",
            "watchdog_timeout",
            OpeningWatchdogPolicy.RAISE_WORD_WATCHDOG_TIMEOUT);
        expectEquals("fallback bound mirrors the setting",
            600_000L, OpeningWatchdogPolicy.FALLBACK_WATCHDOG_MS);
        expectTrue("fallback restart mirrors the setting",
            OpeningWatchdogPolicy.FALLBACK_RESTART_ENABLED);
        expectEquals("zero bound falls back",
            600_000L, OpeningWatchdogPolicy.boundOrFallback(0));
        expectEquals("negative bound falls back",
            600_000L, OpeningWatchdogPolicy.boundOrFallback(-5));
        expectEquals("positive bound is honored",
            1_234L, OpeningWatchdogPolicy.boundOrFallback(1_234));
        expectTrue("gate armed in a clean boot",
            OpeningWatchdogPolicy.gateArmed(false));
        expectTrue("gate not armed once failed open",
            !OpeningWatchdogPolicy.gateArmed(true));
        expectEquals("stuck, restart on and unspent: restart",
            OpeningWatchdogPolicy.STUCK_RESTART,
            OpeningWatchdogPolicy.stuckDecision(true, false));
        expectEquals("stuck, restart already spent: fail open",
            OpeningWatchdogPolicy.STUCK_FAIL_OPEN,
            OpeningWatchdogPolicy.stuckDecision(true, true));
        expectEquals("stuck, restart switched off: fail open",
            OpeningWatchdogPolicy.STUCK_FAIL_OPEN,
            OpeningWatchdogPolicy.stuckDecision(false, false));

        // ---- The healthy path is untouched ------------
        {
            CountDownLatch latch = new CountDownLatch(1);
            FakeActions actions = new FakeActions(latch);
            Thread raise = new Thread(() -> {
                try {
                    Thread.sleep(400);
                } catch (InterruptedException ignored) {}
                latch.countDown();
            });
            raise.setDaemon(true);
            actions.raiseThread = raise;
            raise.start();
            Thread watchdog = LaunchRaiseWatchdog.start(
                latch, raise, 5_000, 100, actions);
            joinQuietly(watchdog, 3_000);
            expectTrue("healthy raise: watchdog stood down",
                !watchdog.isAlive());
            expectEquals("healthy raise: no ladder step ran",
                List.of(), actions.orderSnapshot());
        }

        // ---- A slow but healthy raise is untouched ----
        {
            CountDownLatch latch = new CountDownLatch(1);
            FakeActions actions = new FakeActions(latch);
            Thread raise = new Thread(() -> {
                try {
                    Thread.sleep(600);
                } catch (InterruptedException ignored) {}
                latch.countDown();
            });
            raise.setDaemon(true);
            actions.raiseThread = raise;
            raise.start();
            Thread watchdog = LaunchRaiseWatchdog.start(
                latch, raise, 2_000, 100, actions);
            joinQuietly(watchdog, 4_000);
            expectEquals("slow healthy raise: no ladder step ran",
                List.of(), actions.orderSnapshot());
        }

        // ---- A Java-level hang: the ladder clears it --
        {
            CountDownLatch latch = new CountDownLatch(1);
            FakeActions actions = new FakeActions(latch);
            Thread raise = interruptibleRaise();
            actions.raiseThread = raise;
            raise.start();
            long started = System.nanoTime();
            Thread watchdog = LaunchRaiseWatchdog.start(
                latch, raise, 200, 2_000, actions);
            joinQuietly(watchdog, 5_000);
            expectTrue("java hang: watchdog finished",
                !watchdog.isAlive());
            expectEquals("java hang: ladder ran in order",
                List.of("record", "interrupt", "destroy",
                    "release"),
                actions.orderSnapshot());
            expectEquals("java hang: the gate latch released",
                0L, latch.getCount());
            long elapsedMs = TimeUnit.NANOSECONDS.toMillis(
                actions.releasedAtNanos - started);
            expectTrue("java hang: release came at the bound,"
                + " not before (elapsed " + elapsedMs + " ms)",
                elapsedMs >= 180);
            expectTrue("java hang: the interrupt killed the"
                + " raise thread", !raise.isAlive());
        }

        // ---- A native hang: one restart per boot ------
        AtomicBoolean stop = new AtomicBoolean(false);
        FakeActions bootActions;
        {
            CountDownLatch latch = new CountDownLatch(1);
            bootActions = new FakeActions(latch);
            Thread raise = stuckRaise(stop);
            bootActions.raiseThread = raise;
            raise.start();
            Thread watchdog = LaunchRaiseWatchdog.start(
                latch, raise, 200, 300, bootActions);
            joinQuietly(watchdog, 5_000);
            expectTrue("native hang: watchdog finished",
                !watchdog.isAlive());
            expectEquals("native hang: ladder ran in order,"
                + " restart last",
                List.of("record", "interrupt", "destroy",
                    "release", "restart"),
                bootActions.orderSnapshot());
            expectEquals("native hang: the gate latch released",
                0L, latch.getCount());
            expectEquals("native hang: exactly one restart",
                1, bootActions.restartCount);
        }

        // ---- A second hang in the same boot fails open -
        {
            CountDownLatch latch = new CountDownLatch(1);
            // Same boot: the same marker store, so the
            // restart the first incident spent is spent.
            FakeActions second = new FakeActions(latch);
            second.restartEnabled =
                bootActions.restartEnabled;
            second.restartUsed = bootActions.restartUsed;
            second.restartCount = bootActions.restartCount;
            Thread raise = stuckRaise(stop);
            second.raiseThread = raise;
            raise.start();
            Thread watchdog = LaunchRaiseWatchdog.start(
                latch, raise, 200, 300, second);
            joinQuietly(watchdog, 5_000);
            expectEquals("second hang: fails open, no restart",
                List.of("record", "interrupt", "destroy",
                    "release", "failopen"),
                second.orderSnapshot());
            expectEquals("second hang: still one restart"
                + " for the boot", 1, second.restartCount);
            stop.set(true);
        }

        // ---- Restart switched off: fail open ----------
        {
            CountDownLatch latch = new CountDownLatch(1);
            FakeActions actions = new FakeActions(latch);
            actions.restartEnabled = false;
            AtomicBoolean stop2 = new AtomicBoolean(false);
            Thread raise = stuckRaise(stop2);
            actions.raiseThread = raise;
            raise.start();
            Thread watchdog = LaunchRaiseWatchdog.start(
                latch, raise, 200, 300, actions);
            joinQuietly(watchdog, 5_000);
            expectEquals("restart off: fails open, no restart",
                List.of("record", "interrupt", "destroy",
                    "release", "failopen"),
                actions.orderSnapshot());
            expectEquals("restart off: no restart ran",
                0, actions.restartCount);
            stop2.set(true);
        }

        if (failures > 0) {
            System.out.println(failures + " FAILURES");
            System.exit(1);
        }
        System.out.println("ALL PASS");
    }
}

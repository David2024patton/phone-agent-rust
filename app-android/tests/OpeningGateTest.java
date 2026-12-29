package net.itak.phoneagent;

/**
 * Seam tests for the opening splash gate (0.36.128), run
 * on a plain JVM with no Android runtime:
 *
 *   javac -encoding UTF-8 -d /tmp/opening-gate-test \
 *     app-android/src/net/itak/phoneagent/OpeningGate.java \
 *     app-android/tests/OpeningGateTest.java
 *   java -cp /tmp/opening-gate-test \
 *     net.itak.phoneagent.OpeningGateTest
 *
 * They pin the later-of rule David ordered: the splash
 * hands off only when BOTH the emblem pass has finished
 * and startup loading has reported ready, whichever
 * lands second; neither side alone hands off; the
 * handoff decision is handed out exactly once.
 */
public final class OpeningGateTest {

    private static int failures = 0;

    private static void expectTrue(String label, boolean value) {
        if (value) {
            System.out.println("PASS " + label);
        } else {
            failures++;
            System.out.println("FAIL " + label + ": expected true");
        }
    }

    private static void expectFalse(String label, boolean value) {
        if (!value) {
            System.out.println("PASS " + label);
        } else {
            failures++;
            System.out.println("FAIL " + label + ": expected false");
        }
    }

    public static void main(String[] args) {
        // Loading first: the emblem still has to finish.
        OpeningGate loadingFirst = new OpeningGate();
        expectFalse("loading alone does not hand off",
            loadingFirst.loadingReady());
        expectTrue("loading is recorded ready",
            loadingFirst.isLoadingReady());
        expectFalse("emblem not done yet",
            loadingFirst.isEmblemDone());
        expectTrue("emblem finishing second hands off",
            loadingFirst.emblemDone());
        expectTrue("gate latched handed off",
            loadingFirst.isHandedOff());

        // Emblem first: loading still has to report.
        OpeningGate emblemFirst = new OpeningGate();
        expectFalse("emblem alone does not hand off",
            emblemFirst.emblemDone());
        expectTrue("loading finishing second hands off",
            emblemFirst.loadingReady());

        // The decision is handed out exactly once: late
        // duplicate marks on either side return false.
        expectFalse("duplicate emblem mark after handoff",
            emblemFirst.emblemDone());
        expectFalse("duplicate loading mark after handoff",
            emblemFirst.loadingReady());

        // Repeated marks before completion are harmless:
        // the gate still completes on the other side.
        OpeningGate repeated = new OpeningGate();
        expectFalse("first emblem mark waits",
            repeated.emblemDone());
        expectFalse("second emblem mark still waits",
            repeated.emblemDone());
        expectTrue("loading completes a repeated gate",
            repeated.loadingReady());

        if (failures > 0) {
            System.out.println(failures + " FAILURES");
            System.exit(1);
        }
        System.out.println("ALL PASS");
    }
}

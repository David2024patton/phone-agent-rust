package net.itak.phoneagent;

import net.itak.phoneagent.runui.RunFacts;
import net.itak.phoneagent.runui.SpeedPill;

/**
 * Standalone tests for RunFacts and SpeedPill, the run
 * surface's pure arithmetic (0.36.144): the Thoughts
 * figure ladder, the segment outcomes and counts, the
 * duration stamps, and the speed pill's rate. No Android
 * runtime is needed: compile this file together with
 * RunFacts.java and SpeedPill.java and run it.
 *
 *   javac -d /tmp/rft \
 *       src/net/itak/phoneagent/runui/RunFacts.java \
 *       src/net/itak/phoneagent/runui/SpeedPill.java \
 *       tests/RunFactsTest.java
 *   java -cp /tmp/rft net.itak.phoneagent.RunFactsTest
 *
 * The honesty shapes pinned: a reported reasoning count
 * is exact, counted bytes estimate and say so by kind, a
 * step with neither shows no figure, and a rate exists
 * only from real counts over real time.
 */
public final class RunFactsTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // The Thoughts figure ladder.
        check("reported reasoning is exact",
            RunFacts.thoughtFigureKind(25, 96) == RunFacts.FIGURE_EXACT);
        check("exact figure is the count",
            RunFacts.thoughtTokens(RunFacts.FIGURE_EXACT, 25, 96, 4) == 25);
        check("bytes alone estimate",
            RunFacts.thoughtFigureKind(-1, 96)
                == RunFacts.FIGURE_ESTIMATED);
        check("estimated figure divides by the house divisor",
            RunFacts.thoughtTokens(RunFacts.FIGURE_ESTIMATED, -1, 96, 4)
                == 24);
        check("neither gives no figure",
            RunFacts.thoughtFigureKind(-1, 0) == RunFacts.FIGURE_NONE);
        check("no figure is zero",
            RunFacts.thoughtTokens(RunFacts.FIGURE_NONE, -1, 0, 4) == 0);
        check("a reported zero is exact, not missing",
            RunFacts.thoughtFigureKind(0, 0) == RunFacts.FIGURE_EXACT);

        // Segments and counts.
        check("an ok step is done",
            RunFacts.segmentFor(true) == RunFacts.SEG_DONE);
        check("a failed step is failed in place",
            RunFacts.segmentFor(false) == RunFacts.SEG_FAILED);
        boolean[] oks = {true, false, true, false};
        check("failure count", RunFacts.failedCount(oks) == 2);
        check("done count", RunFacts.doneCount(oks) == 2);
        check("no steps, no failures",
            RunFacts.failedCount(null) == 0
                && RunFacts.failedCount(new boolean[0]) == 0);

        // Duration stamps.
        check("sub-second stamps read in ms",
            "240ms".equals(RunFacts.durationStamp(240)));
        check("seconds round", "3s".equals(RunFacts.durationStamp(3400))
            && "2s".equals(RunFacts.durationStamp(1500)));
        check("no duration, no stamp",
            RunFacts.durationStamp(-1).isEmpty());

        // The speed pill.
        check("rate from real counts and time",
            SpeedPill.tokensPerSecond(802, 2000) == 401);
        check("label carries the unit",
            "401 tk/s".equals(SpeedPill.label(401)));
        check("no counts, no rate",
            SpeedPill.tokensPerSecond(-1, 2000) == -1);
        check("no time, no rate",
            SpeedPill.tokensPerSecond(100, 0) == -1);

        System.out.println("RunFactsTest: " + passed + " checks passed");
    }
}

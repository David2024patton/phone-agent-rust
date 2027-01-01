package net.itak.phoneagent;

/**
 * Standalone tests for ProgressPercent, the pure percent
 * math behind the bars that carry their percent on the
 * bar itself (0.36.146). No Android runtime is needed:
 * compile this file together with ProgressPercent.java
 * and run it.
 *
 *   javac -d /tmp/ppt ProgressPercent.java ProgressPercentTest.java
 *   java -cp /tmp/ppt net.itak.phoneagent.ProgressPercentTest
 *
 * The shapes pinned: a percent exists only against a
 * true total (an unknown total reads -1, an empty label,
 * and a zero permille, so the bar over it stays
 * indeterminate and numberless); the endpoints land
 * exactly (0 of N is 0%, N of N is 100%); overruns and
 * negatives clamp instead of printing nonsense; the
 * update-sized numbers (a 153 MB APK) round the way the
 * dialog's own text line rounds.
 */
public final class ProgressPercentTest {

    private static int passed = 0;

    private static void check(boolean cond, String what) {
        if (!cond) throw new AssertionError("FAILED: " + what);
        passed++;
    }

    private static void eq(long actual, long expected, String what) {
        if (actual != expected) {
            throw new AssertionError("FAILED: " + what
                + " expected=" + expected + " actual=" + actual);
        }
        passed++;
    }

    public static void main(String[] args) {
        // No true percent without a true total.
        eq(ProgressPercent.percent(0, 0), -1, "zero total");
        eq(ProgressPercent.percent(50, 0), -1, "zero total with bytes");
        eq(ProgressPercent.percent(50, -1), -1, "negative total");
        check(ProgressPercent.label(50, 0).isEmpty(),
            "no label without a total");
        eq(ProgressPercent.permille(50, 0), 0, "no permille without a total");

        // Endpoints land exactly.
        eq(ProgressPercent.percent(0, 153_573_785L), 0, "nothing yet");
        eq(ProgressPercent.percent(153_573_785L, 153_573_785L), 100,
            "the whole file");
        eq(ProgressPercent.permille(153_573_785L, 153_573_785L), 1000,
            "full permille");
        check(ProgressPercent.label(153_573_785L, 153_573_785L)
            .equals("100%"), "full label");

        // The middle rounds down, like the dialog text.
        eq(ProgressPercent.percent(37_600_000L, 153_573_785L), 24,
            "a quarter of the update");
        eq(ProgressPercent.percent(76_786_893L, 153_573_785L), 50,
            "half of the update (rounded up byte)");
        eq(ProgressPercent.percent(1, 3), 33, "a third");
        eq(ProgressPercent.permille(1, 3), 333, "a third in permille");
        check(ProgressPercent.label(1, 3).equals("33%"), "third label");

        // Overruns and negatives clamp, never print nonsense.
        eq(ProgressPercent.percent(200, 100), 100, "overrun clamps to 100");
        eq(ProgressPercent.permille(200, 100), 1000,
            "overrun permille clamps");
        eq(ProgressPercent.percent(-5, 100), 0, "negative done clamps to 0");

        System.out.println("ProgressPercentTest: " + passed + " checks passed");
    }
}

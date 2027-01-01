package net.itak.phoneagent.runui;

/**
 * The run surface's pure arithmetic (0.36.144): which
 * token figure a step's Thoughts row may show, and the
 * work summary's counts and segment outcomes. The JSON
 * reading lives in RunRender; every decision that could
 * invent a number lives here, in plain primitives, so the
 * standalone suite can pin it.
 *
 * The honesty rules these methods carry:
 * - A Thoughts row shows the door's reported reasoning
 *   count when it reported one (exact), an estimate from
 *   the counted reasoning bytes when it did not (marked
 *   estimated), and no token figure at all when neither
 *   exists. A step that did not think gets no row.
 * - A segment is failed only when its step's record says
 *   the step failed; done only when it says it finished.
 *   Steps are counted from the records, never inferred
 *   from the plan or the tool events.
 */
public final class RunFacts {
    private RunFacts() {}

    // Thoughts figure kinds.
    public static final int FIGURE_NONE = 0;
    public static final int FIGURE_EXACT = 1;
    public static final int FIGURE_ESTIMATED = 2;

    // Segment outcomes.
    public static final int SEG_TODO = 0;
    public static final int SEG_DONE = 1;
    public static final int SEG_FAILED = 2;

    /**
     * The figure kind for one step's Thoughts row:
     * EXACT when the door reported a reasoning token
     * count, ESTIMATED when reasoning bytes were counted
     * at the wire, NONE when neither exists (the row then
     * shows its seconds only). A step that did not think
     * is the caller's separate check; this answers only
     * the figure question.
     */
    public static int thoughtFigureKind(long reasoningTokens,
                                        long reasoningBytes) {
        if (reasoningTokens >= 0) return FIGURE_EXACT;
        if (reasoningBytes > 0) return FIGURE_ESTIMATED;
        return FIGURE_NONE;
    }

    /**
     * The token figure for the kind: the reported count
     * itself for EXACT, the byte count divided by the
     * house chars-per-token divisor for ESTIMATED, and 0
     * for NONE (the caller renders no figure).
     */
    public static long thoughtTokens(int kind, long reasoningTokens,
                                     long reasoningBytes,
                                     int charsPerToken) {
        if (kind == FIGURE_EXACT) return reasoningTokens;
        if (kind == FIGURE_ESTIMATED) {
            int divisor = charsPerToken <= 0 ? 4 : charsPerToken;
            return reasoningBytes / divisor;
        }
        return 0;
    }

    /** One segment's outcome from its step's ok flag. */
    public static int segmentFor(boolean stepOk) {
        return stepOk ? SEG_DONE : SEG_FAILED;
    }

    /**
     * The bar's segments from per-attempt step records:
     * one segment per step NUMBER, in step order, the
     * last attempt's outcome standing for the step. A
     * step the loop retried reports once per attempt;
     * the bar and the failure count speak of steps, not
     * attempts, so the attempts collapse here.
     */
    public static int[] collapseSegments(int[] stepNumbers,
                                         boolean[] attemptOks) {
        if (stepNumbers == null || attemptOks == null) {
            return new int[0];
        }
        int n = Math.min(stepNumbers.length, attemptOks.length);
        // Distinct step numbers, ascending.
        int[] steps = new int[n];
        int count = 0;
        for (int i = 0; i < n; i++) {
            int s = stepNumbers[i];
            boolean seen = false;
            for (int j = 0; j < count; j++) {
                if (steps[j] == s) { seen = true; break; }
            }
            if (!seen) {
                int k = count++;
                while (k > 0 && steps[k - 1] > s) {
                    steps[k] = steps[k - 1];
                    k--;
                }
                steps[k] = s;
            }
        }
        int[] out = new int[count];
        for (int j = 0; j < count; j++) {
            boolean ok = true;
            for (int i = 0; i < n; i++) {
                if (stepNumbers[i] == steps[j]) ok = attemptOks[i];
            }
            out[j] = segmentFor(ok);
        }
        return out;
    }

    /** How many of the step outcomes failed. */
    public static int failedCount(boolean[] stepOks) {
        int n = 0;
        if (stepOks != null) {
            for (boolean ok : stepOks) if (!ok) n++;
        }
        return n;
    }

    /** How many of the step outcomes finished. */
    public static int doneCount(boolean[] stepOks) {
        int n = 0;
        if (stepOks != null) {
            for (boolean ok : stepOks) if (ok) n++;
        }
        return n;
    }

    /**
     * The duration stamp for a measured duration: whole
     * seconds at a second or more ("3s"), tenths under a
     * second would read as nothing, so sub-second stamps
     * show milliseconds ("240ms"). A negative duration is
     * no stamp (empty string): the record did not carry
     * one.
     */
    public static String durationStamp(long durationMs) {
        if (durationMs < 0) return "";
        if (durationMs < 1000) return durationMs + "ms";
        return Math.round(durationMs / 1000.0) + "s";
    }
}

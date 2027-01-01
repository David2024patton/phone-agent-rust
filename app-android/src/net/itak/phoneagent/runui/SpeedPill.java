package net.itak.phoneagent.runui;

/**
 * The speed pill's math (0.36.144): tokens per second for
 * the current reply, from the door's real reported counts
 * and the elapsed time. Pure arithmetic, so the standalone
 * suite can pin it. A rate exists only when both inputs
 * are real: a door that reports no counts, or no time
 * elapsed yet, yields no pill, never an invented number.
 */
public final class SpeedPill {
    private SpeedPill() {}

    /** The pill's unit wording. */
    public static final String UNIT = " tk/s";

    /**
     * Tokens per second, rounded to the nearest whole
     * number, or -1 when the rate cannot be computed from
     * real inputs (completion tokens unreported, or no
     * measurable elapsed time).
     */
    public static long tokensPerSecond(long completionTokens,
                                        long elapsedMs) {
        if (completionTokens < 0 || elapsedMs <= 0) return -1;
        return Math.round(completionTokens * 1000.0 / elapsedMs);
    }

    /** The pill label for a computed rate. */
    public static String label(long tokensPerSecond) {
        return tokensPerSecond + UNIT;
    }
}

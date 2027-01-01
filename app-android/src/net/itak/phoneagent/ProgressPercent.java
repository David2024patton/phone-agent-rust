package net.itak.phoneagent;

/**
 * The percent math behind every progress bar that shows
 * its percent on the bar itself (0.36.146). Pure and
 * static, so the standalone suite pins it without an
 * Android runtime.
 *
 * The one rule: a percent exists only when a true total
 * exists. A download with an unknown total, a phase with
 * no byte count behind it, and Android's own install step
 * (which reports no percent at all) all read as "no true
 * percent" here, and the bar over them stays indeterminate
 * and numberless. A made-up number is never an option.
 */
public final class ProgressPercent {

    private ProgressPercent() {}

    /** Percent done, 0 to 100, or -1 when the total is
     *  unknown or not positive and no true percent exists. */
    public static int percent(long done, long total) {
        if (total <= 0) return -1;
        long p = done * 100 / total;
        if (p < 0) return 0;
        if (p > 100) return 100;
        return (int) p;
    }

    /** Progress in thousandths (the bars' max is 1000),
     *  clamped to 0..1000; 0 when no true percent exists. */
    public static int permille(long done, long total) {
        if (total <= 0) return 0;
        long p = done * 1000 / total;
        if (p < 0) return 0;
        if (p > 1000) return 1000;
        return (int) p;
    }

    /** The label the bar carries: "NN%", or empty when no
     *  true percent exists (the bar then shows no number). */
    public static String label(long done, long total) {
        int p = percent(done, total);
        return p < 0 ? "" : p + "%";
    }
}

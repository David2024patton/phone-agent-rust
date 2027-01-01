package net.itak.phoneagent;

import java.math.BigDecimal;
import java.math.RoundingMode;
import java.util.List;
import java.util.Locale;

/**
 * The pure math and words half of the reply cache
 * surface (0.36.145): the per-request usage rows a run
 * record carries, summed the way the original app sums
 * them, with its label, percent, and money shapes. No
 * Android imports, so the standalone suite in
 * app-android/tests pins every rule here.
 *
 * The honesty rules are the point: a row counts only
 * when the door reported a cache figure for it and
 * its counts are consistent; a reply whose door
 * reported no cache figures gets no pill at all, never
 * an invented number; and a cost the rows cannot
 * price reads Unavailable, never a guess.
 */
public final class CacheUsage {
    private CacheUsage() {}

    // The surface's words, named once.
    public static final String LABEL_HIT = "Cache hit";
    public static final String LABEL_MISSED = "Cache missed";
    public static final String LABEL_UNAVAILABLE = "Cache unavailable";
    public static final String LABEL_PARTIAL = "partial";
    public static final String LABEL_LAST_COMPLETED = "last completed";
    public static final String LABEL_LAST_COMPLETED_REQUEST =
        "Last completed request";
    public static final String LABEL_COST_HIT = "Cache-hit cost this turn";
    public static final String LABEL_COST_INPUT = "Input cost this turn";
    public static final String LABEL_UNAVAILABLE = "Unavailable";
    public static final String NOTE_HIT =
        "Estimated cached reads only, excluding output and cache writes.";
    public static final String NOTE_MISS =
        "Estimated uncached input only, excluding output and cache writes.";
    public static final String SERVED_MIDDLE = " of ";
    public static final String SERVED_END =
        " input tokens served from cache";
    public static final String REQUEST_PREFIX = "Request ";
    public static final String CACHED_SUFFIX = " cached";
    public static final String EST_PREFIX = "est. ";
    public static final String UNKNOWN_SUFFIX =
        " requests did not report cache usage.";

    /** One request's row, as stored on the run record. */
    public static final class Row {
        public final long input;
        public final long cached;
        public final long cacheWrite;
        public final boolean reported;
        /** Priced cached-read cost in USD, or null when
         *  the request carried nothing to price. */
        public final Double readCost;
        /** Priced uncached-input cost in USD, or null
         *  under the same rule. */
        public final Double inputCost;

        public Row(long input, long cached, long cacheWrite,
                   boolean reported, Double readCost, Double inputCost) {
            this.input = input;
            this.cached = cached;
            this.cacheWrite = cacheWrite;
            this.reported = reported;
            this.readCost = readCost;
            this.inputCost = inputCost;
        }
    }

    /** The summary over one reply's rows. */
    public static final class Summary {
        /** Every row the record carries. */
        public final int total;
        /** Rows that reported consistent cache counts. */
        public final int valid;
        /** Rows that reported no usable cache counts. */
        public final int unknown;
        /** Summed input over the valid rows. */
        public final long inputTokens;
        /** Summed cached reads over the valid rows. */
        public final long cachedTokens;
        /** Summed priced halves; null when any valid
         *  row is unpriced, so the card reads
         *  Unavailable instead of a partial price
         *  dressed as a total. */
        public final Double readCost;
        public final Double inputCost;

        Summary(int total, int valid, long inputTokens, long cachedTokens,
                Double readCost, Double inputCost) {
            this.total = total;
            this.valid = valid;
            this.unknown = total - valid;
            this.inputTokens = inputTokens;
            this.cachedTokens = cachedTokens;
            this.readCost = readCost;
            this.inputCost = inputCost;
        }

        /** True when at least one row reported usable
         *  cache counts, so a rate exists at all. */
        public boolean hasRate() {
            return valid > 0;
        }

        /** True when the valid rows served anything
         *  from cache. */
        public boolean hit() {
            return hasRate() && cachedTokens > 0;
        }

        /** The pill exists only when the summary can
         *  say something true: a rate, or the plain
         *  fact that requests went unreported. */
        public boolean pillVisible() {
            return hasRate() || unknown > 0;
        }

        /** The pill and card label: the hit rate, the
         *  plain miss, or the plain unavailable, with
         *  the partial marker when some requests went
         *  unreported beside a real rate. */
        public String label() {
            if (!hasRate()) return LABEL_UNAVAILABLE;
            String base = cachedTokens == 0 ? LABEL_MISSED
                : LABEL_HIT + " · " + cachePercentage(cachedTokens, inputTokens) + "%";
            return unknown > 0 ? base + " · " + LABEL_PARTIAL : base;
        }
    }

    /** A row counts only when the door reported a
     *  cache figure for it and the counts are
     *  consistent: a positive input, the cached part
     *  inside it, and the writes inside what the reads
     *  left. Anything else is an unknown row. */
    public static boolean rowValid(Row r) {
        return r != null && r.reported && r.input > 0
            && r.cached >= 0 && r.cached <= r.input
            && r.cacheWrite >= 0 && r.cacheWrite <= r.input - r.cached;
    }

    /** Sum the rows into the reply's summary, the
     *  original's rules: only valid rows feed the
     *  counts and the costs, and one unpriced valid
     *  row makes its whole cost unavailable. */
    public static Summary summarize(List<Row> rows) {
        long input = 0;
        long cached = 0;
        int valid = 0;
        double readSum = 0;
        double inputSum = 0;
        boolean readPriced = true;
        boolean inputPriced = true;
        int total = rows == null ? 0 : rows.size();
        if (rows != null) {
            for (Row r : rows) {
                if (!rowValid(r)) continue;
                valid++;
                input += r.input;
                cached += r.cached;
                if (r.readCost == null) readPriced = false;
                else readSum += r.readCost;
                if (r.inputCost == null) inputPriced = false;
                else inputSum += r.inputCost;
            }
        }
        return new Summary(total, valid, input, cached,
            valid > 0 && readPriced ? readSum : null,
            valid > 0 && inputPriced ? inputSum : null);
    }

    /** The label for one row on its own: the hit rate,
     *  the plain miss, or unavailable when the row
     *  reported nothing usable. The running pill's
     *  last-completed words and the card's
     *  last-completed line both read this. */
    public static String rowLabel(Row r) {
        if (!rowValid(r)) return LABEL_UNAVAILABLE;
        if (r.cached == 0) return LABEL_MISSED;
        return LABEL_HIT + " · " + cachePercentage(r.cached, r.input) + "%";
    }

    /** The running pill's words: the last row's own
     *  label behind the last-completed marker, the
     *  original's shape while a turn is still going. */
    public static String runningPillLabel(List<Row> rows) {
        Row last = rows == null || rows.isEmpty()
            ? null : rows.get(rows.size() - 1);
        return rowLabel(last) + " · " + LABEL_LAST_COMPLETED;
    }

    /** The percent shape: two decimals at most, a full
     *  hundred only when every input token was served
     *  from cache, the under-a-hundredth marker below
     *  that, and never a rounded-up hundred. */
    public static String cachePercentage(long cached, long input) {
        if (input <= 0) return "0";
        if (cached >= input) return "100";
        double percentage = cached * 100.0 / input;
        if (percentage < 0.01) return "<0.01";
        return BigDecimal.valueOf(Math.min(percentage, 99.99))
            .setScale(2, RoundingMode.HALF_UP)
            .stripTrailingZeros()
            .toPlainString();
    }

    /** The money shape: a plain zero, the
     *  under-a-ten-thousandth marker, else four
     *  decimals. */
    public static String formatMoney(double value) {
        if (value == 0.0) return "$0";
        if (value < 0.0001) return "<$0.0001";
        return String.format(Locale.US, "$%.4f", value);
    }

    /** A count with thousands separators, the card's
     *  served-from-cache line shape. */
    public static String grouped(long value) {
        return String.format(Locale.US, "%,d", value);
    }

    /** One row's cached share as a bar fraction,
     *  clamped to the bar: 0 for an unusable row. */
    public static float rowShare(Row r) {
        if (!rowValid(r)) return 0f;
        float share = (float) r.cached / (float) r.input;
        if (share < 0f) return 0f;
        if (share > 1f) return 1f;
        return share;
    }
}

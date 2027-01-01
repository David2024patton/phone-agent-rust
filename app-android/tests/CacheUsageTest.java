package net.itak.phoneagent;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Standalone tests for CacheUsage, the pure math and
 * words half of the reply cache surface (0.36.145).
 * No Android runtime is needed: compile this file
 * together with CacheUsage.java and run it.
 *
 *   javac -d /tmp/cut CacheUsage.java CacheUsageTest.java
 *   java -cp /tmp/cut net.itak.phoneagent.CacheUsageTest
 *
 * The shapes pinned: a row counts only when the door
 * reported a consistent cache figure for it; the
 * summary label is the hit rate, the plain miss, or
 * the plain unavailable, with the partial marker when
 * unreported rows stand beside a rate; the percent
 * never rounds up to a hundred it did not earn; one
 * unpriced valid row makes its whole cost
 * unavailable; and no rows at all means no pill.
 */
public final class CacheUsageTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    private static void eq(String name, String want, String got) {
        check(name + " [want: " + want + " | got: " + got + "]",
            want.equals(got));
    }

    private static CacheUsage.Row row(long input, long cached,
                                      long write, boolean reported) {
        return new CacheUsage.Row(input, cached, write, reported,
            0.001, 0.002);
    }

    private static List<CacheUsage.Row> rows(CacheUsage.Row... rs) {
        return new ArrayList<CacheUsage.Row>(Arrays.asList(rs));
    }

    public static void main(String[] args) {
        // David's reference numbers: 286015 of 309798
        // served from cache reads as 92.32%.
        eq("reference percent", "92.32",
            CacheUsage.cachePercentage(286015, 309798));
        CacheUsage.Summary ref = CacheUsage.summarize(rows(
            row(309798, 286015, 0, true)));
        eq("reference label", "Cache hit · 92.32%", ref.label());
        check("reference hit", ref.hit());
        check("reference pill visible", ref.pillVisible());
        check("reference counts", ref.inputTokens == 309798
            && ref.cachedTokens == 286015 && ref.valid == 1
            && ref.unknown == 0);

        // The percent shape: full, stripped, capped,
        // and the under-a-hundredth marker.
        eq("full cache", "100", CacheUsage.cachePercentage(50, 50));
        eq("trailing zeros stripped", "50",
            CacheUsage.cachePercentage(1, 2));
        eq("one decimal kept", "12.5",
            CacheUsage.cachePercentage(1, 8));
        eq("never a rounded hundred", "99.99",
            CacheUsage.cachePercentage(99999, 100000));
        eq("under a hundredth", "<0.01",
            CacheUsage.cachePercentage(1, 1000000));
        eq("no input", "0", CacheUsage.cachePercentage(0, 0));

        // A reported zero is a miss, not an absence.
        CacheUsage.Summary miss = CacheUsage.summarize(rows(
            row(5000, 0, 120, true)));
        eq("miss label", "Cache missed", miss.label());
        check("miss is not a hit", !miss.hit());
        check("miss pill visible", miss.pillVisible());

        // No cache figure reported at all: the rows are
        // unknown, the label is unavailable, and the
        // pill still shows that plain fact.
        CacheUsage.Summary unreported = CacheUsage.summarize(rows(
            row(5000, 0, 0, false), row(7000, 0, 0, false)));
        eq("unreported label", "Cache unavailable",
            unreported.label());
        check("unreported has no rate", !unreported.hasRate());
        check("unreported unknown count", unreported.unknown == 2);
        check("unreported pill visible", unreported.pillVisible());

        // No rows at all: no pill, the surface's
        // no-usage case.
        CacheUsage.Summary none = CacheUsage.summarize(
            new ArrayList<CacheUsage.Row>());
        check("no rows no pill", !none.pillVisible());
        check("null rows no pill",
            !CacheUsage.summarize(null).pillVisible());

        // An inconsistent row is unknown, not a rate:
        // cached beyond the input, writes beyond what
        // the reads left, a zero input.
        check("cached beyond input invalid",
            !CacheUsage.rowValid(row(100, 101, 0, true)));
        check("writes beyond remainder invalid",
            !CacheUsage.rowValid(row(100, 60, 41, true)));
        check("writes at remainder valid",
            CacheUsage.rowValid(row(100, 60, 40, true)));
        check("zero input invalid",
            !CacheUsage.rowValid(row(0, 0, 0, true)));

        // A rate beside an unreported row is partial,
        // and the sums cover the valid rows only.
        CacheUsage.Summary partial = CacheUsage.summarize(rows(
            row(1000, 500, 0, true), row(9999, 0, 0, false)));
        eq("partial label", "Cache hit · 50% · partial",
            partial.label());
        check("partial sums valid only",
            partial.inputTokens == 1000 && partial.cachedTokens == 500);

        // Costs: priced rows sum; one unpriced valid
        // row makes the whole cost unavailable.
        CacheUsage.Summary priced = CacheUsage.summarize(rows(
            new CacheUsage.Row(1000, 500, 0, true, 0.25, 0.5),
            new CacheUsage.Row(2000, 1000, 0, true, 0.25, 0.5)));
        check("priced sums", priced.readCost != null
            && priced.readCost == 0.5
            && priced.inputCost != null && priced.inputCost == 1.0);
        CacheUsage.Summary unpriced = CacheUsage.summarize(rows(
            new CacheUsage.Row(1000, 500, 0, true, null, null),
            new CacheUsage.Row(2000, 1000, 0, true, 0.25, 0.5)));
        check("one unpriced row voids the cost",
            unpriced.readCost == null && unpriced.inputCost == null);

        // The money shape.
        eq("money zero", "$0", CacheUsage.formatMoney(0.0));
        eq("money tiny", "<$0.0001", CacheUsage.formatMoney(0.00005));
        eq("money four decimals", "$1.2346",
            CacheUsage.formatMoney(1.23456));
        eq("grouped counts", "309,798", CacheUsage.grouped(309798));

        // The running words: the last row speaks, with
        // the last-completed marker.
        eq("running pill", "Cache missed · last completed",
            CacheUsage.runningPillLabel(rows(
                row(1000, 900, 0, true), row(2000, 0, 0, true))));
        eq("running last row label", "Cache hit · 90%",
            CacheUsage.rowLabel(row(1000, 900, 0, true)));
        eq("invalid row label", "Cache unavailable",
            CacheUsage.rowLabel(row(100, 0, 0, false)));

        // Bar shares clamp to the bar.
        check("share half", CacheUsage.rowShare(row(1000, 500, 0, true))
            == 0.5f);
        check("share invalid zero",
            CacheUsage.rowShare(row(100, 0, 0, false)) == 0f);

        System.out.println("CacheUsageTest: " + passed + " checks passed");
    }
}

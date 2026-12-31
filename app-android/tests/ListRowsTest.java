package net.itak.phoneagent;

import java.util.Arrays;
import java.util.Collections;

/**
 * Standalone tests for ListRowText, the pure words half
 * of the Pros and Crews list rows (0.36.137). No Android
 * runtime is needed: compile this file together with
 * ListRowText.java and run it.
 *
 *   javac -d /tmp/lrt ListRowText.java ListRowsTest.java
 *   java -cp /tmp/lrt net.itak.phoneagent.ListRowsTest
 *
 * The shapes pinned: a row never shows raw tool family
 * ids (a stored list reads as a family count), the meta
 * line joins its parts with middle dots and drops empty
 * parts, the strictness note appears only in the two
 * cases where what is in force differs from the Pro's
 * own rung, and the crew member line keeps table order.
 * The rung names and the Full access index below mirror
 * UiSettings (RUNG_NAMES, RUNG_FULL_ACCESS = 3), passed
 * in as parameters exactly as the modules pass them.
 */
public final class ListRowsTest {

    private static int passed = 0;

    private static final String[] RUNGS = {
        "Confirm everything", "Confirm risky actions",
        "Full auto", "Full access",
    };
    private static final int FULL_ACCESS = 3;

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

    public static void main(String[] args) {
        // The tool set label: the two format words, a
        // stored list by count, and the empty shapes.
        eq("tool set none word", "No tools",
            ListRowText.toolSetLabel("none"));
        eq("tool set null", "No tools",
            ListRowText.toolSetLabel(null));
        eq("tool set empty", "No tools",
            ListRowText.toolSetLabel("  "));
        eq("tool set all word", "All tools",
            ListRowText.toolSetLabel("all"));
        eq("tool set one family", "1 tool family",
            ListRowText.toolSetLabel("shell"));
        eq("tool set three families", "3 tool families",
            ListRowText.toolSetLabel("shell, files ,web"));
        eq("tool set commas only", "No tools",
            ListRowText.toolSetLabel(",,"));

        // The part join drops empties and dot spaces the rest.
        eq("join drops empties", "a \u00B7 b",
            ListRowText.joinParts("a", "", null, "b"));
        eq("join all empty", "",
            ListRowText.joinParts("", null));

        // The Pro meta line: brain, tools, strictness.
        eq("meta line full",
            "Global default brain \u00B7 No tools "
                + "\u00B7 Confirm risky actions",
            ListRowText.proMetaLine("Global default brain",
                "none", "Confirm risky actions"));
        eq("meta line no brain", "All tools \u00B7 Full auto",
            ListRowText.proMetaLine("", "all", "Full auto"));

        // Rung clamping at both ends.
        check("clamp below zero",
            ListRowText.clampRung(-2, 4) == 0);
        check("clamp above top",
            ListRowText.clampRung(9, 4) == 3);
        eq("strictness short clamps", "Full access",
            ListRowText.strictnessShort(9, RUNGS));

        // The strictness note: silent when the Pro's own
        // rung is in force.
        eq("note silent in force", "",
            ListRowText.strictnessNote(1, 1, 1, FULL_ACCESS, RUNGS));
        // A stricter Pro raises the floor past the ladder.
        eq("note raises floor", "Raises the floor to Full auto.",
            ListRowText.strictnessNote(2, 2, 1, FULL_ACCESS, RUNGS));
        // A Full access Pro under a lower ladder names
        // what is in force and why.
        eq("note full access capped",
            "In force: Confirm risky actions, because Full "
                + "access needs the ladder itself set to "
                + "Full access.",
            ListRowText.strictnessNote(3, 1, 1, FULL_ACCESS, RUNGS));
        // Full access Pro on a Full access ladder: in force.
        eq("note silent full access in force", "",
            ListRowText.strictnessNote(3, 3, 3, FULL_ACCESS, RUNGS));

        // The crew lines: table order kept, counts in words.
        eq("member line order", "Aide, Coder, Researcher",
            ListRowText.memberLine(
                Arrays.asList("Aide", "Coder", "Researcher")));
        eq("member line empty", "",
            ListRowText.memberLine(Collections.emptyList()));
        eq("count one", "1 Pro",
            ListRowText.memberCountLine(1));
        eq("count three", "3 Pros",
            ListRowText.memberCountLine(3));

        System.out.println("ListRowsTest: " + passed + " checks passed");
    }
}

package net.itak.phoneagent;

import java.util.List;

/**
 * The pure text composition for the Pros and Crews list
 * rows (0.36.137): what a row says, with no Android in it,
 * so ListRowsTest can pin every line on a plain JVM.
 * ListRows holds the drawn half; this class holds the
 * words. Every input arrives as a parameter, including
 * the rung names and the Full access rung index, so the
 * words are decided here and only here.
 */
public final class ListRowText {
    private ListRowText() {}

    /** The stored tool set word naming no tool families,
     *  the format word Pals.TOOL_SET_NONE carries. */
    public static final String TOOL_SET_NONE_WORD = "none";

    /** The stored tool set word naming every family, the
     *  format word Pals.TOOL_SET_ALL carries. */
    public static final String TOOL_SET_ALL_WORD = "all";

    /**
     * The plain words label for a Pal's stored tool set:
     * "none" names no tools, "all" names every family,
     * and a stored list names its families by count, so a
     * row never shows raw family ids.
     */
    public static String toolSetLabel(String toolSet) {
        if (toolSet == null) return "No tools";
        String t = toolSet.trim();
        if (t.isEmpty() || TOOL_SET_NONE_WORD.equals(t)) {
            return "No tools";
        }
        if (TOOL_SET_ALL_WORD.equals(t)) return "All tools";
        int n = 0;
        for (String part : t.split(",")) {
            if (!part.trim().isEmpty()) n++;
        }
        if (n == 0) return "No tools";
        return n == 1 ? "1 tool family" : n + " tool families";
    }

    /** One meta line part join: non-empty parts, dot spaced. */
    public static String joinParts(String... parts) {
        StringBuilder sb = new StringBuilder();
        for (String p : parts) {
            if (p == null || p.isEmpty()) continue;
            if (sb.length() > 0) sb.append(" \u00B7 ");
            sb.append(p);
        }
        return sb.toString();
    }

    /** The Pro row's meta line: brain, then tools, then
     *  the strictness rung in short form. */
    public static String proMetaLine(String brainSummary,
                                     String toolSet,
                                     String strictnessShort) {
        return joinParts(brainSummary, toolSetLabel(toolSet),
            strictnessShort);
    }

    /** A rung index held inside the names array's range. */
    public static int clampRung(int rung, int rungCount) {
        if (rung < 0) return 0;
        if (rung >= rungCount) return rungCount - 1;
        return rung;
    }

    /** The short strictness words for a row's meta line. */
    public static String strictnessShort(int strictness,
                                         String[] rungNames) {
        return rungNames[clampRung(strictness, rungNames.length)];
    }

    /**
     * The strictness note a row adds under its meta line,
     * or "" when the Pal's own rung is simply in force:
     * the two cases where what is in force differs from
     * what the Pal's rung alone would say. A Pal can only
     * raise the floor the ladder sets, and a Pal at Full
     * access counts only when the ladder itself is at
     * Full access. The wording is the old card line's,
     * carried over whole.
     */
    public static String strictnessNote(int strictness,
                                        int effectiveStrictness,
                                        int ladder,
                                        int fullAccessRung,
                                        String[] rungNames) {
        int effective = clampRung(effectiveStrictness,
            rungNames.length);
        if (effective > ladder) {
            return "Raises the floor to "
                + rungNames[effective] + ".";
        }
        if (strictness == fullAccessRung && effective < strictness) {
            return "In force: " + rungNames[effective]
                + ", because Full access needs the ladder "
                + "itself set to Full access.";
        }
        return "";
    }

    /** The crew row's member line: the member names in
     *  table order, comma joined. */
    public static String memberLine(List<String> names) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < names.size(); i++) {
            if (i > 0) sb.append(", ");
            sb.append(names.get(i));
        }
        return sb.toString();
    }

    /** The crew row's count line. */
    public static String memberCountLine(int count) {
        return count == 1 ? "1 Pro" : count + " Pros";
    }
}

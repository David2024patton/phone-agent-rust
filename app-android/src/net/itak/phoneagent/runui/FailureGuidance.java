package net.itak.phoneagent.runui;

/**
 * The structured failure box's words (0.36.144): for one
 * failed tool call, what failed, the cause in plain words,
 * and the guidance for what fixes it. Pure string work over
 * the tool event's own fields, so the tool card's in-place
 * box and the tool record sheet print the same sentences
 * from the same code, and the standalone suite can pin
 * every shape without an Android runtime.
 *
 * Nothing here invents a cause: the cause line is the
 * tool's own first error line when the result carries one,
 * and the guidance names the fix the cause points at. A
 * call that did not fail gets no box at all.
 */
public final class FailureGuidance {
    private FailureGuidance() {}

    /** Longest cause line taken from a result text. */
    static final int CAUSE_MAX_CHARS = 180;

    /** The three lines of one failure box. Any line may be
     *  empty when the record does not support it; a box is
     *  built only when {@link #isFailure} holds. */
    public static final class Box {
        /** What failed, in one short line. */
        public final String headline;
        /** The cause, in plain words. */
        public final String cause;
        /** What fixes it, in plain words. */
        public final String guidance;

        Box(String headline, String cause, String guidance) {
            this.headline = headline == null ? "" : headline;
            this.cause = cause == null ? "" : cause;
            this.guidance = guidance == null ? "" : guidance;
        }
    }

    /**
     * True when an event is a failure the box speaks for:
     * the error flag is set, or the proof word is one of
     * the failure words, or the result is a shell result
     * ending in a nonzero exit code (a command that ran
     * and failed carries its failure in its exit code, not
     * in the error flag: the tool executed, the command
     * failed). The words match ToolCard's proof vocabulary;
     * this class stays free of that dependency so it
     * compiles standalone.
     */
    public static boolean isFailure(boolean isError, String proof,
                                    String approval, String result) {
        if (isError) return true;
        if ("error".equals(proof) || "refused".equals(proof)
                || "denied".equals(proof)) {
            return true;
        }
        if ("blocked".equals(approval)) return true;
        return exitCode(result == null ? "" : result) > 0;
    }

    /**
     * The box for one event's fields. Callers pass the
     * event's own values; a null result reads as empty.
     */
    public static Box box(String toolName, String result, String proof,
                          String approval) {
        String text = result == null ? "" : result;
        if ("denied".equals(proof)) {
            return new Box(
                "This call did not run",
                "You said no to this call, so nothing ran.",
                "Run the step again and allow the call if you want "
                    + "it to go ahead.");
        }
        if ("blocked".equals(approval)) {
            return new Box(
                "This call is blocked",
                firstLine(text, "A safety rule stopped this call "
                    + "before it ran."),
                "This block is part of the safety floor. It cannot "
                    + "be allowed from here, at any setting.");
        }
        if ("refused".equals(proof)) {
            return new Box(
                "This call was refused before it ran",
                firstLine(text, "The call did not pass the checks "
                    + "that run before a tool starts."),
                "Fix what the refusal names in the call, then "
                    + "try again.");
        }
        int exit = exitCode(text);
        if (exit > 0) {
            // A shell result carries its error words in
            // the [stderr] section when it has one; the
            // cause reads from there first.
            String errText = stderrSection(text);
            return new Box(
                "Failed with exit code " + exit,
                causeFor(errText.isEmpty() ? text : errText,
                    "The command ended with exit code "
                        + exit + ", which means it failed."),
                guidanceFor(text,
                    "Check the command and the paths it names, "
                        + "then run it again."));
        }
        if (exit == 0) {
            // An exit code of 0 with an error flag is the
            // tool's own call, not the shell's: fall through
            // to the generic reading of its words.
            return new Box(
                "The tool returned an error",
                causeFor(text, ""),
                guidanceFor(text, ""));
        }
        return new Box(
            "The tool returned an error",
            causeFor(text, ""),
            guidanceFor(text, ""));
    }

    /** The text after a shell result's "[stderr]" marker,
     *  or "" when the result has no such section. */
    static String stderrSection(String text) {
        if (text == null) return "";
        int at = text.indexOf("[stderr]");
        if (at < 0) return "";
        String rest = text.substring(at + "[stderr]".length());
        return rest.trim();
    }

    /** The "[exit code N]" a shell result ends with, or -1
     *  when the text carries none. */
    static int exitCode(String text) {
        if (text == null) return -1;
        int at = text.lastIndexOf("[exit code ");
        if (at < 0) return -1;
        int start = at + "[exit code ".length();
        int end = text.indexOf(']', start);
        if (end < 0) return -1;
        try {
            return Integer.parseInt(text.substring(start, end).trim());
        } catch (NumberFormatException e) {
            return -1;
        }
    }

    /** True when the text says a named thing is not there:
     *  a missing file, path, or program. */
    static boolean saysMissing(String text) {
        String t = text.toLowerCase(java.util.Locale.US);
        return t.contains("no such file")
            || t.contains("not found")
            || t.contains("does not exist")
            || t.contains("no such directory");
    }

    static boolean saysPermission(String text) {
        String t = text.toLowerCase(java.util.Locale.US);
        return t.contains("permission denied")
            || t.contains("operation not permitted")
            || t.contains("access denied");
    }

    static boolean saysTimeout(String text) {
        String t = text.toLowerCase(java.util.Locale.US);
        return t.contains("timed out") || t.contains("timeout");
    }

    static boolean saysNetwork(String text) {
        String t = text.toLowerCase(java.util.Locale.US);
        return t.contains("could not reach")
            || t.contains("failed to connect")
            || t.contains("unknown host")
            || t.contains("connection refused");
    }

    /** The cause line: a named pattern's plain sentence
     *  when one matches, else the result's own first line
     *  (our tools word their errors for the model, in
     *  plain words), else the fallback. */
    static String causeFor(String text, String fallback) {
        if (saysMissing(text)) {
            return "Something it named is not there: a file, "
                + "a folder, or a program it tried to use.";
        }
        if (saysPermission(text)) {
            return "The app did not have permission for that "
                + "place or action.";
        }
        if (saysTimeout(text)) {
            return "It ran too long and was stopped.";
        }
        if (saysNetwork(text)) {
            return "The address it tried to reach did not answer.";
        }
        String line = firstLine(text, "");
        return line.isEmpty() ? fallback : line;
    }

    /** The guidance line matched to the same patterns. */
    static String guidanceFor(String text, String fallback) {
        if (saysMissing(text)) {
            return "Check the name and the path. If a program "
                + "is missing, install it (the environment can "
                + "install packages), then try again.";
        }
        if (saysPermission(text)) {
            return "Pick a place the app can reach, or grant "
                + "the permission it needs, then try again.";
        }
        if (saysTimeout(text)) {
            return "Try a smaller or simpler step, then run "
                + "it again.";
        }
        if (saysNetwork(text)) {
            return "Check the address and the network, then "
                + "try again.";
        }
        if (!fallback.isEmpty()) return fallback;
        return "The tool's own words above name the problem; "
            + "fixing what they name and trying again usually "
            + "clears it.";
    }

    /** The first non-empty line of a text, cut to the
     *  cause length, or the fallback when there is none. */
    static String firstLine(String text, String fallback) {
        if (text == null) return fallback;
        String[] lines = text.split("\n");
        for (String line : lines) {
            String t = line.trim();
            if (t.isEmpty()) continue;
            if (t.startsWith("[exit code")) continue;
            if (t.length() > CAUSE_MAX_CHARS) {
                return t.substring(0, CAUSE_MAX_CHARS) + "...";
            }
            return t;
        }
        return fallback;
    }
}

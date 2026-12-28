package net.itak.phoneagent;

/**
 * The one plain-words failure formatter for generation turns.
 *
 * Every seam that can end a turn without a reply (the chat
 * runner, the agent loop, the router, the local provider, and
 * the remote providers) words its failure through here, so the
 * text stored in the thread, the line written to the diag
 * channel at the same moment, and the message kept on the run
 * record all carry the same cause in the same words. A bare
 * marker such as "[generation failed]" is never produced here:
 * each method names what failed and, where one exists, the
 * provider's or the engine's own reason.
 *
 * This class is pure text shaping: no Android calls, no state,
 * so its shapes are covered by the standalone tests in
 * app-android/tests/FailureTextTest.java.
 */
public final class FailureText {

    private FailureText() {}

    /** Trims a possibly null cause to a clean single line. */
    public static String clean(String text) {
        if (text == null) return "";
        String out = text.trim().replaceAll("\\s+", " ");
        return out == null ? "" : out;
    }

    /** True when a text is empty or only whitespace. */
    public static boolean isEmpty(String text) {
        return clean(text).isEmpty();
    }

    /**
     * The cause to show for a failure whose seam reported a
     * code and a message: the message when one exists, else a
     * sentence built from the code, else the no-reason sentence
     * for the named thing that failed.
     */
    public static String causeOrFallback(String code, String message,
                                         String failedWhat) {
        String msg = clean(message);
        if (!msg.isEmpty()) return msg;
        String c = clean(code);
        if (!c.isEmpty()) {
            return named(failedWhat) + " failed with the error code "
                + c + ", and the provider gave no message with it.";
        }
        return noReasonReported(failedWhat);
    }

    /**
     * The sentence for a failure where the seam itself knows
     * no reason: it says exactly that, naming what failed, so
     * the thread never carries a marker with nothing behind it.
     */
    public static String noReasonReported(String failedWhat) {
        return named(failedWhat) + " failed and gave no reason: "
            + "the turn ended with no reply and no error message "
            + "from the provider or the engine.";
    }

    /** The cause for a turn that reported success but produced
     *  no text at all: an empty reply is a failure, not a blank
     *  assistant message. */
    public static String emptyReply(String servedBy) {
        return named(servedBy) + " answered with an empty reply, "
            + "so there is nothing to show. No error was reported; "
            + "the reply simply came back blank.";
    }

    /** The cause for a door that could not be reached, with the
     *  transport detail (for example a refused connection or a
     *  name that does not resolve) when the stack reported one. */
    public static String unreachable(String host, String detail) {
        String h = clean(host);
        String base = "Could not reach "
            + (h.isEmpty() ? "the provider door" : h)
            + ". Check the address and the network.";
        String d = clean(detail);
        return d.isEmpty() ? base : base + " The connection failed "
            + "with: " + d + ".";
    }

    /** The cause for an HTTP error status: the status and, when
     *  the provider sent one, its own message. */
    public static String httpError(int status, String providerMessage) {
        String base = "The service returned an error (HTTP "
            + status + ").";
        String msg = clean(providerMessage);
        return msg.isEmpty() ? base
            : "The service returned an error (HTTP " + status
                + "): " + msg;
    }

    /** The cause for a native on-device engine failure: the
     *  engine's own last step note when it left one, so the
     *  thread names the stage the engine stopped at. */
    public static String localEngine(String lastStep) {
        String step = clean(lastStep);
        if (step.isEmpty()) {
            return "The on-device engine stopped and produced no "
                + "reply, and it left no step note saying where.";
        }
        return "The on-device engine stopped at \"" + step
            + "\" and produced no reply.";
    }

    /** The cause for a failure raised inside the app itself:
     *  the exception's class and its own message, never a
     *  generic shrug. */
    public static String appFailure(String stage, Throwable t) {
        String s = clean(stage);
        StringBuilder out = new StringBuilder();
        out.append(s.isEmpty() ? "The turn" : s);
        out.append(" failed inside the app");
        if (t != null) {
            out.append(" (").append(t.getClass().getSimpleName());
            String m = clean(t.getMessage());
            if (!m.isEmpty()) out.append(": ").append(m);
            out.append(")");
        }
        out.append(".");
        return out.toString();
    }

    /** The full stored thread text for a turn that produced no
     *  reply at all: the failure prefix plus the cause. */
    public static String storedFailure(String prefix, String cause) {
        String c = clean(cause);
        if (c.isEmpty()) c = noReasonReported("The provider");
        return prefix + " " + c;
    }

    /** The note appended after a partial reply when a turn stops
     *  partway: the partial text stands, then this names the
     *  cause in plain words. */
    public static String stoppedPartway(String infix, String cause,
                                        String suffix) {
        String c = clean(cause);
        if (c.isEmpty()) c = noReasonReported("The provider");
        return infix + c + suffix;
    }

    /** The diag line for a failed turn: the same cause the
     *  thread shows, on the diag channel, at the same moment. */
    public static String diagLine(String cause) {
        String c = clean(cause);
        if (c.isEmpty()) c = noReasonReported("The provider");
        return "generation failed: " + c;
    }

    /** A display name for a thing that failed, with a safe
     *  fallback when the seam named nothing. */
    private static String named(String failedWhat) {
        String w = clean(failedWhat);
        return w.isEmpty() ? "The provider" : w;
    }
}

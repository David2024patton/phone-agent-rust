package net.itak.phoneagent;

/**
 * Standalone tests for FailureText, the shared plain-words
 * failure formatter. No Android runtime is needed: compile
 * this file together with FailureText.java and run it.
 *
 *   javac -d /tmp/ftt FailureText.java FailureTextTest.java
 *   java -cp /tmp/ftt net.itak.phoneagent.FailureTextTest
 *
 * Every shape asserts the thread-bound text carries the real
 * cause and is never the bare "[generation failed]" marker.
 */
public final class FailureTextTest {

    private static int passed = 0;

    private static void check(String name, boolean cond, String text) {
        if (!cond) {
            throw new AssertionError(name + " failed on: " + text);
        }
        if (text != null && text.contains("[generation failed]")) {
            throw new AssertionError(name + " produced the bare "
                + "marker: " + text);
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // Door unreachable: the host and the transport detail
        // both reach the thread text.
        String unreachable = FailureText.unreachable(
            "door.example.test",
            "ConnectException: Connection refused");
        check("unreachable names the host",
            unreachable.contains("door.example.test"), unreachable);
        check("unreachable carries the transport detail",
            unreachable.contains("Connection refused"), unreachable);

        // HTTP error status with the provider's own message.
        String http = FailureText.httpError(429, "slow down, quota hit");
        check("http error carries the status",
            http.contains("429"), http);
        check("http error carries the provider message",
            http.contains("slow down, quota hit"), http);
        String httpBare = FailureText.httpError(503, "");
        check("http error without a message still names the status",
            httpBare.contains("503"), httpBare);

        // Native engine error: the engine's last step note.
        String local = FailureText.localEngine("decoding prompt");
        check("local engine failure names the step",
            local.contains("decoding prompt"), local);
        String localNoStep = FailureText.localEngine("");
        check("local engine failure without a step still says so",
            localNoStep.contains("no step note"), localNoStep);

        // Empty response: reported success with no text is a
        // failure with a cause, not a blank message.
        String empty = FailureText.emptyReply("The on-device model");
        check("empty reply is worded as a failure",
            empty.contains("empty reply"), empty);

        // A reported message wins; a code alone still words a
        // cause; neither falls back to naming what failed.
        String byMessage = FailureText.causeOrFallback(
            "unreachable", "Could not reach door.example.test.", "Door");
        check("reported message is used as the cause",
            byMessage.contains("Could not reach"), byMessage);
        String byCode = FailureText.causeOrFallback(
            "http_error", "", "The service");
        check("code alone still words a cause",
            byCode.contains("http_error"), byCode);
        String noReason = FailureText.causeOrFallback("", "", "The model");
        check("no reason still names what failed",
            noReason.contains("The model")
                && noReason.contains("gave no reason"), noReason);

        // An in-app failure carries the exception's own words.
        String app = FailureText.appFailure("The request",
            new IllegalStateException("socket closed"));
        check("app failure carries the exception detail",
            app.contains("IllegalStateException")
                && app.contains("socket closed"), app);

        // The stored shapes: a full failure and a partway stop
        // both carry the cause and never the bare marker.
        String stored = FailureText.storedFailure(
            "The provider could not answer:", http);
        check("stored failure carries the cause",
            stored.contains("429")
                && stored.startsWith("The provider could not answer:"),
            stored);
        String partway = FailureText.stoppedPartway(
            "\n\n[Stopped partway: ", local, "]");
        check("stopped partway carries the cause",
            partway.contains("decoding prompt"), partway);
        String storedEmpty = FailureText.storedFailure(
            "The provider could not answer:", "");
        check("stored failure with no cause still words one",
            storedEmpty.contains("gave no reason"), storedEmpty);

        // The diag line carries the same cause as the thread.
        String diag = FailureText.diagLine(http);
        check("diag line carries the same cause",
            diag.contains("429")
                && diag.contains("slow down, quota hit"), diag);

        System.out.println("FailureTextTest: " + passed + " passed");
    }
}

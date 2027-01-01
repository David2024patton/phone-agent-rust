package net.itak.phoneagent;

import net.itak.phoneagent.runui.FailureGuidance;

/**
 * Standalone tests for FailureGuidance, the failure box's
 * plain-words cause and guidance (0.36.144). No Android
 * runtime is needed: compile this file together with
 * FailureGuidance.java and run it.
 *
 *   javac -d /tmp/fgt \
 *       src/net/itak/phoneagent/runui/FailureGuidance.java \
 *       tests/FailureGuidanceTest.java
 *   java -cp /tmp/fgt net.itak.phoneagent.FailureGuidanceTest
 *
 * Every shape asserts the box names what failed, a cause
 * in plain words, and guidance that points at a fix, and
 * that a call which did not fail gets no box.
 */
public final class FailureGuidanceTest {

    private static int passed = 0;

    private static void check(String name, boolean cond, String text) {
        if (!cond) {
            throw new AssertionError(name + " failed on: " + text);
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // Not failures: no box.
        check("a success is not a failure",
            !FailureGuidance.isFailure(false, "executed", "not_asked",
                "all good"),
            "");
        check("an error flag is a failure",
            FailureGuidance.isFailure(true, "", "", ""), "");
        check("a refused proof is a failure",
            FailureGuidance.isFailure(false, "refused", "blocked", ""),
            "");
        // A shell result's failure lives in its exit code:
        // the tool executed, the command failed, and the
        // box speaks for it even with no error flag set.
        check("a nonzero exit code is a failure",
            FailureGuidance.isFailure(false, "executed", "allowed_once",
                "boom\n[exit code 3]"),
            "");
        check("a zero exit code is not a failure",
            !FailureGuidance.isFailure(false, "executed", "allowed_once",
                "fine\n[exit code 0]"),
            "");

        // A shell failure with an exit code: the headline
        // names the code, the cause reads the output, the
        // guidance points at the fix.
        FailureGuidance.Box b = FailureGuidance.box("Bash",
            "ls: cannot access '/nope': No such file or directory\n"
                + "[exit code 2]",
            "executed", "not_asked");
        check("exit code headline", b.headline.contains("exit code 2"),
            b.headline);
        check("missing cause", b.cause.contains("not there"), b.cause);
        check("missing guidance names the path",
            b.guidance.contains("path"), b.guidance);

        // A plain exit failure: the cause is the command's
        // own output, and the stderr section wins when the
        // result carries one.
        b = FailureGuidance.box("Bash", "some opaque output\n[exit code 1]",
            "executed", "not_asked");
        check("exit cause is the output's own words",
            b.cause.contains("some opaque output"), b.cause);
        check("exit guidance points at the command",
            b.guidance.contains("command"), b.guidance);
        b = FailureGuidance.box("Bash",
            "regular output\n[stderr]\nboom: it broke\n[exit code 3]",
            "executed", "not_asked");
        check("stderr section is the cause",
            b.cause.contains("boom: it broke"), b.cause);
        check("stderr headline names its code",
            b.headline.contains("exit code 3"), b.headline);
        // No output at all: the cause states the code.
        b = FailureGuidance.box("Bash", "[exit code 9]",
            "executed", "not_asked");
        check("silent failure states the code",
            b.cause.contains("exit code 9"), b.cause);

        // A tool error in the tool's own words: the first
        // line is the cause.
        b = FailureGuidance.box("Read",
            "the file is not in the workspace", "error", "not_asked");
        check("tool words are the cause",
            b.cause.contains("not in the workspace"), b.cause);
        check("generic guidance still offered",
            !b.guidance.isEmpty(), b.guidance);

        // Permission and timeout patterns.
        b = FailureGuidance.box("Write",
            "java.io.IOException: Permission denied", "error", "not_asked");
        check("permission cause", b.cause.contains("permission"),
            b.cause);
        b = FailureGuidance.box("web_search",
            "the request timed out after 30s", "error", "not_asked");
        check("timeout cause", b.cause.contains("too long"), b.cause);
        check("timeout guidance shrinks the step",
            b.guidance.contains("smaller"), b.guidance);

        // A denied call: nothing ran, and the box says so.
        b = FailureGuidance.box("Bash", "the user said no",
            "denied", "denied_once");
        check("denied headline", b.headline.contains("did not run"),
            b.headline);
        check("denied cause", b.cause.contains("said no"), b.cause);

        // The blocked floor: no road around it, said plainly.
        b = FailureGuidance.box("open_app", "blocked package",
            "refused", "blocked");
        check("blocked headline", b.headline.contains("blocked"),
            b.headline);
        check("blocked guidance is honest",
            b.guidance.contains("cannot"), b.guidance);

        // A refusal before the run: the refusal's own words
        // are the cause.
        b = FailureGuidance.box("Write",
            "the path escapes the workspace", "refused", "blocked");
        check("refusal cause is its own words",
            b.cause.contains("escapes the workspace"), b.cause);

        System.out.println("FailureGuidanceTest: " + passed + " checks passed");
    }
}

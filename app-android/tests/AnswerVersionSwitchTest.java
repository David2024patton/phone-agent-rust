package net.itak.phoneagent;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/**
 * Plain JVM seam test for AnswerVersionSwitch (KG3).
 * Build and run:
 *   javac -d /tmp/version-test \
 *     app-android/src/net/itak/phoneagent/AnswerVersionSwitch.java \
 *     app-android/tests/AnswerVersionSwitchTest.java
 *   java -cp /tmp/version-test net.itak.phoneagent.AnswerVersionSwitchTest
 */
public final class AnswerVersionSwitchTest {

    private static int failures = 0;

    private static void expect(String name, Object actual, Object expected) {
        boolean ok = expected == null ? actual == null : expected.equals(actual);
        System.out.println((ok ? "PASS " : "FAIL ") + name
            + (ok ? "" : " expected=" + expected + " actual=" + actual));
        if (!ok) failures++;
    }

    public static void main(String[] args) {
        List<String> ids = Arrays.asList("t1-100", "t1-200", "t1-300");

        // Position follows the current id, never an assumption.
        expect("newest is current after a regenerate",
            AnswerVersionSwitch.position(ids, "t1-300"), 2);
        expect("oldest position after switching back",
            AnswerVersionSwitch.position(ids, "t1-100"), 0);
        expect("unknown id has no position",
            AnswerVersionSwitch.position(ids, "t1-999"), -1);
        expect("null list counts zero",
            AnswerVersionSwitch.count(null), 0);

        // Ends clamp: no wrap, no escape.
        expect("previous from newest",
            AnswerVersionSwitch.step(ids, "t1-300", -1), "t1-200");
        expect("previous from oldest stays",
            AnswerVersionSwitch.step(ids, "t1-100", -1), "t1-100");
        expect("next from oldest",
            AnswerVersionSwitch.step(ids, "t1-100", 1), "t1-200");
        expect("next from newest stays",
            AnswerVersionSwitch.step(ids, "t1-300", 1), "t1-300");
        expect("step from unknown id is null",
            AnswerVersionSwitch.step(ids, "t1-999", 1), null);

        // Ends report honestly for the button states.
        expect("oldest has no previous",
            AnswerVersionSwitch.hasPrevious(ids, "t1-100"), false);
        expect("newest has no next",
            AnswerVersionSwitch.hasNext(ids, "t1-300"), false);
        expect("middle has both",
            AnswerVersionSwitch.hasPrevious(ids, "t1-200")
                && AnswerVersionSwitch.hasNext(ids, "t1-200"), true);

        // One version: no movement at all.
        List<String> one = Collections.singletonList("t1-100");
        expect("single version position",
            AnswerVersionSwitch.position(one, "t1-100"), 0);
        expect("single version step stays",
            AnswerVersionSwitch.step(one, "t1-100", -1), "t1-100");

        // The label rides the named format; a broken format
        // falls back instead of throwing.
        expect("label from the setting format",
            AnswerVersionSwitch.label("Version %1$d of %2$d", 1, 3),
            "Version 2 of 3");
        expect("label fallback shape",
            AnswerVersionSwitch.label("%q", 0, 2), "1 / 2");
        expect("label empty format fallback",
            AnswerVersionSwitch.label("", 2, 3), "3 / 3");

        System.out.println(failures == 0 ? "ALL PASS" : failures + " FAILURES");
        if (failures > 0) System.exit(1);
    }
}

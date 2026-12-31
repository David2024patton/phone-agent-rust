package net.itak.phoneagent;

/**
 * Standalone JVM suite for ModeSwitchPolicy (0.36.131):
 * the divider role, the divider words, and when a mode
 * tap is a switch at all. Run like the other standalone
 * suites: javac the policy and this file, then run the
 * class; it prints one line per check and a summary,
 * and exits nonzero on the first failure.
 */
public final class ModeSwitchPolicyTest {
    private static int checks = 0;

    private static void check(boolean cond, String name) {
        checks++;
        if (!cond) {
            System.out.println("FAIL: " + name);
            System.exit(1);
        }
        System.out.println("ok: " + name);
    }

    public static void main(String[] args) {
        // The divider role is its own word, distinct from
        // every turn role the thread store carries.
        check("mode_switch".equals(ModeSwitchPolicy.DIVIDER_ROLE),
            "divider role word");
        check(ModeSwitchPolicy.isDivider("mode_switch"),
            "divider role recognized");
        check(!ModeSwitchPolicy.isDivider("user"),
            "user is not a divider");
        check(!ModeSwitchPolicy.isDivider("assistant"),
            "assistant is not a divider");
        check(!ModeSwitchPolicy.isDivider("system"),
            "system is not a divider");
        check(!ModeSwitchPolicy.isDivider(""),
            "empty role is not a divider");
        check(!ModeSwitchPolicy.isDivider(null),
            "null role is not a divider");

        // The divider words name the mode switched into,
        // in plain words only.
        check("Switched to Code mode".equals(
                ModeSwitchPolicy.dividerText(true)),
            "divider words for Code");
        check("Switched to Assistant mode".equals(
                ModeSwitchPolicy.dividerText(false)),
            "divider words for Assistant");
        check(!ModeSwitchPolicy.dividerText(true)
                .equals(ModeSwitchPolicy.dividerText(false)),
            "the two dividers differ");

        // A switch is only a switch when the mode moves.
        check(ModeSwitchPolicy.shouldSwitch(false, true),
            "Assistant to Code is a switch");
        check(ModeSwitchPolicy.shouldSwitch(true, false),
            "Code to Assistant is a switch");
        check(!ModeSwitchPolicy.shouldSwitch(true, true),
            "Code to Code is no switch");
        check(!ModeSwitchPolicy.shouldSwitch(false, false),
            "Assistant to Assistant is no switch");

        System.out.println("ModeSwitchPolicyTest: " + checks
            + " checks passed");
    }
}

package net.itak.phoneagent;

/**
 * The pure decision half of seamless mode switching
 * (0.36.131, David's order: keep the Assistant / Code
 * split, make switching seamless). No Android types, so
 * the standalone JVM suite ModeSwitchPolicyTest can pin
 * every rule.
 *
 * A conversation's mode is per thread: a thread is a
 * Code thread when its id sits in the RunStore code
 * thread record, and an Assistant thread when it does
 * not. Switching flips that one record in place; the
 * split itself, what each mode's turns may do, is
 * unchanged and lives in the send path's branch, not
 * here. This class owns only the switch's own facts:
 * when a tap is a switch at all, the stored role that
 * marks a switch inside a thread, and the divider
 * words the thread shows where the hat changed.
 */
public final class ModeSwitchPolicy {
    private ModeSwitchPolicy() {}

    /** The stored role of a mode switch divider message.
     *  A divider is a thread record, not a turn: the
     *  render path draws it as a plain line, and both
     *  history builders skip it, so it never reaches a
     *  model as a message. */
    public static final String DIVIDER_ROLE = "mode_switch";

    /** The divider words for a switch into Code. */
    public static final String DIVIDER_TO_CODE = "Switched to Code mode";

    /** The divider words for a switch into Assistant. */
    public static final String DIVIDER_TO_ASSISTANT =
        "Switched to Assistant mode";

    /** True when a stored message role is a mode switch
     *  divider. Null and every ordinary role are not. */
    public static boolean isDivider(String role) {
        return DIVIDER_ROLE.equals(role);
    }

    /** The divider words for a switch into the given
     *  mode: Code words for Code, Assistant words for
     *  every other target. */
    public static String dividerText(boolean toCode) {
        return toCode ? DIVIDER_TO_CODE : DIVIDER_TO_ASSISTANT;
    }

    /** True when moving from the current mode to the
     *  target mode is a switch at all. A tap on the
     *  mode already in force changes nothing: no flag
     *  flip, no divider, no save. */
    public static boolean shouldSwitch(boolean currentCode,
                                       boolean targetCode) {
        return currentCode != targetCode;
    }
}

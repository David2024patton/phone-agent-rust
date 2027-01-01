package net.itak.phoneagent;

/**
 * Standalone tests for ApprovalNoticePolicy, the pure
 * decision half of the pending-approval notification
 * (0.36.143). No Android runtime is needed: compile
 * this file together with ApprovalNoticePolicy.java
 * and run it.
 *
 *   javac -d /tmp/anp ApprovalNoticePolicy.java ApprovalNoticePolicyTest.java
 *   java -cp /tmp/anp net.itak.phoneagent.ApprovalNoticePolicyTest
 *
 * The shapes pinned: the switch off silences every
 * ask; a user looking at the run on a live screen
 * gets no notification; every other waiting state
 * notifies; and the notification text is the ask
 * card's own title, with the plain fallbacks.
 */
public final class ApprovalNoticePolicyTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // The switch off silences every state.
        check("switch off, looking, no notify",
            !ApprovalNoticePolicy.shouldNotify(false, true, true));
        check("switch off, background, no notify",
            !ApprovalNoticePolicy.shouldNotify(false, false, false));
        check("switch off, other conversation, no notify",
            !ApprovalNoticePolicy.shouldNotify(false, false, true));

        // Looking at the run on a live screen: the card
        // itself is in front of the user.
        check("looking and interactive, no notify",
            !ApprovalNoticePolicy.shouldNotify(true, true, true));

        // Every other waiting state notifies.
        check("looking but screen off, notify",
            ApprovalNoticePolicy.shouldNotify(true, true, false));
        check("another conversation in front, notify",
            ApprovalNoticePolicy.shouldNotify(true, false, true));
        check("app in background, notify",
            ApprovalNoticePolicy.shouldNotify(true, false, false));

        // The text is the card's own title when the
        // prompt carries one.
        check("tool text uses the prompt title",
            "Install Linux package?".equals(
                ApprovalNoticePolicy.toolAskText(
                    "Install Linux package?", "pkg_install")));
        check("tool text falls back to the tool title",
            "Run pkg_install?".equals(
                ApprovalNoticePolicy.toolAskText("", "pkg_install")));
        check("tool text falls back plainly",
            ApprovalNoticePolicy.toolAskText("", "")
                .contains("waiting for your answer"));
        check("plan text names the wait",
            ApprovalNoticePolicy.planText()
                .contains("waiting for your answer"));
        check("the title names the need",
            ApprovalNoticePolicy.TITLE.contains("Approval"));

        System.out.println("ApprovalNoticePolicyTest: "
            + passed + " checks passed");
    }
}

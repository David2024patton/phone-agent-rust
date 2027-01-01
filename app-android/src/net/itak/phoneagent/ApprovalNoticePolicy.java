package net.itak.phoneagent;

/**
 * The pending-approval notification's pure decision
 * half (0.36.143, environment series part C).
 *
 * When a run waits on an approval ask and the user is
 * not looking at the run, a notification carries the
 * ask to them; tapping it lands on the waiting card.
 * The surface is general: every approval ask rides it
 * (every tool ask the approvals ladder parks, the
 * non-waivable asks included, and plan approvals),
 * because the decision here knows nothing about which
 * ask it is, only whether the user needs carrying to
 * it.
 *
 * The rules, all of them:
 *
 * - The named switch (approval_notify_enabled in the
 *   core settings, read through the approvals JSON as
 *   "approval_notify") off means no notification. The
 *   switch governs the notification only; it never
 *   waives an ask.
 * - A user who is looking at the run (the front
 *   conversation is this run's conversation) with the
 *   screen interactive gets no notification: the card
 *   itself is in front of them, or one tap away in
 *   the same screen.
 * - Every other waiting ask notifies: app in the
 *   background, a different conversation in front, or
 *   the screen off.
 *
 * Android-free on purpose, so the standalone suite in
 * app-android/tests pins every rule without a device.
 */
public final class ApprovalNoticePolicy {
    private ApprovalNoticePolicy() {}

    /** The notification's title, for every ask kind. */
    public static final String TITLE = "Approval needed";

    /** The notification's text for a plan approval. */
    public static final String PLAN_TEXT =
        "A plan is waiting for your answer.";

    /** Whether a waiting ask should post its
     *  notification. */
    public static boolean shouldNotify(boolean notifyEnabled,
            boolean userLooking, boolean screenInteractive) {
        if (!notifyEnabled) return false;
        return !(userLooking && screenInteractive);
    }

    /** The notification's text for a tool ask: the
     *  ask card's own title when the prompt carries
     *  one, else the plain run-the-tool title. */
    public static String toolAskText(String promptTitle,
            String tool) {
        if (promptTitle != null && !promptTitle.isEmpty()) {
            return promptTitle;
        }
        if (tool != null && !tool.isEmpty()) {
            return "Run " + tool + "?";
        }
        return "A tool is waiting for your answer.";
    }

    /** The notification's text for a plan approval. */
    public static String planText() {
        return PLAN_TEXT;
    }
}

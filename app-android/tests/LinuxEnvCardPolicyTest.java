package net.itak.phoneagent;

/**
 * Standalone tests for LinuxEnvCardPolicy, the pure
 * decision half of the conversation screen's
 * environment request card (0.36.140). No Android
 * runtime is needed: compile this file together with
 * LinuxEnvCardPolicy.java and run it.
 *
 *   javac -d /tmp/lecp LinuxEnvCardPolicy.java LinuxEnvCardPolicyTest.java
 *   java -cp /tmp/lecp net.itak.phoneagent.LinuxEnvCardPolicyTest
 *
 * The shapes pinned: no card without a standing
 * request, an enabled environment, and a not-ready
 * state; the install offer when a run raised the
 * request; progress while installing; the ready line
 * once after a landing; and a failure keeping the
 * card up with both buttons.
 */
public final class LinuxEnvCardPolicyTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // No request standing: no card, whatever else
        // is true.
        check("no request, no card",
            LinuxEnvCardPolicy.decide(false, true,
                "not_installed", false, false, false)
                == LinuxEnvCardPolicy.HIDE);
        // Environment switched off: no card.
        check("disabled environment, no card",
            LinuxEnvCardPolicy.decide(true, false,
                "not_installed", false, false, false)
                == LinuxEnvCardPolicy.HIDE);
        // Already ready: the request is stale, no card.
        check("ready environment, no card",
            LinuxEnvCardPolicy.decide(true, true,
                "ready", false, false, false)
                == LinuxEnvCardPolicy.HIDE);
        // The plain case: a run raised the request and
        // the environment is not installed.
        check("request plus not installed offers install",
            LinuxEnvCardPolicy.decide(true, true,
                "not_installed", false, false, false)
                == LinuxEnvCardPolicy.INSTALL);
        check("broken environment offers install too",
            LinuxEnvCardPolicy.decide(true, true,
                "broken", false, false, false)
                == LinuxEnvCardPolicy.INSTALL);
        // A running install outranks everything.
        check("installing outranks a standing failure",
            LinuxEnvCardPolicy.decide(true, true,
                "not_installed", true, false, true)
                == LinuxEnvCardPolicy.INSTALLING);
        // A failure keeps the card up, over the
        // ready-once line and over a dismissed request.
        check("failure keeps the card",
            LinuxEnvCardPolicy.decide(false, true,
                "not_installed", false, true, true)
                == LinuxEnvCardPolicy.FAILED);
        // The ready line shows once after a landing.
        check("just installed shows the ready line",
            LinuxEnvCardPolicy.decide(false, true,
                "ready", false, true, false)
                == LinuxEnvCardPolicy.READY);
        // Buttons only when the user has a choice.
        check("buttons on the offer",
            LinuxEnvCardPolicy.buttonsVisible(
                LinuxEnvCardPolicy.INSTALL));
        check("buttons on a failure",
            LinuxEnvCardPolicy.buttonsVisible(
                LinuxEnvCardPolicy.FAILED));
        check("no buttons while installing",
            !LinuxEnvCardPolicy.buttonsVisible(
                LinuxEnvCardPolicy.INSTALLING));
        check("no buttons on the ready line",
            !LinuxEnvCardPolicy.buttonsVisible(
                LinuxEnvCardPolicy.READY));
        // The standing texts.
        check("install text names the need",
            LinuxEnvCardPolicy.textFor(
                LinuxEnvCardPolicy.INSTALL, "not_installed")
                .contains("not installed yet"));
        check("broken text names the missing files",
            LinuxEnvCardPolicy.textFor(
                LinuxEnvCardPolicy.INSTALL, "broken")
                .contains("files are missing"));
        check("ready text confirms the tools",
            LinuxEnvCardPolicy.textFor(
                LinuxEnvCardPolicy.READY, "ready")
                .contains("shell tools can use it"));
        check("installing text is the activity's own",
            LinuxEnvCardPolicy.textFor(
                LinuxEnvCardPolicy.INSTALLING, "")
                .isEmpty());
        System.out.println("LinuxEnvCardPolicyTest: "
            + passed + " checks passed");
    }
}

package net.itak.phoneagent;

/**
 * The conversation screen's environment request card:
 * the pure decision half (0.36.140, environment
 * series part A).
 *
 * The card sits above the composer beside the status
 * strip. It exists for one moment: a run's package
 * tool found the Linux environment missing and
 * raised the pending environment request in the
 * native core. The card offers the install (the core
 * set, through the one install routine) or Not now
 * (which dismisses the request natively). While the
 * install runs the card shows its progress; when it
 * lands the card shows the ready line once; a failed
 * install keeps the card up with the failure words
 * and both buttons, so the user can retry or dismiss.
 *
 * Every decision is a pure function of the facts the
 * activity reads live (request standing, environment
 * enabled, state word, and the card's own transient
 * flags), so the whole behavior is pinned by the
 * standalone suite in app-android/tests.
 */
public final class LinuxEnvCardPolicy {
    private LinuxEnvCardPolicy() {}

    /** No card. */
    public static final int HIDE = 0;
    /** Offer the install. */
    public static final int INSTALL = 1;
    /** An install is running; show its progress. */
    public static final int INSTALLING = 2;
    /** The install just landed; show the ready line. */
    public static final int READY = 3;
    /** The install failed; keep the card with the
     *  failure and both buttons. */
    public static final int FAILED = 4;

    /**
     * Decide the card's mode from the live facts and
     * the card's transient state. A running install
     * outranks everything; a standing failure outranks
     * a stale request; the ready line shows once after
     * a landing; and without a standing request, an
     * enabled environment, and a not-ready state,
     * there is no card at all.
     */
    public static int decide(boolean requestPending,
            boolean envEnabled, String state,
            boolean installing, boolean justInstalled,
            boolean failed) {
        if (installing) return INSTALLING;
        if (failed) return FAILED;
        if (justInstalled) return READY;
        if (!envEnabled) return HIDE;
        if (!requestPending) return HIDE;
        if ("ready".equals(state)) return HIDE;
        return INSTALL;
    }

    /** Whether the Install and Not now buttons show
     *  in a mode: only when the user has a choice. */
    public static boolean buttonsVisible(int mode) {
        return mode == INSTALL || mode == FAILED;
    }

    /** The card's standing text for a mode. The
     *  INSTALLING and FAILED modes carry live text
     *  (the progress line, the failure sentence) that
     *  the activity sets itself, so they answer "". */
    public static String textFor(int mode, String state) {
        switch (mode) {
            case INSTALL:
                if ("broken".equals(state)) {
                    return "Some Linux environment files "
                        + "are missing, so this run cannot "
                        + "use its shell tools yet.";
                }
                return "This run needs the Linux "
                    + "environment (bash, git, and tools), "
                    + "which is not installed yet.";
            case READY:
                return "Linux environment installed. "
                    + "The shell tools can use it now.";
            default:
                return "";
        }
    }
}

package net.itak.phoneagent;

/**
 * The pure decision half of the privilege bridge's
 * notice and auto-raise rules (0.36.127, David's
 * correction of 2026-12-29: "No I don't want a user
 * to have to tap anything").
 *
 * No Android imports on purpose: the shell's decision
 * points (Alpha83PrivilegeAutoStart, PrivilegeBoot-
 * Receiver, PrivilegedControl) consult these static
 * answers, and the standalone test in
 * app-android/tests pins them on a plain JVM, the
 * FailureText pattern.
 *
 * The rules:
 * - The launch popup is a failure notice, and only
 *   that. It fires for a setup that worked before and
 *   now fails: NO_BINDER on an install that has
 *   started before, BINDER_DEAD, APP_LEVEL_ONLY,
 *   PERMISSION_DENIED. NEVER_STARTED is a
 *   never-set-up state, not a failure: no popup at
 *   launch, and no tap-to-begin gate anywhere. This
 *   mirrors LaunchCheck::launch_notice_warranted in
 *   the core (core/29-privilege-bridge launch.rs) by
 *   the down reason word.
 * - The raise is automatic. Whenever the bridge is
 *   needed (app start, boot, a hands action finding
 *   it down) and a stored pairing exists, the app
 *   attempts the raise itself, silently. Retries are
 *   automatic with backoff, never a button: the
 *   backoff table below spaces the attempts.
 * - When no pairing exists there is nothing the app
 *   can raise silently; setup is the walk-through on
 *   the bridge screen, whose only taps are Android's
 *   own consent steps.
 */
public final class PrivilegeNoticePolicy {

    /** Down reason words, mirroring DownReason in the
     *  core launch.rs and the constants on
     *  Alpha83PrivilegeAutoStart. */
    public static final String REASON_NO_BINDER = "NO_BINDER";
    public static final String REASON_BINDER_DEAD = "BINDER_DEAD";
    public static final String REASON_APP_LEVEL_ONLY =
        "APP_LEVEL_ONLY";
    public static final String REASON_PERMISSION_DENIED =
        "PERMISSION_DENIED";
    public static final String REASON_NEVER_STARTED =
        "NEVER_STARTED";

    /** Backoff between automatic raise attempts: the
     *  first retry waits this long, each further
     *  failure doubles it, and it never grows past
     *  the cap. Named settings of the raise road, not
     *  magic numbers at the call sites. */
    public static final long RAISE_BACKOFF_BASE_MS = 30_000L;
    public static final long RAISE_BACKOFF_CAP_MS = 300_000L;

    /** Boot and recovery decisions for the wireless
     *  debugging switch (the adb-auto-enable road):
     *  what one raise attempt does about the setting
     *  before it discovers a port. */
    public static final int BOOT_RAISE = 1;
    public static final int BOOT_ENABLE_THEN_RAISE = 2;
    public static final int BOOT_STOP_NO_PERMISSION = 3;
    public static final int BOOT_STOP_REVERTED = 4;

    private PrivilegeNoticePolicy() {}

    /** True only for the never-set-up state. */
    public static boolean isNeverStarted(String downReason) {
        return REASON_NEVER_STARTED.equals(downReason);
    }

    /** Whether a down launch check with this reason
     *  warrants the launch failure popup. NEVER_STARTED,
     *  an empty word (the check was up), an unknown
     *  word, and null never do. */
    public static boolean showLaunchNotice(String downReason) {
        if (downReason == null) return false;
        switch (downReason) {
            case REASON_NO_BINDER:
            case REASON_BINDER_DEAD:
            case REASON_APP_LEVEL_ONLY:
            case REASON_PERMISSION_DENIED:
                return true;
            default:
                return false;
        }
    }

    /** The wait before the next automatic raise
     *  attempt, given how many attempts in a row have
     *  failed: base, doubling per failure, capped. */
    public static long backoffMs(int consecutiveFailures) {
        long wait = RAISE_BACKOFF_BASE_MS;
        for (int i = 0; i < consecutiveFailures && wait < RAISE_BACKOFF_CAP_MS; i++) {
            wait = Math.min(wait * 2, RAISE_BACKOFF_CAP_MS);
        }
        return wait;
    }

    /** The boot sequence decision for the wireless
     *  debugging switch, pinned by the standalone
     *  test:
     *  - Debugging already on: raise (discovery, then
     *    the starter), whatever else is true.
     *  - Debugging off, permission held, and Android
     *    has not reverted a self-enable: write the
     *    setting on, then raise.
     *  - Debugging off and the permission missing:
     *    stop at once, no retries; the state is
     *    reported, and the raise works again whenever
     *    debugging is on.
     *  - Debugging off and Android already turned a
     *    self-enable back off in this boot (the
     *    new-network approval state): stop; never
     *    loop against Android. */
    public static int bootAction(boolean permissionHeld,
                                 boolean debuggingOn,
                                 boolean enableReverted) {
        if (debuggingOn) return BOOT_RAISE;
        if (!permissionHeld) return BOOT_STOP_NO_PERMISSION;
        if (enableReverted) return BOOT_STOP_REVERTED;
        return BOOT_ENABLE_THEN_RAISE;
    }

    /** Whether the WRITE_SECURE_SETTINGS self-grant
     *  is due: the privilege server is up (the grant
     *  rides the bridge) and the permission is not
     *  held yet. */
    public static boolean selfGrantDue(boolean serverUp,
                                       boolean permissionHeld) {
        return serverUp && !permissionHeld;
    }

    /** Whether an automatic raise attempt is due.
     *  Never when the bridge is already up, never
     *  when no pairing is stored (nothing can be
     *  raised silently), always for the first attempt,
     *  and after that only once the backoff for the
     *  failures so far has elapsed. */
    public static boolean raiseDue(boolean up,
                                   boolean pairingStored,
                                   long nowMs,
                                   long lastAttemptMs,
                                   int consecutiveFailures) {
        if (up || !pairingStored) return false;
        if (lastAttemptMs <= 0L) return true;
        return nowMs - lastAttemptMs >= backoffMs(consecutiveFailures);
    }
}

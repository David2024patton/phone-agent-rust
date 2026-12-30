package net.itak.phoneagent;

/**
 * The pure decision half of the opening gate watchdog
 * (0.36.129, David's order of 2026-12-29: "setup
 * something to make it so the step can't hang or if it
 * does it forces a reboot or something that would fix
 * it").
 *
 * Since 0.36.128 the cold-start splash waits on the
 * privilege bridge's launch raise through a latch, and
 * that release's DRIFT stated the open limit plainly: a
 * hang below the Java layer inside the starter's native
 * call would hold the latch, and with it the splash,
 * forever; no Java finally can catch it. The watchdog
 * closes that limit. LaunchRaiseWatchdog is the
 * mechanism; this class is the decisions, kept free of
 * Android types so the standalone suite in
 * app-android/tests pins them on a plain JVM, the
 * PrivilegeNoticePolicy pattern.
 *
 * The rules:
 * - Fail-open is the invariant: no state of the bridge
 *   can hold the splash indefinitely. The watchdog's
 *   fire always ends with the latch released.
 * - The bound is the named setting
 *   opening_gate_watchdog_ms. Its shipped default is
 *   derived from the raise's own step bounds (the full
 *   derivation is in docs/DRIFT-0.36.129.md), so the
 *   watchdog fires only on a raise that is truly hung,
 *   never on one that is merely slow. The fallback
 *   below mirrors the shipped default for an unreadable
 *   config, the OpeningActivity emblem-scale shape.
 * - The recovery ladder runs in order: record, interrupt
 *   the raise thread, destroy the child process where
 *   the app holds a handle, release the gate. Only a
 *   thread still stuck after the interrupt and its
 *   grace reaches the last rung.
 * - The last rung is the app process's own restart, the
 *   strongest recovery an app can perform on itself:
 *   the stuck native call lives in the app process, so
 *   killing the process clears it. A whole-phone reboot
 *   is not available to an app without root or a
 *   working shell channel, and the shell channel is the
 *   thing that hung. The restart is guarded by the
 *   named switch opening_gate_restart_enabled and by a
 *   once-per-boot marker: it fires at most once in a
 *   boot, so it cannot loop.
 * - A stuck thread in a boot whose restart is already
 *   spent (or switched off) fails the gate open for the
 *   rest of the boot: the gate stops waiting on the
 *   bridge at launch, the app enters without it, and
 *   the state rides the recorded raise outcome inside,
 *   under the existing failure rules.
 */
public final class OpeningWatchdogPolicy {

    /** The persisted raise word for a watchdog incident,
     *  in the recordRaise word style of
     *  Alpha83PrivilegeAutoStart ("no_pairing", "down"):
     *  the raise did not land within the bound and the
     *  watchdog released the gate. */
    public static final String RAISE_WORD_WATCHDOG_TIMEOUT =
        "watchdog_timeout";

    /** Mirror of the opening_gate_watchdog_ms shipped
     *  default (600 s), used only when the config cannot
     *  be read. The setting is the value's home. */
    public static final long FALLBACK_WATCHDOG_MS = 600_000L;

    /** Mirror of the opening_gate_restart_enabled
     *  shipped default (on), same standing. */
    public static final boolean FALLBACK_RESTART_ENABLED =
        true;

    /** Stuck-thread decisions, the last rung of the
     *  ladder. */
    public static final int STUCK_RESTART = 1;
    public static final int STUCK_FAIL_OPEN = 2;

    private OpeningWatchdogPolicy() {}

    /** The watchdog bound to arm: the configured value
     *  when it is a positive number of milliseconds,
     *  the shipped default otherwise. A non-positive
     *  config value is unreadable, not a request to fire
     *  at once. */
    public static long boundOrFallback(long configuredMs) {
        return configuredMs > 0
            ? configuredMs : FALLBACK_WATCHDOG_MS;
    }

    /** Whether the splash gate waits on the launch raise
     *  at all in this boot. A boot that already proved
     *  the gate can hang, and spent its recovery, fails
     *  open: no latch, no watchdog, no wait. */
    public static boolean gateArmed(boolean failOpenThisBoot) {
        return !failOpenThisBoot;
    }

    /** The last-rung decision for a raise thread still
     *  stuck after the interrupt and its grace: restart
     *  the app process when the switch is on and this
     *  boot has not spent its one restart; fail the gate
     *  open for the rest of the boot otherwise. Either
     *  way the outcome is terminal for the incident, and
     *  the restart can never fire twice in one boot. */
    public static int stuckDecision(boolean restartEnabled,
                                    boolean restartUsedThisBoot) {
        if (restartEnabled && !restartUsedThisBoot) {
            return STUCK_RESTART;
        }
        return STUCK_FAIL_OPEN;
    }
}

package net.itak.phoneagent;

/**
 * Standalone tests for PrivilegeNoticePolicy, the pure
 * decision half of the privilege bridge's notice and
 * auto-raise rules (0.36.127). No Android runtime is
 * needed: compile this file together with
 * PrivilegeNoticePolicy.java and run it.
 *
 *   javac -d /tmp/pnpt PrivilegeNoticePolicy.java PrivilegeNoticePolicyTest.java
 *   java -cp /tmp/pnpt net.itak.phoneagent.PrivilegeNoticePolicyTest
 *
 * The shapes pinned: NEVER_STARTED produces no launch
 * popup (it is a never-set-up state, not a failure);
 * each previously-working down reason still shows the
 * failure popup; the automatic raise is due on app
 * start and on boot when a pairing exists, never when
 * the bridge is up or unpaired, and retries wait out
 * the backoff.
 */
public final class PrivilegeNoticePolicyTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // The never-set-up state: no launch popup.
        check("never started shows no launch notice",
            !PrivilegeNoticePolicy.showLaunchNotice(
                PrivilegeNoticePolicy.REASON_NEVER_STARTED));
        check("never started is named",
            PrivilegeNoticePolicy.isNeverStarted(
                PrivilegeNoticePolicy.REASON_NEVER_STARTED));
        check("no binder is not never started",
            !PrivilegeNoticePolicy.isNeverStarted(
                PrivilegeNoticePolicy.REASON_NO_BINDER));

        // A setup that worked before and now fails
        // keeps the plain failure box, one per reason.
        check("no binder (started before) shows the notice",
            PrivilegeNoticePolicy.showLaunchNotice(
                PrivilegeNoticePolicy.REASON_NO_BINDER));
        check("binder dead shows the notice",
            PrivilegeNoticePolicy.showLaunchNotice(
                PrivilegeNoticePolicy.REASON_BINDER_DEAD));
        check("app level only shows the notice",
            PrivilegeNoticePolicy.showLaunchNotice(
                PrivilegeNoticePolicy.REASON_APP_LEVEL_ONLY));
        check("permission denied shows the notice",
            PrivilegeNoticePolicy.showLaunchNotice(
                PrivilegeNoticePolicy.REASON_PERMISSION_DENIED));

        // Nothing else shows it: up (empty word), an
        // unknown word, and null.
        check("empty reason shows no notice",
            !PrivilegeNoticePolicy.showLaunchNotice(""));
        check("unknown reason shows no notice",
            !PrivilegeNoticePolicy.showLaunchNotice("SOMETHING_ELSE"));
        check("null reason shows no notice",
            !PrivilegeNoticePolicy.showLaunchNotice(null));

        // The automatic raise decision, as the app
        // start and boot entries share it: due when
        // the bridge is down and a pairing exists.
        check("raise due on first attempt with a pairing",
            PrivilegeNoticePolicy.raiseDue(false, true, 100_000L, 0L, 0));
        check("raise not due when the bridge is up",
            !PrivilegeNoticePolicy.raiseDue(true, true, 100_000L, 0L, 0));
        check("raise not due with no pairing stored",
            !PrivilegeNoticePolicy.raiseDue(false, false, 100_000L, 0L, 0));

        // Retries are automatic with backoff, not a
        // button: inside the backoff window no new
        // attempt is due; once it elapses, one is.
        long t0 = 1_000_000L;
        check("retry not due inside the first backoff",
            !PrivilegeNoticePolicy.raiseDue(
                false, true, t0 + 10_000L, t0, 0));
        check("retry due after the first backoff",
            PrivilegeNoticePolicy.raiseDue(
                false, true,
                t0 + PrivilegeNoticePolicy.RAISE_BACKOFF_BASE_MS, t0, 0));
        check("second failure waits twice as long",
            !PrivilegeNoticePolicy.raiseDue(
                false, true,
                t0 + PrivilegeNoticePolicy.RAISE_BACKOFF_BASE_MS, t0, 1)
            && PrivilegeNoticePolicy.raiseDue(
                false, true,
                t0 + 2 * PrivilegeNoticePolicy.RAISE_BACKOFF_BASE_MS, t0, 1));

        // The backoff table itself: base, doubling,
        // capped.
        check("backoff starts at the base",
            PrivilegeNoticePolicy.backoffMs(0)
                == PrivilegeNoticePolicy.RAISE_BACKOFF_BASE_MS);
        check("backoff doubles per failure",
            PrivilegeNoticePolicy.backoffMs(1)
                == 2 * PrivilegeNoticePolicy.RAISE_BACKOFF_BASE_MS
            && PrivilegeNoticePolicy.backoffMs(2)
                == 4 * PrivilegeNoticePolicy.RAISE_BACKOFF_BASE_MS);
        check("backoff is capped",
            PrivilegeNoticePolicy.backoffMs(20)
                == PrivilegeNoticePolicy.RAISE_BACKOFF_CAP_MS);

        // The boot sequence decisions (0.36.127, from
        // adb-auto-enable), one per row of the matrix
        // the boot entry consults:
        // - permission held, debugging off: the setting
        //   is written, then discovery, then the raise.
        check("boot: held and off enables then raises",
            PrivilegeNoticePolicy.bootAction(true, false, false)
                == PrivilegeNoticePolicy.BOOT_ENABLE_THEN_RAISE);
        // - permission missing, debugging off: stop at
        //   once, no retry loop, state reported.
        check("boot: missing and off stops",
            PrivilegeNoticePolicy.bootAction(false, false, false)
                == PrivilegeNoticePolicy.BOOT_STOP_NO_PERMISSION);
        // - permission missing, debugging on: discovery
        //   and the raise proceed without the permission.
        check("boot: missing and on raises",
            PrivilegeNoticePolicy.bootAction(false, true, false)
                == PrivilegeNoticePolicy.BOOT_RAISE);
        // - permission held, debugging on: plain raise.
        check("boot: held and on raises",
            PrivilegeNoticePolicy.bootAction(true, true, false)
                == PrivilegeNoticePolicy.BOOT_RAISE);
        // - Android reverted our enable: stop and wait
        //   for the next trigger, whichever permission
        //   state, as long as debugging is off. (With
        //   debugging on there is nothing to revert.)
        check("boot: reverted enable stops",
            PrivilegeNoticePolicy.bootAction(true, false, true)
                == PrivilegeNoticePolicy.BOOT_STOP_REVERTED);
        check("boot: reverted with debugging on still raises",
            PrivilegeNoticePolicy.bootAction(true, true, true)
                == PrivilegeNoticePolicy.BOOT_RAISE);

        // The self-grant decision: due exactly when the
        // server is up and the permission is missing.
        check("self-grant due when up and unheld",
            PrivilegeNoticePolicy.selfGrantDue(true, false));
        check("self-grant not due when already held",
            !PrivilegeNoticePolicy.selfGrantDue(true, true));
        check("self-grant not due when the server is down",
            !PrivilegeNoticePolicy.selfGrantDue(false, false));

        System.out.println("PrivilegeNoticePolicyTest: "
            + passed + " passed");
    }
}

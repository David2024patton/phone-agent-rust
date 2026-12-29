package net.itak.phoneagent;

import android.content.Context;

/**
 * The retargeted privileged control path (0.36.59): the
 * one road the agent's privileged actions travel. Before
 * this release the action tools called the external
 * shim directly. Now every privileged input and exec
 * call goes through this seam, which asks
 * PrivilegeTransport for the transport and dispatches:
 *
 *   OWN_SERVER        through Alpha83PrivilegeClient
 *                     into Alpha83's own server.
 *   SHIZUKU_FALLBACK  through the existing ShizukuShim,
 *                     unchanged, as a fallback inside
 *                     this one module.
 *   NONE              the call does not run.
 *
 * The context the seam needs is the app context the
 * shell registers at startup (App.onCreate calls
 * registerAppContext). Callers that held the old direct
 * shape keep working: ActionTools now calls this class
 * instead of the shim.
 *
 * NG35 join point (release 0.36.37, parked): its
 * PrivilegedInstaller dispatch currently calls
 * ShizukuShim.runPrivileged and RootShell directly. At
 * landing, that dispatch routes through
 * runPrivileged() below instead, with the install
 * method setting feeding PrivilegeTransport.pick, so
 * the own server becomes the first install transport
 * and the external route stays as its fallback. The
 * exact join points are listed in DRIFT-0.36.59.
 */
public final class PrivilegedControl {
    private PrivilegedControl() {}

    private static volatile Context appContext;

    /** Registers the app context at startup. */
    public static void registerAppContext(Context ctx) {
        if (ctx != null) {
            appContext = ctx.getApplicationContext();
        }
    }

    private static Context ctx() {
        return appContext;
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** True when any privileged transport can run now.
     *  A not-ready answer is also the at-need moment
     *  (0.36.127): it fires the silent auto raise, so
     *  the first hands action that finds the bridge
     *  down raises it from the saved pairing instead
     *  of only failing. The raise is fire-and-forget
     *  and backoff-gated inside Alpha83Privilege-
     *  AutoStart, so consulting readiness stays cheap
     *  and no caller waits on it. */
    public static boolean isReady() {
        Context c = ctx();
        boolean ready;
        if (c != null) {
            ready = PrivilegeTransport.chooseLive(c)
                != PrivilegeTransport.NONE;
        } else {
            try {
                ready = ShizukuShim.isReady();
            } catch (Throwable t) {
                ready = false;
            }
        }
        if (!ready && c != null) {
            try {
                Alpha83PrivilegeAutoStart.requestAutoRaise(c);
            } catch (Throwable ignored) {}
        }
        return ready;
    }

    /** Taps one point on the given display through the
     *  chosen transport. */
    public static boolean inputTap(int display, int x, int y) {
        return dispatchInput("tap on display " + display,
            new String[]{"-d", String.valueOf(display),
                "tap", String.valueOf(x), String.valueOf(y)},
            () -> ShizukuShim.inputTap(display, x, y));
    }

    /** Swipes on the given display through the chosen
     *  transport. */
    public static boolean inputSwipe(int display, int x1, int y1,
                                     int x2, int y2,
                                     long durationMs) {
        return dispatchInput("swipe on display " + display,
            new String[]{"-d", String.valueOf(display),
                "swipe", String.valueOf(x1), String.valueOf(y1),
                String.valueOf(x2), String.valueOf(y2),
                String.valueOf(durationMs)},
            () -> ShizukuShim.inputSwipe(display, x1, y1,
                x2, y2, durationMs));
    }

    /** Sends one key event on the given display through
     *  the chosen transport. */
    public static boolean inputKey(int display, int keycode) {
        return dispatchInput("key on display " + display,
            new String[]{"-d", String.valueOf(display),
                "keyevent", String.valueOf(keycode)},
            () -> ShizukuShim.inputKey(display, keycode));
    }

    private interface FallbackCall {
        boolean run();
    }

    private static boolean dispatchInput(String what,
                                         String[] ownWords,
                                         FallbackCall fallback) {
        Context c = ctx();
        PrivilegeTransport transport = c == null
            ? (ShizukuShim.isReady()
                ? PrivilegeTransport.SHIZUKU_FALLBACK
                : PrivilegeTransport.NONE)
            : PrivilegeTransport.chooseLive(c);
        switch (transport) {
            case OWN_SERVER: {
                boolean ok = Alpha83PrivilegeClient.input(c,
                    ownWords);
                diag("privilege bridge: " + what
                    + " via OWN_SERVER " + (ok ? "ran" : "failed"));
                return ok;
            }
            case SHIZUKU_FALLBACK: {
                boolean ok = fallback.run();
                diag("privilege bridge: " + what
                    + " via SHIZUKU_FALLBACK "
                    + (ok ? "ran" : "failed"));
                return ok;
            }
            default: {
                diag("privilege bridge: " + what
                    + " not run, no transport is ready");
                return false;
            }
        }
    }

    /**
     * Runs one command through the chosen transport and
     * returns its ShellRun, or null when no transport was
     * dispatched. This is the seam the NG35 privileged
     * installer joins at landing: on the fallback leg it
     * needs the external shim's runPrivileged, which
     * arrives with release 0.36.37; until that landing
     * the fallback leg here answers null (not dispatched)
     * for exec, while input on the fallback leg already
     * runs through the shim's input road above.
     */
    public static ShellRun runPrivileged(String[] command,
                                         long timeoutMs,
                                         int maxOutputChars) {
        Context c = ctx();
        if (c == null) return null;
        PrivilegeTransport transport =
            PrivilegeTransport.chooseLive(c);
        if (transport == PrivilegeTransport.OWN_SERVER) {
            return Alpha83PrivilegeClient.exec(c, command);
        }
        if (transport == PrivilegeTransport.SHIZUKU_FALLBACK) {
            diag("privilege bridge: exec on the fallback leg"
                + " waits for the 0.36.37 landing join"
                + " (DRIFT-0.36.59)");
            return null;
        }
        return null;
    }
}

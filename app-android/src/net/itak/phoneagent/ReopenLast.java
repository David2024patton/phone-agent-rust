package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;

import org.json.JSONObject;

/**
 * Reopen the last conversation at launch (0.36.114).
 *
 * The remembered id already lives on the UiSettings prefs
 * road (lastOpenedThread, written whenever a conversation
 * is opened); this helper is the one cold start read of it.
 * HomeActivity calls maybeReopen once per process, after
 * its onboarding gate: the helper asks the core for the
 * decision (the named switch
 * reopen_last_conversation_enabled, default on, lives in
 * the core settings) and, on a thread route, opens that
 * conversation in MainActivity over the home list, so Back
 * still lands home. A remembered conversation that no
 * longer exists, a crew thread id (crew conversations open
 * on their own surface, never here), the switch off, or
 * any failure at all leaves the start exactly as it was:
 * the home list, no error shown. Diagnostics and the
 * telemetry pulse carry the decision reason name and
 * counts only, never a thread id, title, or content.
 */
public final class ReopenLast {
    private ReopenLast() {}

    /** One attempt per process: a process start is a cold
     *  start, and a recreated Home inside a live process is
     *  not one. */
    private static boolean attempted = false;

    /** Pulse event names, one per decision outcome. */
    static final String PULSE_REOPENED = "reopen_last_conversation";
    static final String PULSE_HOME = "reopen_home";

    /**
     * Runs the cold start reopen decision once. Returns
     * true when a conversation was opened. Never throws:
     * every failure path is a plain home start.
     */
    public static boolean maybeReopen(Activity act) {
        if (attempted) return false;
        attempted = true;
        try {
            String lastId = UiSettings.lastOpenedThread(act);
            boolean exists = false;
            if (lastId != null && !lastId.isEmpty()) {
                ChatStore.ThreadData t = ChatStore.load(act, lastId);
                exists = t != null && !ChatStore.isCrew(t);
            }
            String json = Core.nativeReopenDecisionJson(
                lastId == null ? "" : lastId, exists);
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("reopen: no decision from the core, "
                    + "home start");
                return false;
            }
            JSONObject o = new JSONObject(json);
            String reason = o.optString("reason", "");
            if (!"thread".equals(o.optString("route", ""))) {
                Core.nativeDiag("reopen: home start, reason " + reason);
                Core.nativePulse(PULSE_HOME);
                return false;
            }
            String threadId = o.optString("threadId", "");
            if (threadId.isEmpty()) {
                Core.nativeDiag("reopen: thread route with no id, "
                    + "home start");
                return false;
            }
            Intent i = new Intent(act, MainActivity.class);
            i.putExtra(MainActivity.EXTRA_THREAD_ID, threadId);
            if (RunStore.isCodeThread(act, threadId)) {
                i.putExtra(MainActivity.EXTRA_CODE_THREAD, true);
            }
            act.startActivity(i);
            Core.nativeDiag("reopen: reopened the last conversation");
            Core.nativePulse(PULSE_REOPENED);
            return true;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("reopen: check failed ("
                    + t.getClass().getSimpleName()
                    + "), home start");
            } catch (Throwable ignored) {}
            return false;
        }
    }
}

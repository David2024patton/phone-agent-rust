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
 *
 * The room return (0.36.135) is this same mechanism on a
 * second arrival: each room (Assistant and Code) keeps
 * its own remembered id on the same prefs road
 * (UiSettings.lastThreadForRoom, written by the same open
 * paths, classified by the thread's own mode), the same
 * core decision rules on it under the same switch, and
 * maybeRestoreRoom opens it when the shell lands the
 * user in that room. The one shape difference is the
 * opening itself: when the remembered conversation's
 * screen is still alive and is the one the user last
 * stood in, it is brought forward untouched, so its
 * unsent composer text and scroll survive the round
 * trip (RoomReturnPolicy); otherwise it opens fresh from
 * the store, exactly as the cold start does.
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
    /** The room road's own pulse names (0.36.135), so a
     *  room return reads apart from a cold start in the
     *  telemetry while the decision stays one mechanism. */
    static final String PULSE_ROOM_RESTORED = "room_conversation_restored";
    static final String PULSE_ROOM_HOME = "room_conversation_home";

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
            openThread(act, threadId,
                RunStore.isCodeThread(act, threadId), false);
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

    /**
     * The room return (0.36.135): the shell has landed
     * the user in a room (Assistant or Code) by section
     * navigation, and the room restores the conversation
     * it remembers. The facts and the decision are the
     * cold start's own: the room's remembered id from the
     * UiSettings road, the shell's store check (the
     * thread still exists, is not a crew thread, and its
     * own mode still names this room), and the core's
     * decision under the same named switch. A remembered
     * conversation that is gone, the switch off, or any
     * failure leaves the room exactly as it was: its home
     * surface, no error shown. Returns true when a
     * conversation was opened or brought forward.
     */
    public static boolean maybeRestoreRoom(Activity act,
                                           boolean codeRoom) {
        try {
            String lastId = UiSettings.lastThreadForRoom(act, codeRoom);
            boolean restorable = false;
            if (lastId != null && !lastId.isEmpty()) {
                ChatStore.ThreadData t = ChatStore.load(act, lastId);
                if (t != null && !ChatStore.isCrew(t)) {
                    if (RunStore.isCodeThread(act, lastId) == codeRoom) {
                        restorable = true;
                    } else {
                        // The thread lives in the other
                        // room (a record written by the
                        // 0.36.131 mode flip, removed in
                        // 0.36.136, before modes became
                        // fixed at creation): this room's
                        // record is stale, so forget it
                        // here and land home.
                        UiSettings.clearRoomThread(act, codeRoom,
                            lastId);
                    }
                }
            }
            String json = Core.nativeReopenDecisionJson(
                lastId == null ? "" : lastId, restorable);
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("reopen: room return, no decision "
                    + "from the core, room home");
                return false;
            }
            JSONObject o = new JSONObject(json);
            String reason = o.optString("reason", "");
            if (!"thread".equals(o.optString("route", ""))) {
                Core.nativeDiag("reopen: room return, room home, "
                    + "reason " + reason);
                Core.nativePulse(PULSE_ROOM_HOME);
                return false;
            }
            String threadId = o.optString("threadId", "");
            if (threadId.isEmpty()) {
                Core.nativeDiag("reopen: room return, thread route "
                    + "with no id, room home");
                return false;
            }
            // The return shape (RoomReturnPolicy): the
            // remembered screen brought forward untouched
            // when it is alive and is the conversation the
            // user last stood in; a fresh open otherwise.
            MainActivity live = App.conversationFor(threadId);
            boolean bringForward =
                RoomReturnPolicy.decideOpenMode(live != null,
                    live != null && App.frontConversation() == live)
                    == RoomReturnPolicy.OpenMode.BRING_FORWARD;
            openThread(act, threadId, codeRoom, bringForward);
            Core.nativeDiag("reopen: room return restored the "
                + "remembered conversation, "
                + (bringForward ? "brought forward" : "opened fresh"));
            Core.nativePulse(PULSE_ROOM_RESTORED);
            return true;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("reopen: room return check failed ("
                    + t.getClass().getSimpleName()
                    + "), room home");
            } catch (Throwable ignored) {}
            return false;
        }
    }

    /** The one opening both roads share: the conversation
     *  in MainActivity over the current surface, carrying
     *  its thread id and, for a Code thread, its mode.
     *  A bring-forward adds the reorder flag, so a live
     *  screen for the thread surfaces as itself instead
     *  of a second instance being built over it; when no
     *  instance is alive the same intent simply creates
     *  the screen, which loads the thread from the store. */
    private static void openThread(Activity act, String threadId,
                                   boolean codeThread,
                                   boolean bringForward) {
        Intent i = new Intent(act, MainActivity.class);
        i.putExtra(MainActivity.EXTRA_THREAD_ID, threadId);
        if (codeThread) {
            i.putExtra(MainActivity.EXTRA_CODE_THREAD, true);
        }
        if (bringForward) {
            i.addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
        }
        act.startActivity(i);
    }
}

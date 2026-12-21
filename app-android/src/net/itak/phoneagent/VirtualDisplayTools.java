package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONObject;

/**
 * The bridge between the screens and the second screen
 * session policy (Phase 8 part two). The policy lives in
 * the Rust crate pa-virtual-display and owns the session
 * states and transitions; this class owns only the seam:
 * it keeps the persisted state word, hands the core the
 * state, one event word, and the platform facts from
 * ShizukuShim, and persists the state word the core returns.
 *
 * Step replies carry the keys the core promises: state,
 * user_line, diag_line, input_allowed, and prompt_repair.
 * Nothing here throws: a step that cannot run answers with
 * a plain failure line and the persisted state.
 */
public final class VirtualDisplayTools {

    /** SharedPreferences key for the persisted state word.
     *  The file is ShizukuShim.PREFS, shared with the paired
     *  boot count. */
    public static final String KEY_STATE = "state";

    /** The state word a fresh install steps from. */
    public static final String DEFAULT_STATE = "off";

    /** The one line shown when a step cannot be read at all. */
    public static final String STEP_FAILED_LINE =
        "The second screen state could not be read.";

    private VirtualDisplayTools() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /** The persisted session state word. */
    public static String currentState(Context ctx) {
        try {
            if (ctx == null) return DEFAULT_STATE;
            SharedPreferences prefs = ctx.getSharedPreferences(
                ShizukuShim.PREFS, Context.MODE_PRIVATE);
            String state = prefs.getString(KEY_STATE, DEFAULT_STATE);
            return state == null || state.isEmpty()
                ? DEFAULT_STATE : state;
        } catch (Throwable t) {
            return DEFAULT_STATE;
        }
    }

    private static void persistState(Context ctx, String state) {
        try {
            if (ctx == null || state == null || state.isEmpty()) return;
            SharedPreferences prefs = ctx.getSharedPreferences(
                ShizukuShim.PREFS, Context.MODE_PRIVATE);
            prefs.edit().putString(KEY_STATE, state).apply();
        } catch (Throwable t) {
            diag("second screen: the session state could not be "
                + "saved (" + t.getClass().getSimpleName() + ")");
        }
    }

    /**
     * Steps the policy once with the given event word and
     * returns the parsed step JSON. The returned state word
     * is persisted before the reply is handed back, and a
     * diag_line in the reply is written to the diagnostics.
     * On any failure the reply is a small JSON carrying the
     * failure line as its user_line and the persisted state.
     */
    public static JSONObject step(Context ctx, String eventWord) {
        String before = currentState(ctx);
        try {
            String facts = ShizukuShim.factsJson(ctx).toString();
            String reply = Core.nativeVirtualDisplayStep(
                before, eventWord, facts);
            if (reply == null || reply.isEmpty()) {
                throw new IllegalStateException("empty step reply");
            }
            JSONObject out = new JSONObject(reply);
            String next = out.optString("state", "");
            if (!next.isEmpty()) {
                persistState(ctx, next);
            } else {
                out.put("state", before);
            }
            String diagLine = out.optString("diag_line", "");
            if (!diagLine.isEmpty()) {
                diag("second screen: " + diagLine);
            }
            return out;
        } catch (Throwable t) {
            diag("second screen: a policy step failed ("
                + t.getClass().getSimpleName() + ")");
            JSONObject out = new JSONObject();
            try {
                out.put("state", before);
                out.put("user_line", STEP_FAILED_LINE);
                out.put("input_allowed", false);
            } catch (Throwable ignored) {}
            return out;
        }
    }
}

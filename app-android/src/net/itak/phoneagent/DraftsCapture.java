package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

/**
 * The capture half of drafts held for a tap
 * (Phase 21 step 4): when a live run's approval ask
 * for an outward action is refused, expires, or is
 * deferred, the prepared work is held as a draft in
 * the core's drafts store instead of dying at the
 * ask. AgentRunner calls this with the parked ask's
 * tool and arguments, the decision word, and the run
 * id, before it sends the decision to the session.
 *
 * Only outward classes are held: a draft_intent or
 * world_acting call is prepared work aimed outside
 * the chat. A refused read or sensitive ask prepared
 * nothing to hold, so it holds nothing. The core
 * decides the draft's kind from the tool name and
 * stores the finished content, its target, the
 * active Pro that prepared it, and the run it came
 * from. This file only moves strings across the
 * Core seam and pulses the result's events through
 * DraftsActivity's helper shape (names only).
 */
public final class DraftsCapture {
    private DraftsCapture() {}

    /** Hold the parked ask's prepared work as a
     *  draft, when the decision word is a refusal, an
     *  expiry, or a deferral and the ask's class is an
     *  outward one. Any other decision or class holds
     *  nothing. Never throws: a failed hold is a diag
     *  line, and the run's own decision still goes to
     *  the session unchanged. */
    public static void hold(Context ctx, JSONObject action,
                            String decision, String runId,
                            long atUnixSeconds) {
        try {
            if (action == null || decision == null) return;
            String reason;
            if (ApprovalPrompt.DECISION_DENY_ONCE.equals(decision)
                || ApprovalPrompt.DECISION_ALWAYS_DENY.equals(decision)) {
                reason = "refused";
            } else if (ApprovalPrompt.DECISION_EXPIRED.equals(decision)) {
                reason = "expired";
            } else {
                return;
            }
            String cls = action.optString("class", "");
            if (!"world_acting".equals(cls) && !"draft_intent".equals(cls)) {
                return;
            }
            String tool = action.optString("tool", "");
            if (tool.isEmpty()) return;
            JSONObject args = action.optJSONObject("arguments");
            if (args == null) args = new JSONObject();
            Pals.Pal pal = Pals.active(ctx);
            JSONObject cmd = new JSONObject();
            cmd.put("cmd", "hold");
            cmd.put("tool", tool);
            cmd.put("arguments", args);
            cmd.put("reason", reason);
            cmd.put("pal_id", pal == null ? "" : pal.id);
            cmd.put("pal_name", pal == null ? "" : pal.name);
            cmd.put("run_id", runId == null ? "" : runId);
            cmd.put("at_unix", atUnixSeconds);
            JSONObject result = DraftsActivity.command(cmd);
            if (result != null && result.optBoolean("ok", false)) {
                Core.nativeDiag("drafts: prepared work from the tool "
                    + tool + " held as " + result.optString("id", "a draft")
                    + " after the ask was " + reason);
            } else {
                Core.nativeDiag("drafts: prepared work from the tool "
                    + tool + " was not held: "
                    + (result == null ? "no answer from the core"
                        : result.optString("note", "")));
            }
        } catch (Throwable t) {
            try {
                Core.nativeDiag("drafts: hold failed: "
                    + t.getClass().getSimpleName());
            } catch (Throwable ignored) {}
        }
    }
}

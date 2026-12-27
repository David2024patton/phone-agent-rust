package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;

import org.json.JSONObject;

import java.util.TimeZone;

/**
 * The shell side of scheduled automations (parity KG35):
 * the due check that runs when the app opens, and the
 * step driver that walks a workflow run through its
 * steps. All workflow state lives in core/29-automations
 * through the Core natives; this file only moves between
 * the store, the run records, and MainActivity.
 *
 * A workflow run is a sequence of ordinary agent runs:
 * each step opens as a fresh thread the way a home new
 * chat is born (the current model pick, the active Pro
 * applied), marked as a Code thread, which is the
 * marking that routes a send through AgentRunner, the
 * agent loop, and the approvals ladder, and MainActivity
 * is opened with the step's run prompt as EXTRA_RUN_TEXT.
 * A step therefore goes through exactly the approvals a
 * live run goes through; nothing here holds or widens an
 * approval. When the step's run record settles, the
 * driver reports its outcome to the store and launches
 * the next step the store names, or stops: the run's
 * outcome is in the store's history either way, and a
 * step that could not start is recorded blocked there,
 * never silently.
 *
 * No background execution is promised or claimed: the
 * due check and the step advance happen when the app
 * runs, and a workflow that came due while the app was
 * closed runs on the next opening and says so in its
 * record. Schedules decide when a run starts, never
 * when it is killed; no step here carries a time limit.
 */
public final class Automations {

    private Automations() { }

    /** The last due check this process ran, epoch ms.
     *  Checks are throttled to the named check interval
     *  setting, read from the native state JSON, so a
     *  home resume does not hammer the store. */
    private static long lastCheckMs = 0;

    /** The device UTC offset in seconds, the way the
     *  native schedule math wants it. */
    static long utcOffsetSecs(long nowMs) {
        return TimeZone.getDefault().getOffset(nowMs) / 1000L;
    }

    static void pulse(String event) {
        if (event == null || event.isEmpty()) return;
        try { Core.nativePulse(event); } catch (Throwable ignored) { }
    }

    /**
     * Open one step of a workflow run as an ordinary
     * agent run: a fresh Code thread under the active
     * Pro, the step linked to it in the store, and
     * MainActivity opened with the step prompt. Returns
     * true when the step was launched.
     */
    public static boolean launchStep(Activity act, String runId, String prompt) {
        try {
            if (runId == null || runId.isEmpty()
                || prompt == null || prompt.isEmpty()) return false;
            ChatStore.ThreadData t = ChatStore.create("");
            try {
                Pals.applyActive(act, t);
            } catch (Throwable e) {
                Core.nativeDiag("pals: apply on automation step thread skipped: "
                    + e.getClass().getSimpleName());
            }
            ChatStore.save(act, t);
            // The Code thread marking is what makes this
            // an agent run with a run record and the
            // approvals ladder, rather than a plain chat
            // reply.
            RunStore.markCodeThread(act, t.id);
            UiSettings.setLastOpenedThread(act, t.id);
            try {
                Core.nativeAutomationsRecordStepLink(runId, t.id, "");
            } catch (Throwable ignored) { }

            Intent i = new Intent(act, MainActivity.class);
            i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
            i.putExtra(MainActivity.EXTRA_CODE_THREAD, true);
            i.putExtra(MainActivity.EXTRA_RUN_TEXT, prompt);
            act.startActivity(i);
            return true;
        } catch (Throwable e) {
            try {
                Core.nativeDiag("automations: step launch skipped: "
                    + e.getClass().getSimpleName());
            } catch (Throwable ignored) { }
            return false;
        }
    }

    /**
     * Check for a due workflow and, when one is found,
     * start its run and open its first step. Returns true
     * when a run was launched. Called from HomeActivity
     * when the home surface resumes; one workflow starts
     * at a time, and the rest stay due for the next
     * opening or the next resume that finds the way
     * clear.
     */
    public static boolean launchDueIfAny(Activity act) {
        try {
            long now = System.currentTimeMillis();
            JSONObject state = new JSONObject(
                Core.nativeAutomationsStateJson(now, utcOffsetSecs(now)));
            if (!state.optBoolean("enabled", false)) return false;
            long interval = state.optLong("check_interval_ms", 0L);
            if (interval > 0 && now - lastCheckMs < interval) return false;
            lastCheckMs = now;
            if (!state.isNull("active_run")) return false;
            String json = Core.nativeAutomationsLaunchDue(now, utcOffsetSecs(now));
            JSONObject root = new JSONObject(json);
            if (!root.optBoolean("ok", false)) return false;
            JSONObject due = root.optJSONObject("due");
            if (due == null) return false;
            String runId = due.optString("run_id", "");
            String prompt = due.optString("prompt", "");
            if (runId.isEmpty() || prompt.isEmpty()) return false;
            pulse(root.optString("event", ""));
            Core.nativeDiag("automations: launching a due workflow as ordinary runs"
                + (due.optBoolean("late", false)
                    ? " (late, the app was closed)" : ""));
            return launchStep(act, runId, prompt);
        } catch (Throwable e) {
            try {
                Core.nativeDiag("automations: due check skipped: "
                    + e.getClass().getSimpleName());
            } catch (Throwable ignored) { }
            return false;
        }
    }

    /**
     * Advance the active workflow run when its current
     * step's run record has settled: report the outcome
     * to the store, then launch the next step (or the
     * check retry) the store names. A step still running
     * or paused leaves the run untouched. A step waiting
     * for approval is reported once per resume; the store
     * holds it as the current step until its run record
     * settles, which is how the approvals ladder keeps
     * its say over a workflow step.
     */
    public static void advanceIfAny(Activity act) {
        try {
            long now = System.currentTimeMillis();
            JSONObject state = new JSONObject(
                Core.nativeAutomationsStateJson(now, utcOffsetSecs(now)));
            if (state.isNull("active_run")) return;
            JSONObject active = state.optJSONObject("active_run");
            if (active == null) return;
            String runId = active.optString("run_id", "");
            String threadId = active.optString("current_thread_id", "");
            if (runId.isEmpty() || threadId.isEmpty()) return;
            JSONObject rec = RunStore.forThread(act, threadId);
            if (rec == null) return;
            String runState = rec.optString("state", "");
            String outcome = outcomeWords(runState);
            if (outcome.isEmpty()) return;
            String runRecordId = rec.optString("runId", "");
            if (!runRecordId.isEmpty()) {
                try {
                    Core.nativeAutomationsRecordStepLink(runId, threadId, runRecordId);
                } catch (Throwable ignored) { }
            }
            String detail = RunStore.STATE_INTERRUPTED.equals(runState)
                ? "The step's run was interrupted before it finished." : "";
            JSONObject answer = new JSONObject(Core.nativeAutomationsStepOutcome(
                runId, outcome, detail, System.currentTimeMillis()));
            if (!answer.optBoolean("ok", false)) return;
            pulse(answer.optString("event", ""));
            String advance = answer.optString("advance", "");
            if ("next".equals(advance) || "retry".equals(advance)) {
                String prompt = answer.optString("prompt", "");
                if (!prompt.isEmpty()) {
                    Core.nativeDiag("automations: launching the next workflow step");
                    launchStep(act, runId, prompt);
                }
            }
        } catch (Throwable e) {
            try {
                Core.nativeDiag("automations: advance skipped: "
                    + e.getClass().getSimpleName());
            } catch (Throwable ignored) { }
        }
    }

    /** Run record state to the store's outcome words.
     *  An empty answer means the step is still in
     *  flight and nothing is reported yet. */
    static String outcomeWords(String state) {
        if (RunStore.STATE_WAITING.equals(state)) return "Waiting for approval";
        if (RunStore.STATE_DONE.equals(state)) return "Finished";
        if (RunStore.STATE_FAILED.equals(state)) return "Failed";
        if (RunStore.STATE_STOPPED.equals(state)) return "Stopped";
        if (RunStore.STATE_INTERRUPTED.equals(state)) return "Blocked";
        return "";
    }
}

package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;

import org.json.JSONObject;

import java.util.TimeZone;

/**
 * The shell side of standing jobs (Phase 21 step 3): the
 * due check that runs when the app opens, and the outcome
 * refresh that keeps each job's last-run pointer honest.
 * All job state lives in core/29-standing-jobs through
 * the Core natives; this file only moves between the
 * store, the run records, and MainActivity.
 *
 * A due job starts as an ordinary agent run: a fresh
 * thread is created the way HomeActivity creates one
 * (the current model pick, the active Pal applied), it
 * is marked as a Code thread, which is the marking that
 * routes a send through AgentRunner, the agent loop, and
 * the approvals ladder (the plain chat runner writes no
 * run record and runs no tools), and MainActivity is
 * opened with the job's run prompt as EXTRA_RUN_TEXT, so
 * the run takes the exact send path a typed Code message
 * takes, under the active Pal, producing an ordinary run
 * record. No background execution is promised or
 * claimed: the check happens when the app runs, and a
 * job that came due while the app was closed runs now,
 * on opening, with its lateness in the prompt and so in
 * its run record.
 */
public final class StandingJobs {

    private StandingJobs() { }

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

    /** Whether a due check is due itself: the named
     *  check interval has passed since the last one. */
    private static boolean checkDue(long now) {
        try {
            JSONObject state = new JSONObject(
                Core.nativeJobsStateJson(now, utcOffsetSecs(now)));
            long interval = state.optLong("check_interval_ms", 0L);
            return interval <= 0 || now - lastCheckMs >= interval;
        } catch (Throwable e) {
            return true;
        }
    }

    /**
     * Check for a due job and, when one is found and no
     * run is already being launched by this call, open it
     * as an ordinary run. Returns true when a run was
     * launched. Called from HomeActivity when the home
     * surface is created and resumed; one job launches at
     * a time, and the rest stay due for the next opening
     * or the next resume that finds the way clear.
     */
    public static boolean launchDueIfAny(Activity act) {
        try {
            long now = System.currentTimeMillis();
            if (!checkDue(now)) return false;
            lastCheckMs = now;
            String json = Core.nativeJobsLaunchNext(now, utcOffsetSecs(now));
            JSONObject root = new JSONObject(json);
            if (!root.optBoolean("ok", false)) return false;
            JSONObject due = root.optJSONObject("due");
            if (due == null) return false;
            String jobId = due.optString("job_id", "");
            String prompt = due.optString("prompt", "");
            if (jobId.isEmpty() || prompt.isEmpty()) return false;
            String event = root.optString("event", "");
            if (!event.isEmpty()) {
                try { Core.nativePulse(event); } catch (Throwable ignored) { }
            }
            Core.nativeDiag("standing jobs: launching a due job as an ordinary run"
                + (due.optBoolean("late", false) ? " (late, the app was closed)" : ""));

            // The thread is born the way a home new chat is
            // born: the current model pick, the active Pal
            // applied under the same guard, saved, and set
            // as the last opened thread.
            // An empty model name is the same fallback a
            // home new chat uses when no model is picked;
            // MainActivity resolves the effective model
            // before it sends.
            ChatStore.ThreadData t = ChatStore.create("");
            try {
                Pals.applyActive(act, t);
            } catch (Throwable e) {
                Core.nativeDiag("pals: apply on standing job thread skipped: "
                    + e.getClass().getSimpleName());
            }
            ChatStore.save(act, t);
            // The Code thread marking is what makes this
            // an agent run with a run record and the
            // approvals ladder, rather than a plain chat
            // reply. The job is Assistant work; the agent
            // loop is the only run engine the harness has.
            RunStore.markCodeThread(act, t.id);
            UiSettings.setLastOpenedThread(act, t.id);
            try {
                Core.nativeJobsRecordLink(jobId, t.id, "");
            } catch (Throwable ignored) { }

            Intent i = new Intent(act, MainActivity.class);
            i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
            i.putExtra(MainActivity.EXTRA_CODE_THREAD, true);
            i.putExtra(MainActivity.EXTRA_RUN_TEXT, prompt);
            act.startActivity(i);
            return true;
        } catch (Throwable e) {
            try {
                Core.nativeDiag("standing jobs: due check skipped: "
                    + e.getClass().getSimpleName());
            } catch (Throwable ignored) { }
            return false;
        }
    }

    /**
     * Refresh each launched job's stored outcome from its
     * run record, so the jobs list and the brief read what
     * the run actually did. Run record states map to the
     * plain outcome words the store carries.
     */
    public static void refreshOutcomes(Context ctx) {
        try {
            long now = System.currentTimeMillis();
            JSONObject state = new JSONObject(
                Core.nativeJobsStateJson(now, utcOffsetSecs(now)));
            org.json.JSONArray jobs = state.optJSONArray("jobs");
            if (jobs == null) return;
            for (int k = 0; k < jobs.length(); k++) {
                JSONObject job = jobs.optJSONObject(k);
                if (job == null) continue;
                String threadId = job.optString("last_thread_id", "");
                if (threadId.isEmpty()) continue;
                JSONObject rec = RunStore.forThread(ctx, threadId);
                if (rec == null) continue;
                String outcome = outcomeWords(rec.optString("state", ""));
                if (outcome.isEmpty()) continue;
                String runId = rec.optString("runId", "");
                String id = job.optString("id", "");
                if (!runId.isEmpty()) {
                    try { Core.nativeJobsRecordLink(id, threadId, runId); }
                    catch (Throwable ignored) { }
                }
                if (!outcome.equals(job.optString("last_outcome", ""))) {
                    try { Core.nativeJobsRecordOutcome(id, outcome); }
                    catch (Throwable ignored) { }
                }
            }
        } catch (Throwable e) {
            try {
                Core.nativeDiag("standing jobs: outcome refresh skipped: "
                    + e.getClass().getSimpleName());
            } catch (Throwable ignored) { }
        }
    }

    /** Run record state to the store's outcome words. */
    static String outcomeWords(String state) {
        if (RunStore.STATE_RUNNING.equals(state)) return "Running";
        if (RunStore.STATE_WAITING.equals(state)) return "Waiting for approval";
        if (RunStore.STATE_PAUSED.equals(state)) return "Paused";
        if (RunStore.STATE_DONE.equals(state)) return "Finished";
        if (RunStore.STATE_FAILED.equals(state)) return "Failed";
        if (RunStore.STATE_STOPPED.equals(state)) return "Stopped";
        if (RunStore.STATE_INTERRUPTED.equals(state)) return "Interrupted";
        return "";
    }
}

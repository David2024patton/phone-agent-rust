package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicReference;

/**
 * The action-driving half of AgentRunner: the loop that takes
 * each session action (call_model, compact, reroute,
 * await_plan_approval, paused, finished, failed, stopped) and
 * does the work it asks for, on the runner's worker thread.
 * Split out of AgentRunner so each file stays one job. All run
 * state lives on the runner; this class only drives it.
 */
final class AgentDriver {
    private final AgentRunner r;

    AgentDriver(AgentRunner runner) { this.r = runner; }

    void drive(JSONObject firstAction) {
        JSONObject action = firstAction;
        try {
            while (action != null) {
                action = waitIfLoopPaused(action);
                if (action == null) { settleStopped(); return; }
                r.onActionPrelude(action);
                String kind = action.optString("action", "");
                if ("call_model".equals(kind)) {
                    action = doCallModel(action);
                } else if ("compact".equals(kind)) {
                    action = doCompact(action);
                } else if ("reroute".equals(kind)) {
                    action = doReroute(action);
                } else if ("await_plan_approval".equals(kind)) {
                    action = doAwaitApproval(action);
                } else if ("await_tool_approval".equals(kind)) {
                    action = doAwaitToolApproval(action);
                } else if ("paused".equals(kind)) {
                    action = doParked(action, AgentRunner.PARK_SESSION_PAUSED,
                        RunStore.STATE_PAUSED);
                } else if ("finished".equals(kind)) {
                    settleFinished(action);
                    return;
                } else if ("failed".equals(kind)) {
                    settleFailed(action.optString("class", "failure"),
                        action.optString("message", "The run failed."));
                    return;
                } else if ("stopped".equals(kind)) {
                    settleStopped();
                    return;
                } else if ("state".equals(kind)) {
                    // A plain state answer with no action to
                    // drive: the run cannot proceed honestly.
                    settleFailed("failure",
                        action.optString("error",
                            "The run stopped without a next step."));
                    return;
                } else {
                    Core.nativeDiag("agent run: unknown action " + kind);
                    settleFailed("failure", "The run stopped on an unknown step.");
                    return;
                }
                if (isStopSettled()) { settleStopped(); return; }
            }
            settleFailed("failure", "The run ended without an answer.");
        } catch (Throwable t) {
            Core.nativeDiag("agent run: driver failed: " + t);
            settleFailed("failure", "The run stopped: " + t.getClass().getSimpleName());
        }
    }

    // ---- Parks ---------------------------------------------------

    private boolean isStopSettled() {
        synchronized (r.lock) { return r.stopSettled; }
    }

    /** Loop-top pause hold: parks before driving the next action
     *  until resume injects or clears, or stop settles. Returns
     *  the action to drive, or null when the run was stopped. */
    private JSONObject waitIfLoopPaused(JSONObject pending) {
        synchronized (r.lock) {
            if (!r.loopPauseRequested) return pending;
            r.parkMode = AgentRunner.PARK_LOOP_PAUSE;
            r.setState(AgentRunner.STATE_PAUSED, r.step);
            while (r.loopPauseRequested && !r.stopSettled
                    && r.injectedAction == null) {
                try { r.lock.wait(); } catch (InterruptedException e) { break; }
            }
            r.parkMode = AgentRunner.PARK_NONE;
            if (r.stopSettled) return null;
            if (r.injectedAction != null) {
                JSONObject a = r.injectedAction;
                r.injectedAction = null;
                return a;
            }
            r.setState(AgentRunner.STATE_RUNNING, r.step);
            return pending;
        }
    }

    /** A park that waits for an injected action (resume or plan
     *  answer) or a stop. Returns the injected action, or null
     *  when the run was stopped while parked. */
    private JSONObject waitParked(int parkMode) {
        synchronized (r.lock) {
            r.parkMode = parkMode;
            while (r.injectedAction == null && !r.stopSettled) {
                try { r.lock.wait(); } catch (InterruptedException e) { break; }
            }
            r.parkMode = AgentRunner.PARK_NONE;
            if (r.stopSettled) return null;
            JSONObject a = r.injectedAction;
            r.injectedAction = null;
            return a;
        }
    }

    private JSONObject doParked(JSONObject action, int parkMode, String recState) {
        r.setState(AgentRunner.STATE_PAUSED, r.step);
        return waitParked(parkMode);
    }

    private JSONObject doAwaitApproval(JSONObject action) {
        JSONArray plan = action.optJSONArray("plan");
        String planText = action.optString("plan_text", "");
        try {
            if (plan != null) r.record.put("plan", plan);
            // The brief stamp (Phase 21 step 2): a record
            // parked waiting is an open approval ask, and
            // the brief names waiting asks by kind. A plan
            // ask's kind is "plan" and it names no tool.
            r.record.put("waitingKind", "plan");
            r.record.put("waitingTool", "");
            r.record.put("state", RunStore.STATE_WAITING);
            RunStore.update(r.ctx, r.record);
        } catch (Exception ignored) {}
        r.setState(AgentRunner.STATE_WAITING, r.step);
        r.firePlanReady(plan == null ? new JSONArray() : plan, planText);
        // The pending-approval notification (0.36.143):
        // carry the ask to the user when they are not
        // looking at this run.
        r.notePlanWaiting();
        return waitParked(AgentRunner.PARK_APPROVAL);
    }

    /** A tool ask park, the plan park's shape: the run record
     *  and the run state both go to waiting, the action goes to
     *  the runner's UI path (Callbacks.onToolAsk, which shows
     *  ApprovalPrompt), and the driver parks until the UI's
     *  answer comes back through AgentRunner.answerToolAsk as
     *  the injected next action, or a stop settles the run. The
     *  decision word the human picked passes through the runner
     *  to the session unchanged; the driver never rewrites it. */
    private JSONObject doAwaitToolApproval(JSONObject action) {
        try {
            // The brief stamp (Phase 21 step 2): the ask's
            // kind is the action class word the approvals
            // policy issued it under, and the tool is the
            // call that was asked about. Both ride the
            // action the agent loop already built.
            r.record.put("waitingKind",
                action.optString("class", ""));
            r.record.put("waitingTool",
                action.optString("tool", ""));
            r.record.put("state", RunStore.STATE_WAITING);
            RunStore.update(r.ctx, r.record);
        } catch (Exception ignored) {}
        r.setState(AgentRunner.STATE_WAITING, r.step);
        r.fireToolAsk(action);
        // The pending-approval notification (0.36.143):
        // carry the ask to the user when they are not
        // looking at this run.
        r.noteToolAskWaiting(action);
        return waitParked(AgentRunner.PARK_TOOL_APPROVAL);
    }

    // ---- Steps -----------------------------------------------------

    /** Picks the entry for one step, loads it when it differs
     *  from the engine's current entry, and waits for the load. */
    private boolean ensureEntryFor(String phase) {
        ModelEntry pick = null;
        if (r.options != null && r.options.dualPlanning) {
            pick = "planning".equals(phase)
                ? r.options.planningEntry : r.options.executionEntry;
        }
        if (pick == null) pick = r.effectiveEntry();
        if (pick == null) return r.engine.isReady();
        ModelEntry cur = r.engine.current();
        if (cur != null && pick.id != null && pick.id.equals(cur.id)) return true;
        final CountDownLatch latch = new CountDownLatch(1);
        final boolean[] ok = {false};
        r.engine.loadEntry(r.ctx, pick, new ChatEngine.LoadCallback() {
            @Override public void onLoaded(boolean loaded) {
                ok[0] = loaded;
                latch.countDown();
            }
        });
        try { latch.await(); } catch (InterruptedException e) { return false; }
        return ok[0];
    }

    private static final class StepOut {
        boolean ok; String text = ""; String calls = "";
        String finish = ""; long durationMs = 0;
        /** This step's own thought signal, from the engine's
         *  snapshot of the serving provider (0.36.144): the
         *  step record's thought fact, no longer the run's
         *  cumulative flag. */
        boolean thought;
    }

    private StepOut runStep(String messagesJson, int maxTokens) {
        return runStep(messagesJson, maxTokens, null);
    }

    /** True when this step will run on the on-device provider:
     *  the engine's current entry is a local one. */
    private boolean stepProviderIsLocal() {
        ModelEntry cur = r.engine.current();
        if (cur != null) return !cur.isRemote();
        ModelEntry eff = r.effectiveEntry();
        return eff == null || !eff.isRemote();
    }

    private StepOut runStep(String messagesJson, int maxTokens,
                            String toolsJson) {
        final StepOut out = new StepOut();
        final CountDownLatch latch = new CountDownLatch(1);
        final StringBuilder full = new StringBuilder();
        r.stepInFlight = true;
        // A local step with tools offered takes the local
        // tool-call path: the tools JSON rides this same
        // executeStep call, and the engine's local dispatch
        // hands the step to LocalProvider.generateRawWithTools,
        // which is where a local reply becomes a tool call (or
        // a refused call) instead of plain text. Remote steps
        // carry the tools to the provider's request builder.
        boolean localTools = toolsJson != null && !toolsJson.isEmpty()
            && stepProviderIsLocal();
        if (localTools) {
            Core.nativeDiag("agent run: step tools offered on the "
                + "local provider, using the local tool-call path");
        }
        final long stepStartMs = System.currentTimeMillis();
        r.engine.executeStep(messagesJson, maxTokens, toolsJson,
            new ChatEngine.StepListener() {
                @Override public void onPiece(String piece) {
                    if (piece == null) return;
                    full.append(piece);
                    r.fireLive(full.toString());
                }
                @Override public void onToolCallsLive(
                        String toolCallsJson) {
                    r.fireLiveToolCalls(toolCallsJson);
                }
                @Override public void onUsageLive(String usageJson) {
                    // The live speed pill: the door's real
                    // completion count over the step's
                    // elapsed time, computed by the runner
                    // only when both are real.
                    try {
                        JSONObject u = new JSONObject(usageJson);
                        long completion = u.optLong(
                            "completionTokens", -1);
                        if (completion >= 0) {
                            r.fireSpeed(completion,
                                System.currentTimeMillis()
                                    - stepStartMs);
                        }
                    } catch (Exception ignored) {}
                }
                @Override public void onDone(boolean ok, String finalText,
                        String toolCallsJson, String finishReason,
                        long durationMs) {
                    out.ok = ok;
                    out.text = finalText == null ? "" : finalText;
                    out.calls = toolCallsJson == null ? "" : toolCallsJson;
                    out.finish = finishReason == null ? "" : finishReason;
                    out.durationMs = durationMs;
                    // The engine snapshot landed before this
                    // callback (its own onDone snapshots
                    // first): this step's own thought signal.
                    out.thought = r.engine.lastTurnThought();
                    latch.countDown();
                }
            });
        try { latch.await(); } catch (InterruptedException ignored) {}
        r.stepInFlight = false;
        if (out.thought) r.thoughtSeen = true;
        return out;
    }

    /** The run's cumulative thought flag, from the engine's
     *  snapshot of the serving provider's own signal (the
     *  remote stream's thought flag or the local engine's
     *  last-generate flag, 0.36.144). The per-step fact
     *  rides StepOut.thought; this flag is the record's
     *  any-step-thought summary the settle writes. */
    private void noteThought() {
        try {
            if (r.engine.lastTurnThought()) {
                r.thoughtSeen = true;
            }
        } catch (Throwable ignored) {}
    }

    private JSONObject reportFor(StepOut out) {
        try {
            JSONObject rep = new JSONObject();
            rep.put("ok", out.ok);
            rep.put("text", out.text);
            JSONArray calls = new JSONArray();
            if (out.calls != null && !out.calls.trim().isEmpty()) {
                try { calls = new JSONArray(out.calls); }
                catch (Exception e) {
                    Core.nativeDiag("agent run: tool calls did not parse");
                }
            }
            rep.put("tool_calls", calls);
            rep.put("finish_reason", out.finish);
            rep.put("error_code", r.engine.lastStepErrorCode());
            rep.put("error_message", r.engine.lastStepErrorMessage());
            // NG14 wire facts for the retrier: the numeric
            // status, the door's Retry-After, and the
            // failure's own retryable flag, when reported.
            int status = r.engine.lastStepErrorStatus();
            if (status >= 0) rep.put("status_code", status);
            long retryAfter = r.engine.lastStepRetryAfterSeconds();
            if (retryAfter >= 0) {
                rep.put("retry_after_seconds", retryAfter);
            }
            Boolean retryable = r.engine.lastStepRetryable();
            if (retryable != null) rep.put("retryable", retryable);
            long in = r.engine.lastTurnInTokens();
            long outTok = r.engine.lastTurnOutTokens();
            if (in >= 0 && outTok >= 0) {
                JSONObject usage = new JSONObject();
                usage.put("prompt", in);
                usage.put("completion", outTok);
                // The door's own total when it reported one;
                // the split's sum only when it did not.
                long total = r.engine.lastTurnTotalTokens();
                usage.put("total", total >= 0 ? total : in + outTok);
                // The splits (0.36.144), each present only
                // when the door reported it, so the session
                // record can tell a reported split from an
                // unreported one.
                long cached = r.engine.lastTurnCachedTokens();
                if (cached >= 0) usage.put("cached", cached);
                long cacheWrite = r.engine.lastTurnCacheWriteTokens();
                if (cacheWrite >= 0) {
                    usage.put("cache_write", cacheWrite);
                }
                long reasoning = r.engine.lastTurnReasoningTokens();
                if (reasoning >= 0) usage.put("reasoning", reasoning);
                rep.put("usage", usage);
            }
            long reasoningBytes = r.engine.lastTurnReasoningBytes();
            if (reasoningBytes > 0) {
                rep.put("reasoning_bytes", reasoningBytes);
            }
            rep.put("duration_ms", out.durationMs);
            // This step's own thought fact (0.36.144): the
            // session's step record and its thinking checks
            // read the step that actually thought, not the
            // run's cumulative flag.
            rep.put("thought", out.thought);
            return rep;
        } catch (Exception e) {
            Core.nativeDiag("agent run: report build failed: " + e);
            return new JSONObject();
        }
    }

    /** The usage object the compaction report carries
     *  (0.36.145): the same shape the step report builds
     *  inline, in 0.36.144's keyed-only form: the door's
     *  own total when it reported one, and the cached,
     *  cache-write, and reasoning splits each present
     *  only when the door reported it, so the core can
     *  tell a reported split from an unreported one.
     *  Null when the turn reported no usage, so an
     *  unreported turn stays unreported on the wire
     *  instead of reading as zeros. Before this helper,
     *  the compaction report carried no usage object at
     *  all and its reported usage read as zeros in the
     *  core. */
    private JSONObject usageJson() {
        try {
            long in = r.engine.lastTurnInTokens();
            long outTok = r.engine.lastTurnOutTokens();
            if (in < 0 || outTok < 0) return null;
            JSONObject usage = new JSONObject();
            usage.put("prompt", in);
            usage.put("completion", outTok);
            long total = r.engine.lastTurnTotalTokens();
            usage.put("total", total >= 0 ? total : in + outTok);
            long cached = r.engine.lastTurnCachedTokens();
            if (cached >= 0) usage.put("cached", cached);
            long cacheWrite = r.engine.lastTurnCacheWriteTokens();
            if (cacheWrite >= 0) {
                usage.put("cache_write", cacheWrite);
            }
            long reasoning = r.engine.lastTurnReasoningTokens();
            if (reasoning >= 0) usage.put("reasoning", reasoning);
            return usage;
        } catch (Exception e) {
            Core.nativeDiag("agent run: usage build failed: " + e);
            return null;
        }
    }

    private JSONObject sendReport(JSONObject rep, boolean compaction) {
        try {
            String out = compaction
                ? Core.nativeAgentReportCompaction(r.handle, rep.toString())
                : Core.nativeAgentReport(r.handle, rep.toString());
            if (out == null || out.isEmpty()) return null;
            return new JSONObject(out);
        } catch (Exception e) {
            Core.nativeDiag("agent run: report failed: " + e);
            return null;
        }
    }

    /** NG14: a retry announcement on an action (retry_
     *  delay_ms present) is written into the run record
     *  (the retries array: kind, step, attempt, delay,
     *  reason, when) and then waited out here, on the
     *  driver thread. The wait is a wait only: it never
     *  ends the run, and a stop settled during it is
     *  honored by the drive loop right after. */
    private void noteRetryAndWait(JSONObject action, String kind) {
        if (!action.has("retry_delay_ms")) return;
        long delayMs = action.optLong("retry_delay_ms", 0);
        int attempt = action.optInt("retry_attempt", 0);
        String reason = action.optString("retry_reason", "");
        try {
            JSONArray retries = r.record.optJSONArray("retries");
            if (retries == null) retries = new JSONArray();
            JSONObject entry = new JSONObject();
            entry.put("kind", kind);
            entry.put("step", r.step);
            entry.put("attempt", attempt);
            entry.put("delayMs", delayMs);
            entry.put("reason", reason);
            entry.put("atMs", System.currentTimeMillis());
            retries.put(entry);
            r.record.put("retries", retries);
            RunStore.update(r.ctx, r.record);
        } catch (Exception e) {
            Core.nativeDiag("agent run: retry record failed: " + e);
        }
        Core.nativeDiag("agent run: retry " + attempt + " of "
            + kind + " after " + delayMs + " ms: " + reason);
        Core.nativePulse("agent_step_retry");
        if (delayMs > 0) {
            try { Thread.sleep(delayMs); }
            catch (InterruptedException ignored) {}
        }
    }

    private JSONObject doCallModel(JSONObject action) {
        noteRetryAndWait(action, "step");
        int stepNo = action.optInt("step", r.step + 1);
        r.setState(AgentRunner.STATE_RUNNING, stepNo);
        // Step heartbeat, written before the step's model call
        // runs: the record names the step now in flight and
        // when it started, so a process death mid-step leaves
        // the step named on disk for the startup sweep. The
        // runner holds the same start time for the run bar's
        // elapsed display.
        long stepNow = System.currentTimeMillis();
        r.stepStartedMs = stepNow;
        try {
            r.record.put("currentStep", stepNo);
            r.record.put("stepStartedMs", stepNow);
            r.record.put("heartbeatMs", stepNow);
            RunStore.update(r.ctx, r.record);
        } catch (Exception ignored) {}
        String phase = action.optString("phase", "executing");
        JSONArray msgs = action.optJSONArray("messages");
        if (msgs != null) r.lastMessages = msgs;
        if (!ensureEntryFor(phase)) {
            StepOut failed = new StepOut();
            failed.ok = false;
            return sendReport(reportFor(failed), false);
        }
        int maxTokens = action.has("max_tokens")
            ? action.optInt("max_tokens", Core.nativeMaxTokens())
            : Core.nativeMaxTokens();
        // Tool definitions ride model steps only when a
        // family is active for this run: a forge family when
        // the user message mentioned its forge (GitHub,
        // GitLab, Forgejo, Bitbucket, Azure, SourceHut), or
        // the chat tools family when the message (or the
        // active Pal) calls for the chat talents.
        // activeToolsJson merges every active family, and is
        // null when none is active. Compaction steps and
        // reroutes carry none.
        String toolsJson = r.activeToolsJson();
        StepOut out = runStep(msgs == null ? "[]" : msgs.toString(),
            maxTokens, toolsJson);
        if (isStopSettled()) {
            // The stop command already settled the session; still
            // hand the report in, per the stop contract, and let
            // its stopped answer end the run.
            JSONObject ans = sendReport(reportFor(out), false);
            return ans != null ? ans : stoppedAction();
        }
        return sendReport(reportFor(out), false);
    }

    private JSONObject doCompact(JSONObject action) {
        noteRetryAndWait(action, "compaction");
        int attempt = action.optInt("attempt", 1);
        // NG13: an overflow recovery's compact action
        // carries the user-visible notice (the provider's
        // real window, in the original's words). Hold it
        // for afterCompaction, which writes the run's
        // compaction record.
        String notice = action.optString("notice", "");
        if (!notice.isEmpty()) {
            r.pendingCompactionNotice = notice;
        }
        r.compactionAttempts = Math.max(r.compactionAttempts, attempt);
        // NG16: a chunked compaction drives one part call
        // per compact action; the action's progress line
        // ("Summarizing chat · part N" or "Combining
        // summaries · part N") is the run's live text while
        // the part runs.
        String progress = action.optString("progress", "");
        if (!progress.isEmpty()) r.fireLive(progress);
        JSONArray msgs = action.optJSONArray("messages");
        int maxTokens = action.has("max_tokens")
            ? action.optInt("max_tokens", 512)
            : 512;
        if (!ensureEntryFor("executing")) {
            StepOut failed = new StepOut();
            failed.ok = false;
            return afterCompaction(sendCompaction(failed), attempt);
        }
        // Internal calls resolve thinking OFF (NG10): the
        // summary call runs with the stored level "off" on
        // the engine, and the chat's own level is restored
        // before the next real step. The compact action
        // itself carries "thinking": "off" from the core;
        // this is the shell half of that pin.
        String savedLevel = r.engine.thinkingLevel;
        r.engine.thinkingLevel = "off";
        StepOut out;
        try {
            out = runStep(msgs == null ? "[]" : msgs.toString(),
                maxTokens);
        } finally {
            r.engine.thinkingLevel = savedLevel;
        }
        return afterCompaction(sendCompaction(out), attempt);
    }

    private JSONObject sendCompaction(StepOut out) {
        try {
            JSONObject rep = new JSONObject();
            rep.put("ok", out.ok);
            rep.put("summary_text", out.text);
            rep.put("finish_reason", out.finish);
            // NG14: a failed summary call carries the same
            // wire facts a failed step does, so the core
            // can run it through the same retrier.
            if (!out.ok) {
                rep.put("error_code", r.engine.lastStepErrorCode());
                rep.put("error_message",
                    r.engine.lastStepErrorMessage());
                int status = r.engine.lastStepErrorStatus();
                if (status >= 0) rep.put("status_code", status);
                long retryAfter =
                    r.engine.lastStepRetryAfterSeconds();
                if (retryAfter >= 0) {
                    rep.put("retry_after_seconds", retryAfter);
                }
                Boolean retryable = r.engine.lastStepRetryable();
                if (retryable != null) {
                    rep.put("retryable", retryable);
                }
            }
            // NG16: the core rejects a compaction whose
            // reply carried tool calls instead of a
            // summary, so the calls ride the report the
            // same way they ride a step report.
            JSONArray calls = new JSONArray();
            if (out.calls != null && !out.calls.trim().isEmpty()) {
                try { calls = new JSONArray(out.calls); }
                catch (Exception e) {
                    Core.nativeDiag("agent run: compaction tool calls did not parse");
                }
            }
            rep.put("tool_calls", calls);
            // 0.36.145: a compaction call is a model call
            // like any other, and its usage rides the
            // report too (the step report always carried
            // it; the compaction report read zeros in the
            // core without it). The core prices it on the
            // ok path only, the same rule as the rows.
            JSONObject usage = usageJson();
            if (usage != null) rep.put("usage", usage);
            return sendReport(rep, true);
        } catch (Exception e) {
            Core.nativeDiag("agent run: compaction report build failed: " + e);
            return null;
        }
    }

    /** Records the compaction outcome from the action that
     *  follows it: a compaction_note on that action means the
     *  fallback ran; a plain call_model means the fold completed.
     *  The folded count is not in the action payload, so it is
     *  recorded as 0 (unknown) rather than invented. */
    private JSONObject afterCompaction(JSONObject next, int attempt) {
        if (next == null) return null;
        try {
            JSONObject c = new JSONObject();
            c.put("atMs", System.currentTimeMillis());
            c.put("foldedCount", 0);
            c.put("attempts", Math.max(r.compactionAttempts, attempt));
            String note = next.optString("compaction_note", "");
            // NG13: the overflow notice doCompact held
            // from the compact action rides the record,
            // so the run shows why it folded.
            if (!r.pendingCompactionNotice.isEmpty()) {
                c.put("notice", r.pendingCompactionNotice);
                r.pendingCompactionNotice = "";
            }
            if (!note.isEmpty()) {
                c.put("outcome", "fallback");
                c.put("note", note);
            } else {
                c.put("outcome", "completed");
                c.put("note", "");
            }
            r.record.put("compaction", c);
            RunStore.update(r.ctx, r.record);
        } catch (Exception e) {
            Core.nativeDiag("agent run: compaction record failed: " + e);
        }
        return next;
    }

    private JSONObject doReroute(JSONObject action) {
        // Flatten the session's current messages to plain
        // {role, content} pairs: tool rows drop, assistant rows
        // keep only their text content.
        List<String[]> history = new ArrayList<String[]>();
        String lastUser = r.lastUserText;
        for (int i = 0; i < r.lastMessages.length(); i++) {
            JSONObject m = r.lastMessages.optJSONObject(i);
            if (m == null) continue;
            String role = m.optString("role", "");
            if ("tool".equals(role)) continue;
            String content = m.optString("content", "");
            history.add(new String[]{role, content});
            if ("user".equals(role) && !content.isEmpty()) lastUser = content;
        }
        final StepOut out = new StepOut();
        final CountDownLatch latch = new CountDownLatch(1);
        final StringBuilder full = new StringBuilder();
        r.stepInFlight = true;
        final String userText = lastUser;
        r.engine.execute(userText, history, new ChatEngine.ExecListener() {
            @Override public void onPiece(String piece) {
                if (piece == null) return;
                full.append(piece);
                r.fireLive(full.toString());
            }
            @Override public void onDone(boolean ok, long durationMs,
                                          String finalText) {
                out.ok = ok;
                out.text = finalText == null ? "" : finalText;
                out.durationMs = durationMs;
                latch.countDown();
            }
        });
        try { latch.await(); } catch (InterruptedException ignored) {}
        r.stepInFlight = false;
        noteThought();
        try {
            JSONObject rep = new JSONObject();
            rep.put("ok", out.ok);
            rep.put("text", out.text);
            rep.put("tool_calls", new JSONArray());
            rep.put("finish_reason", "");
            rep.put("error_code", "");
            rep.put("error_message", out.ok ? ""
                : r.engine.lastFailureMessage());
            rep.put("duration_ms", out.durationMs);
            return sendReport(rep, false);
        } catch (Exception e) {
            Core.nativeDiag("agent run: reroute report build failed: " + e);
            return null;
        }
    }

    private static JSONObject stoppedAction() {
        try { return new JSONObject("{\"action\":\"stopped\"}"); }
        catch (Exception e) { return new JSONObject(); }
    }

    // ---- Settling ---------------------------------------------------

    /** Every settle writes stepsUsed through here, so no
     *  terminal record keeps the stale 0 from create: the
     *  caller passes the finished action's steps_used when it
     *  has one, else the driver's tracked step count. */
    private void completeRecord(String state, int stepsUsed) {
        try {
            long now = System.currentTimeMillis();
            r.record.put("state", state);
            r.record.put("endedMs", now);
            r.record.put("durationMs", now - r.startedMs);
            r.record.put("thought", r.thoughtSeen);
            r.record.put("stepsUsed", stepsUsed);
            RunStore.update(r.ctx, r.record);
        } catch (Exception ignored) {}
    }

    /** The parent gate: a plain problem line when any child
     *  listed on this record is not accounted for, or null
     *  when every child is. A child is accounted for only
     *  when its own record is terminal with its ending
     *  written: done with a report, failed with a reason,
     *  stopped, or interrupted with a report. A child still
     *  in a live state, a child with no record, and a child
     *  that ended without its ending written are each named
     *  here, so the parent can never be called finished over
     *  a vanished child. No child spawner exists in the app
     *  yet, so the children array ships empty today and this
     *  gate passes trivially until one lands. */
    private String childGateProblem() {
        JSONArray children = r.record == null
            ? null : r.record.optJSONArray("children");
        if (children == null || children.length() == 0) return null;
        for (int i = 0; i < children.length(); i++) {
            String childId = children.optString(i, "");
            if (childId.isEmpty()) continue;
            JSONObject child = RunStore.byId(r.ctx, childId);
            if (child == null) {
                return "A child run, " + childId + ", has no "
                    + "record, so this run cannot be called finished.";
            }
            String cs = child.optString("state", "");
            if (RunStore.STATE_DONE.equals(cs)) {
                if (child.optString("report", "").isEmpty()) {
                    return "A child run, " + childId + ", ended "
                        + "without a report, so this run cannot "
                        + "be called finished.";
                }
            } else if (RunStore.STATE_FAILED.equals(cs)) {
                if (child.optString("failMessage", "").isEmpty()) {
                    return "A child run, " + childId + ", failed "
                        + "without a reason, so this run cannot "
                        + "be called finished.";
                }
            } else if (RunStore.STATE_STOPPED.equals(cs)) {
                // Stopped by the user is a written ending.
            } else if (RunStore.STATE_INTERRUPTED.equals(cs)) {
                if (child.optString("report", "").isEmpty()) {
                    return "A child run, " + childId + ", ended "
                        + "without a report, so this run cannot "
                        + "be called finished.";
                }
            } else {
                return "A child run, " + childId + ", is still "
                    + (cs.isEmpty() ? "in an unknown state" : cs)
                    + ", so this run cannot be called finished.";
            }
        }
        return null;
    }

    private void settleFinished(JSONObject action) {
        // The parent gate runs before anything is written as
        // done: an unaccounted child settles this run as
        // failed instead, with the child named.
        String childProblem = childGateProblem();
        if (childProblem != null) {
            settleFailed("child_unaccounted", childProblem);
            return;
        }
        // The output rules seam for runs (Phase 17): the
        // run's final assistant text and its report (the run
        // summary) are completed prose, so both go through
        // the filter here, before either is stored: the
        // report on the run record and the text (or report)
        // as the thread's assistant message, which is what
        // the run render and speech read back. Tool events
        // and their outputs on the record are not prose and
        // are never filtered.
        String text = ChatRunner.filterAssistantText(
            action.optString("text", ""));
        String report = ChatRunner.filterAssistantText(
            action.optString("report", ""));
        try {
            // A done record always carries a terminal report:
            // the action's report when it is non-empty, else
            // the run's final reply text, so a finished run
            // never sits in its own record without one.
            String terminalReport = !report.isEmpty() ? report : text;
            if (!terminalReport.isEmpty()) {
                r.record.put("report", terminalReport);
            }
            JSONArray plan = action.optJSONArray("plan");
            if (plan != null) r.record.put("plan", plan);
            JSONArray groups = action.optJSONArray("groups");
            if (groups != null) r.record.put("groups", groups);
            String ver = action.optString("verification", "");
            if (!ver.isEmpty()) r.record.put("verification", ver);
        } catch (Exception ignored) {}
        String stored = !text.isEmpty() ? text : report;
        if (r.thread != null) {
            if (!stored.isEmpty()) {
                // An agent run's reply is produced by the
                // run's effective entry (steps never route),
                // so that entry's stamp is recorded on the
                // message the same way a chat turn records
                // its producing model.
                // The reply also carries the last step's
                // turn facts (0.36.144): the engine snapshot
                // still holds the final step's reported
                // usage at settle, and the run's effective
                // entry names the door and its window, so
                // the details sheet shows the run's real
                // numbers on restore too.
                ModelEntry eff = r.effectiveEntry();
                r.thread.messages.add(new ChatStore.Msg(
                    ChatRunner.ROLE_ASSISTANT, stored,
                    System.currentTimeMillis(), "",
                    ServedStamp.ofEntry(eff), "", "", "", "",
                    r.engine.lastTurnInTokens(),
                    r.engine.lastTurnOutTokens(),
                    r.engine.lastTurnTotalTokens(),
                    r.engine.lastTurnCachedTokens(),
                    r.engine.lastTurnCacheWriteTokens(),
                    r.engine.lastTurnReasoningTokens(),
                    eff == null ? 0 : eff.contextTokens,
                    -1,
                    eff != null && eff.isRemote()));
            }
            ChatStore.save(r.ctx, r.thread);
        }
        completeRecord(RunStore.STATE_DONE,
            action.has("steps_used")
                ? action.optInt("steps_used", r.step) : r.step);
        r.setState(AgentRunner.STATE_DONE, r.step);
        r.endSessionOnce();
        r.fireFinished(r.record);
    }

    private void settleFailed(String cls, String msg) {
        if (r.ended) return;
        // A failed run always words its cause: an empty reason
        // becomes the no-reason sentence, never a bare prefix.
        final String cause = msg == null || msg.trim().isEmpty()
            ? FailureText.noReasonReported("The run") : msg;
        Core.nativeDiag("agent run: "
            + FailureText.diagLine(cause));
        try {
            r.record.put("failClass", cls == null ? "" : cls);
            r.record.put("failMessage", cause);
        } catch (Exception ignored) {}
        if (r.thread != null) {
            r.thread.messages.add(new ChatStore.Msg(
                ChatRunner.ROLE_ASSISTANT,
                FailureText.storedFailure(
                    ChatRunner.FAILURE_PREFIX, cause),
                System.currentTimeMillis()));
            ChatStore.save(r.ctx, r.thread);
        }
        completeRecord(RunStore.STATE_FAILED, r.step);
        r.setState(AgentRunner.STATE_FAILED, r.step);
        r.endSessionOnce();
        r.fireFailed(cls, cause);
    }

    private void settleStopped() {
        if (r.ended) return;
        completeRecord(RunStore.STATE_STOPPED, r.step);
        r.setState(AgentRunner.STATE_STOPPED, r.step);
        r.endSessionOnce();
        r.fireFinished(r.record);
    }
}

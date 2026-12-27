package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The plain-chat compaction driver (U9): before a plain
 * turn runs, this checks the turn's history against the
 * serving model's window through the core's plain
 * compaction seam (core/07-agent-loop, plain_compact),
 * and when the trigger is crossed it drives the chunked
 * summary calls through ChatEngine.executeStep, one part
 * at a time, until the core lands the rebuilt history,
 * lands the fallback trim, or fails the compaction
 * plainly. The turn then runs on the rebuilt history.
 *
 * This is the same compaction road the agent loop runs
 * (same plan, same judge, same limits in the Rust
 * config), driven from the shell because a plain turn has
 * no agent session. The stored thread is never touched:
 * only the model-facing history of this one turn is
 * folded. There is no time limit and no token clock here:
 * the calls run until they settle, and at most one
 * compaction runs per turn, so a compaction can never
 * trigger itself twice in one turn.
 *
 * Any failure of the seam itself (a missing core, a bad
 * step document) leaves the history exactly as it was and
 * the turn runs uncompacted, with a diagnostic: the seam
 * must never lose a turn. A compaction the core itself
 * fails (a content rejection, a window too small) is
 * different: that failure is the turn's failure, reported
 * through onFailed with the core's plain reason, exactly
 * as the agent loop fails a run with it.
 */
public class PlainChatCompactor {

    /** The settled outcome of one preparation. */
    public interface Done {
        /** Run the turn on this history. The note is the
         *  fallback note when a fallback trim landed, and
         *  empty otherwise; it rides ahead of the reply
         *  like an engine notice. */
        void onReady(List<String[]> history, String note);
        /** The compaction failed plainly: fail the turn
         *  with this reason and send nothing. */
        void onFailed(String reason);
    }

    private final Context ctx;
    private final ChatEngine engine;
    private final List<String[]> history;
    private final Done done;
    private boolean settled = false;

    private PlainChatCompactor(Context ctx, ChatEngine engine,
                               List<String[]> history, Done done) {
        this.ctx = ctx.getApplicationContext();
        this.engine = engine;
        this.history = history;
        this.done = done;
    }

    /**
     * Prepare one plain turn's history: compact it first
     * when the core says a compaction is due, then hand
     * the (possibly rebuilt) history back through Done.
     * The callback may arrive on a background thread, the
     * same thread shape ChatEngine already reports on.
     */
    public static void prepare(Context ctx, ChatEngine engine,
                               List<String[]> history, Done done) {
        new PlainChatCompactor(ctx, engine, history, done).start();
    }

    /**
     * The window this turn is judged against, in tokens:
     * the local engine's loaded window for a local entry,
     * and the serving model's resolved window for a remote
     * entry (the Router resolution the Context sheet uses:
     * the preset default table first, then the catalog).
     * Zero when no window is published for the model, in
     * which case nothing can be judged and no compaction
     * starts.
     */
    private int windowTokens() {
        ModelEntry current = engine == null ? null : engine.current();
        if (current == null || !current.isRemote()) {
            return LocalProvider.CTX_TOKENS;
        }
        try {
            ProviderStore.Record rec =
                ProviderStore.get(ctx, current.providerId);
            if (rec == null) return 0;
            String model = current.remoteModelId;
            if (model == null || model.isEmpty()) {
                model = rec.defaultModel == null ? "" : rec.defaultModel;
            }
            return Router.resolveWindowTokens(ctx, rec, model);
        } catch (Throwable t) {
            Core.nativeDiag("plain compaction: window read failed, "
                + "skipping: " + t.getClass().getSimpleName());
            return 0;
        }
    }

    private void start() {
        int window = windowTokens();
        if (window <= 0) {
            Core.nativeDiag("plain compaction: no window published "
                + "for the serving model, skipping");
            settleReady(history, "");
            return;
        }
        JSONObject step;
        try {
            String json = Core.nativePlainCompactStart(
                historyJson(history), window);
            if (json == null || json.isEmpty()) {
                settleReady(history, "");
                return;
            }
            step = new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("plain compaction: start skipped: "
                + t.getClass().getSimpleName());
            settleReady(history, "");
            return;
        }
        String kind = step.optString("kind", "");
        if ("not_needed".equals(kind)) {
            settleReady(history, "");
        } else if ("failed".equals(kind)) {
            settleFailed(step.optString("reason",
                "Compaction failed. Choose another model and retry."));
        } else if ("call".equals(kind)) {
            Core.nativePulse("plain_compaction_started");
            drive(step);
        } else {
            Core.nativeDiag("plain compaction: unknown start kind "
                + kind + ", sending uncompacted");
            settleReady(history, "");
        }
    }

    /** Run one summary part call, then report its outcome
     *  to the core and act on the step that comes back. */
    private void drive(final JSONObject step) {
        final long handle = step.optLong("handle", 0);
        String messagesJson = step.optString("messagesJson", "[]");
        int outputTokens = step.optInt("outputTokens", 0);
        Core.nativeDiag("plain compaction: "
            + step.optString("progress", "Summarizing chat"));
        engine.executeStep(messagesJson, outputTokens,
            new ChatEngine.StepListener() {
                @Override
                public void onPiece(String piece) {
                    // Summary text is not reply text: pieces
                    // are gathered by the engine and reported
                    // whole on done, never shown.
                }

                @Override
                public void onDone(boolean ok, String finalText,
                                   String toolCallsJson,
                                   String finishReason,
                                   long durationMs) {
                    report(handle, ok, finalText, toolCallsJson,
                        finishReason);
                }
            });
    }

    private void report(long handle, boolean ok, String finalText,
                        String toolCallsJson, String finishReason) {
        boolean hasToolCalls = toolCallsJson != null
            && !toolCallsJson.isEmpty() && !"[]".equals(toolCallsJson);
        JSONObject step;
        try {
            String json = Core.nativePlainCompactReport(handle, ok,
                finalText == null ? "" : finalText,
                finishReason == null ? "" : finishReason,
                hasToolCalls);
            if (json == null || json.isEmpty()) {
                Core.nativeDiag("plain compaction: an empty report "
                    + "step, sending uncompacted");
                settleReady(history, "");
                return;
            }
            step = new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("plain compaction: report skipped: "
                + t.getClass().getSimpleName());
            settleReady(history, "");
            return;
        }
        String kind = step.optString("kind", "");
        if ("call".equals(kind)) {
            drive(step);
        } else if ("done".equals(kind)) {
            if (step.optBoolean("stillOver", false)) {
                Core.nativePulse("plain_compaction_failed");
                settleFailed(step.optString("tooLargeLine",
                    "The latest message is too large for the "
                    + "available context."));
                return;
            }
            boolean fallback = step.optBoolean("fallback", false);
            Core.nativePulse(fallback
                ? "plain_compaction_fallback"
                : "plain_compaction_landed");
            List<String[]> rebuilt =
                parseHistory(step.optString("historyJson", ""));
            if (rebuilt == null) {
                settleReady(history, "");
            } else {
                settleReady(rebuilt,
                    fallback ? step.optString("note", "") : "");
            }
        } else if ("failed".equals(kind)) {
            Core.nativePulse("plain_compaction_failed");
            settleFailed(step.optString("reason",
                "Compaction failed. Choose another model and retry."));
        } else {
            Core.nativeDiag("plain compaction: unknown report kind "
                + kind + ", sending uncompacted");
            settleReady(history, "");
        }
    }

    private void settleReady(List<String[]> ready, String note) {
        if (settled) return;
        settled = true;
        done.onReady(ready, note == null ? "" : note);
    }

    private void settleFailed(String reason) {
        if (settled) return;
        settled = true;
        done.onFailed(reason);
    }

    /** One history as the core's message JSON: an array of
     *  {"role","content"} objects, the shape every core
     *  message consumer reads. */
    static String historyJson(List<String[]> history) {
        try {
            JSONArray rows = new JSONArray();
            if (history != null) {
                for (String[] pair : history) {
                    if (pair == null || pair.length < 2) continue;
                    JSONObject row = new JSONObject();
                    row.put("role", pair[0] == null ? "" : pair[0]);
                    row.put("content", pair[1] == null ? "" : pair[1]);
                    rows.put(row);
                }
            }
            return rows.toString();
        } catch (Throwable t) {
            Core.nativeDiag("plain compaction: history JSON build "
                + "failed: " + t.getClass().getSimpleName());
            return "[]";
        }
    }

    /** The core's rebuilt history JSON back into pairs, or
     *  null when it does not parse (the caller then sends
     *  the original history, with a diagnostic). */
    static List<String[]> parseHistory(String json) {
        try {
            JSONArray rows = new JSONArray(json);
            List<String[]> out = new ArrayList<String[]>();
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                out.add(new String[]{
                    row.optString("role", ""),
                    row.optString("content", "")});
            }
            return out;
        } catch (Throwable t) {
            Core.nativeDiag("plain compaction: rebuilt history did "
                + "not parse: " + t.getClass().getSimpleName());
            return null;
        }
    }
}

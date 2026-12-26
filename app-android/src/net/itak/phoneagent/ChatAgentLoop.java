package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.List;

/**
 * One job: drive one agent tool chat turn. A plain Chat turn
 * on a Pal thread whose Pal offers agent tools (the knowledge
 * search and the skill view) runs through here instead of a
 * single generate. The loop steps the model with the tools
 * offered, runs each tool call the model makes against the
 * Pal snapshot, feeds the results back as tool rows, and
 * steps again, until the model answers with no tool calls or
 * the step cap is hit.
 *
 * The loop chains from the step callbacks, the way the engine
 * delivers them: ChatRunner has no worker thread to block on
 * a latch, so each step's done callback starts the next step.
 * Pieces stream straight through to the turn's ExecListener,
 * and the loop settles exactly once through that same
 * listener, so the runner's storage, output filtering, and
 * notices match a plain turn byte for byte. The loop never
 * throws: any failure settles the turn as failed with the
 * text gathered so far, and the runner's existing failure
 * wording applies.
 */
public class ChatAgentLoop {

    /** The most model steps one turn may take. When the cap
     *  is hit, the loop settles with the text gathered so far
     *  as the final answer instead of stepping again. */
    private static final int MAX_STEPS = 6;

    private final ChatEngine engine;
    private final String snapshotJson;
    private final String toolsJson;
    private final ChatEngine.ExecListener listener;
    private final JSONArray messages = new JSONArray();
    private final StringBuilder accumulated = new StringBuilder();
    private final long startNs = System.nanoTime();
    private boolean buildFailed = false;
    private boolean settled = false;
    private int steps = 0;

    public ChatAgentLoop(ChatEngine engine, String snapshotJson,
                         String toolsJson, List<String[]> history,
                         ChatEngine.ExecListener listener) {
        this.engine = engine;
        this.snapshotJson = snapshotJson == null ? "" : snapshotJson;
        this.toolsJson = toolsJson == null ? "" : toolsJson;
        this.listener = listener;
        try {
            if (history != null) {
                for (String[] pair : history) {
                    if (pair == null || pair.length < 2) continue;
                    JSONObject row = new JSONObject();
                    row.put("role", pair[0] == null ? "" : pair[0]);
                    row.put("content", pair[1] == null ? "" : pair[1]);
                    messages.put(row);
                }
            }
        } catch (Throwable t) {
            buildFailed = true;
            Core.nativeDiag("chat agent loop: history build failed: "
                + t.getClass().getSimpleName());
        }
    }

    /** Starts the loop's first step. */
    public void start() {
        if (buildFailed || engine == null) {
            settle(false);
            return;
        }
        step();
    }

    /** Runs one model step against the current messages, or
     *  settles with the gathered text when the step cap has
     *  already been reached. */
    private void step() {
        if (settled) return;
        if (steps >= MAX_STEPS) {
            settle(true);
            return;
        }
        steps++;
        final StringBuilder stepText = new StringBuilder();
        try {
            engine.executeStep(messages.toString(),
                Core.nativeMaxTokens(), toolsJson,
                new ChatEngine.StepListener() {
                    @Override
                    public void onPiece(String piece) {
                        if (piece == null || piece.isEmpty()) return;
                        stepText.append(piece);
                        accumulated.append(piece);
                        forwardPiece(piece);
                    }

                    @Override
                    public void onDone(boolean ok, String finalText,
                                       String toolCallsJson,
                                       String finishReason,
                                       long durationMs) {
                        onStepDone(ok, finalText, toolCallsJson,
                            stepText);
                    }
                });
        } catch (Throwable t) {
            Core.nativeDiag("chat agent loop: step failed: "
                + t.getClass().getSimpleName());
            settle(false);
        }
    }

    /** Handles one finished step: a failure settles the turn,
     *  a step with no tool calls settles it as answered, and
     *  a step with tool calls appends the assistant row and
     *  one tool row per call, then steps again. */
    private void onStepDone(boolean ok, String finalText,
                            String toolCallsJson,
                            StringBuilder stepText) {
        if (settled) return;
        try {
            if (!ok) {
                settle(false);
                return;
            }
            String text = stepText.length() > 0
                ? stepText.toString()
                : (finalText == null ? "" : finalText);
            if (stepText.length() == 0 && !text.isEmpty()) {
                // The step reported its text only at done time,
                // with no streamed pieces: it still counts as
                // visible text, so it joins the gathered text
                // and streams through like any other piece.
                accumulated.append(text);
                forwardPiece(text);
            }
            JSONArray calls = parseCalls(toolCallsJson);
            if (calls == null || calls.length() == 0) {
                if (text.isEmpty()) {
                    // A step that answered with no text and no
                    // tool calls is an empty response: the turn
                    // fails with that cause, worded on the engine
                    // so the runner's failure path reads it.
                    if (engine != null) {
                        engine.setTurnFailureMessage(
                            FailureText.emptyReply(
                                engine.servingLabel()));
                    }
                    settle(false);
                    return;
                }
                settle(true);
                return;
            }
            if (steps >= MAX_STEPS) {
                // The cap is hit: the gathered text is the
                // final answer, and the pending calls do not
                // run, because running them would need a step
                // past the cap to mean anything.
                settle(true);
                return;
            }
            appendAssistantRow(text, calls);
            appendToolRows(calls);
            step();
        } catch (Throwable t) {
            Core.nativeDiag("chat agent loop: step settle failed: "
                + t.getClass().getSimpleName());
            settle(false);
        }
    }

    /** Parses a step's tool calls JSON into an array, or null
     *  when the step produced none. */
    private JSONArray parseCalls(String toolCallsJson)
            throws Exception {
        if (toolCallsJson == null
                || toolCallsJson.trim().isEmpty()) {
            return null;
        }
        return new JSONArray(toolCallsJson);
    }

    /**
     * Appends the assistant row for a step that made tool
     * calls. The step's calls arrive as a flat array of
     * {id, name, arguments}, where arguments is a JSON string.
     * The row the next step sends back reshapes each call into
     * the provider's tool call form: the call id at the top,
     * the type named "function", and the name and the
     * arguments string nested under a "function" object.
     */
    private void appendAssistantRow(String text, JSONArray calls)
            throws Exception {
        JSONObject row = new JSONObject();
        row.put("role", "assistant");
        row.put("content", text == null ? "" : text);
        JSONArray toolCalls = new JSONArray();
        for (int i = 0; i < calls.length(); i++) {
            JSONObject call = calls.optJSONObject(i);
            if (call == null) continue;
            JSONObject fn = new JSONObject();
            fn.put("name", call.optString("name", ""));
            fn.put("arguments", call.optString("arguments", ""));
            JSONObject shaped = new JSONObject();
            shaped.put("id", call.optString("id", ""));
            shaped.put("type", "function");
            shaped.put("function", fn);
            toolCalls.put(shaped);
        }
        row.put("tool_calls", toolCalls);
        messages.put(row);
    }

    /** Runs each call against the Pal snapshot and appends
     *  one tool row per call, keyed by the call's id, carrying
     *  the tool's result text as its content. */
    private void appendToolRows(JSONArray calls) throws Exception {
        for (int i = 0; i < calls.length(); i++) {
            JSONObject call = calls.optJSONObject(i);
            if (call == null) continue;
            String id = call.optString("id", "");
            String name = call.optString("name", "");
            String arguments = call.optString("arguments", "");
            String result;
            try {
                result = Pals.runAgentTool(snapshotJson, name,
                    arguments);
            } catch (Throwable t) {
                Core.nativeDiag("chat agent loop: tool run "
                    + "failed: " + t.getClass().getSimpleName());
                result = "";
            }
            JSONObject row = new JSONObject();
            row.put("role", "tool");
            row.put("tool_call_id", id);
            row.put("content", result == null ? "" : result);
            messages.put(row);
        }
    }

    /** Streams one piece through to the turn listener,
     *  guarded: a listener failure never breaks the loop. */
    private void forwardPiece(String piece) {
        if (listener == null) return;
        try {
            listener.onPiece(piece);
        } catch (Throwable t) {
            Core.nativeDiag("chat agent loop: listener piece "
                + "failed: " + t.getClass().getSimpleName());
        }
    }

    /** Settles the turn exactly once through the turn
     *  listener, with the duration measured from the turn
     *  start and the text gathered across every step. */
    private void settle(boolean ok) {
        if (settled) return;
        settled = true;
        long durationMs =
            (System.nanoTime() - startNs) / 1_000_000L;
        if (listener == null) return;
        try {
            listener.onDone(ok, durationMs, accumulated.toString());
        } catch (Throwable t) {
            Core.nativeDiag("chat agent loop: listener done "
                + "failed: " + t.getClass().getSimpleName());
        }
    }
}

package net.itak.phoneagent;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.util.Iterator;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The local provider: one model file on this phone, run through
 * LlamaBridge. It owns the bridge session for its model: loading
 * frees any previous session first, and release frees it for good.
 * All native work runs on a worker thread owned here.
 *
 * The local engine takes one prompt and produces text only.
 * Tool calls are reported only through the tools path,
 * generateRawWithTools: there the model is told it may answer
 * with one tool-call JSON object, the reply text is parsed by
 * the core, and a parsed call fires GenListener.onToolCalls in
 * the flat shape the session accepts. Every other generate
 * path here reports text only and never calls onToolCalls.
 */
public class LocalProvider implements Provider {
    public static final int CTX_TOKENS = 4096;
    public static final int LOAD_THREADS = 4;
    public static final String PROVIDER_ID = "local";

    private final ModelEntry entry;
    private final String modelPath;
    private final String diagPath;
    private LlamaBridge bridge;
    private volatile boolean ready = false;

    /**
     * The system prompt carried by the most recent list-based
     * generate (the open thread's stored prompt, a Pal's
     * prompt in Phase 4). The single-message generate consumes
     * it, so it applies to exactly one turn and never leaks
     * into another thread's turn.
     */
    private String pendingSystem = "";

    public LocalProvider(ModelEntry entry, String modelPath, String diagPath) {
        this.entry = entry;
        this.modelPath = modelPath;
        this.diagPath = diagPath;
    }

    @Override
    public String id() {
        return PROVIDER_ID;
    }

    @Override
    public String title() {
        return entry != null ? entry.title : "";
    }

    @Override
    public boolean isReady() {
        return ready && bridge != null;
    }

    @Override
    public void load(final LoadCallback cb) {
        new Thread(() -> {
            boolean ok = false;
            try {
                if (bridge != null) {
                    try { bridge.nativeFree(); } catch (Throwable ignored) {}
                    bridge = null;
                    ready = false;
                }
                bridge = new LlamaBridge();
                bridge.nativeSetDiagPath(diagPath);
                ok = bridge.nativeLoad(modelPath, CTX_TOKENS, LOAD_THREADS);
            } catch (Throwable t) {
                Core.nativeDiag("local provider load ERROR: " + t);
                ok = false;
            }
            ready = ok;
            if (cb != null) cb.onLoaded(ok);
        }).start();
    }

    /**
     * List-based generate: the local session takes one user
     * message per turn, so this reduces the history to its
     * last user message exactly like the interface default,
     * except that a "system" entry is first lifted out and
     * held for the single-message generate to apply through
     * the bridge's per-thread system prompt override.
     */
    @Override
    public void generate(final java.util.List<String[]> messages,
                         final GenListener l) {
        String lastUser = "";
        String system = "";
        if (messages != null) {
            for (String[] m : messages) {
                if (m == null || m.length < 2 || m[1] == null) continue;
                if ("user".equals(m[0])) {
                    lastUser = m[1];
                } else if ("system".equals(m[0])) {
                    system = m[1];
                }
            }
        }
        pendingSystem = system;
        generate(lastUser, l);
    }

    @Override
    public void generate(final String userText, final GenListener l) {
        generate(userText, Core.nativeMaxTokens(), l);
    }

    /**
     * Generates one model step from a messages JSON array. The
     * local engine takes one prompt, so the array is reduced to
     * its last user message's content (see lastUserText) and
     * generated with maxTokens as this call's cap, through the
     * same path as the single-message generate. Tool calls
     * never fire here: the listener's onToolCalls is not called.
     */
    public void generateRaw(final String messagesJson,
                            final int maxTokens, final GenListener l) {
        generate(lastUserText(messagesJson), maxTokens, l);
    }

    /** The instruction a tools step opens with: the one reply
     *  shape that counts as a tool call on this path. */
    static final String TOOL_INSTRUCTION =
        "You can call one tool by replying with only this JSON: "
        + "{\"tool_call\": {\"name\": \"<name>\", \"arguments\": "
        + "{...}}}. Otherwise answer in plain text.";

    /** Cap for the whole tools system text, instruction
     *  included: tool lines beyond it are dropped, the
     *  instruction always stays. */
    static final int TOOL_SYSTEM_CAP = 900;

    /**
     * Generates one agent step with tool definitions offered,
     * the local tool-call path. The messages JSON reduces to
     * its last user text as everywhere here; the system text
     * for this one call is the tool instruction plus one line
     * per tool (name, description, argument names), capped at
     * TOOL_SYSTEM_CAP characters, and it rides the existing
     * pendingSystem path into the generate. The grammar comes
     * from the core (empty when the grammar toggle is off or
     * no tools are offered): a non-empty grammar generates
     * through the bridge's grammar call, an empty one through
     * the plain generate.
     *
     * On completion the full reply is parsed by the core: a
     * parsed call fires onToolCalls with one flat
     * {"id","name","arguments"} row (id "local-1", arguments
     * as a JSON string) and the step finishes as a normal
     * done; a malformed brace-leading reply is refused through
     * the diagnostics and the step finishes failed, so nothing
     * executes; anything else finishes as a plain text reply.
     */
    public void generateRawWithTools(final String messagesJson,
                                     final int maxTokens,
                                     final String toolsJson,
                                     final GenListener l) {
        if (!isReady()) {
            Core.nativeDiag("local provider tools generate refused: "
                + "model not loaded");
            if (l != null) l.onDone(false);
            return;
        }
        final String userText = lastUserText(messagesJson);
        final StringBuilder full = new StringBuilder();
        GenListener wrap = new GenListener() {
            @Override public void onPiece(String piece) {
                if (piece == null) return;
                full.append(piece);
                if (l != null) l.onPiece(piece);
            }
            @Override public void onDone(boolean ok) {
                if (!ok) {
                    if (l != null) l.onDone(false);
                    return;
                }
                finishToolStep(full.toString(), l);
            }
        };
        pendingSystem = toolSystemText(toolsJson);
        generateWithGrammar(userText, maxTokens, toolsJson, wrap);
    }

    /** The generate behind generateRawWithTools: the private
     *  generate path, except the bridge call is the grammar
     *  one when the core hands back a grammar for these tools.
     *  Contract (Phase 6, bridge lane):
     *  LlamaBridge.nativeGenerateWithGrammar(byte[], int,
     *  String) generates under a GBNF grammar and returns the
     *  same success flag as nativeGenerate. */
    private void generateWithGrammar(final String userText,
                                     final int maxTokens,
                                     final String toolsJson,
                                     final GenListener l) {
        final LlamaBridge b = bridge;
        final String system = pendingSystem;
        pendingSystem = "";
        new Thread(() -> {
            boolean ok = false;
            try {
                String grammar = "";
                try {
                    // Contract (Phase 6, core lane):
                    // nativeToolGrammar on Core returns the
                    // grammar for these tool definitions, or
                    // "" when the grammar is off or no tools.
                    grammar = Core.nativeToolGrammar(
                        toolsJson == null ? "" : toolsJson);
                } catch (Throwable t) {
                    Core.nativeDiag("local provider tool grammar "
                        + "read failed: "
                        + t.getClass().getSimpleName());
                }
                if (grammar == null) grammar = "";
                b.nativeSetSystemPrompt(system);
                b.setTokenListener(piece -> {
                    if (l != null) l.onPiece(piece);
                });
                byte[] userUtf8 =
                    userText.getBytes(StandardCharsets.UTF_8);
                ok = grammar.isEmpty()
                    ? b.nativeGenerate(userUtf8, maxTokens)
                    : b.nativeGenerateWithGrammar(userUtf8,
                        maxTokens, grammar);
            } catch (Throwable t) {
                Core.nativeDiag("local provider tools generate "
                    + "ERROR: " + t);
                ok = false;
            }
            if (l != null) l.onDone(ok);
        }).start();
    }

    /** Settles a finished tools step from its full reply text:
     *  the core's parse decides whether the reply was a tool
     *  call, a malformed call, or plain text. Contract
     *  (Phase 6, core lane): nativeParseToolCall on Core
     *  returns "" for a plain reply, {"call": {...}} for a
     *  call, and {"error": "reason"} for malformed
     *  brace-leading text. */
    private void finishToolStep(String fullText, GenListener l) {
        String parsed = "";
        try {
            parsed = Core.nativeParseToolCall(fullText);
        } catch (Throwable t) {
            Core.nativeDiag("local provider tool call parse "
                + "failed: " + t.getClass().getSimpleName());
        }
        if (parsed == null || parsed.trim().isEmpty()) {
            if (l != null) l.onDone(true);
            return;
        }
        try {
            JSONObject p = new JSONObject(parsed);
            JSONObject call = p.optJSONObject("call");
            if (call != null) {
                JSONObject row = new JSONObject();
                row.put("id", "local-1");
                row.put("name", call.optString("name", ""));
                Object a = call.opt("arguments");
                String argsText;
                if (a == null) {
                    argsText = "{}";
                } else if (a instanceof String) {
                    argsText = (String) a;
                } else {
                    argsText = a.toString();
                }
                row.put("arguments", argsText);
                JSONArray arr = new JSONArray();
                arr.put(row);
                if (l != null) l.onToolCalls(arr.toString());
                if (l != null) l.onDone(true);
                return;
            }
            String err = p.optString("error", "");
            if (!err.isEmpty()) {
                Core.nativeDiag("local tool call refused: " + err);
                if (l != null) l.onDone(false);
                return;
            }
        } catch (Exception e) {
            Core.nativeDiag("local provider tool call answer "
                + "did not parse: " + e);
        }
        if (l != null) l.onDone(true);
    }

    /** The system text for one tools call: the instruction,
     *  then one line per tool from the definitions JSON
     *  (OpenAI-style {"function": {...}} rows or flat rows),
     *  dropping tool lines once the cap is reached. */
    private static String toolSystemText(String toolsJson) {
        StringBuilder sb = new StringBuilder(TOOL_INSTRUCTION);
        if (toolsJson == null || toolsJson.trim().isEmpty()) {
            return sb.toString();
        }
        try {
            JSONArray tools = new JSONArray(toolsJson);
            for (int i = 0; i < tools.length(); i++) {
                JSONObject t = tools.optJSONObject(i);
                if (t == null) continue;
                JSONObject fn = t.optJSONObject("function");
                JSONObject head = fn != null ? fn : t;
                String name = head.optString("name", "");
                if (name.isEmpty()) continue;
                StringBuilder line = new StringBuilder();
                line.append("\nTool: ").append(name);
                String desc = head.optString("description", "");
                if (!desc.isEmpty()) line.append(" - ").append(desc);
                String names = argumentNames(head);
                if (!names.isEmpty()) {
                    line.append(" Arguments: ").append(names);
                }
                if (sb.length() + line.length() > TOOL_SYSTEM_CAP) {
                    break;
                }
                sb.append(line);
            }
        } catch (Exception e) {
            Core.nativeDiag("local provider tools JSON did not "
                + "parse for the system text");
        }
        return sb.toString();
    }

    /** The argument names of one tool definition: the keys of
     *  its parameters properties, or its flat arguments list
     *  (strings, or objects with a name). */
    private static String argumentNames(JSONObject head) {
        StringBuilder names = new StringBuilder();
        try {
            JSONObject params = head.optJSONObject("parameters");
            JSONObject props = params == null ? null
                : params.optJSONObject("properties");
            if (props != null) {
                Iterator<String> keys = props.keys();
                while (keys.hasNext()) {
                    if (names.length() > 0) names.append(", ");
                    names.append(keys.next());
                }
                return names.toString();
            }
            JSONArray args = head.optJSONArray("arguments");
            if (args != null) {
                for (int i = 0; i < args.length(); i++) {
                    Object a = args.opt(i);
                    String n = "";
                    if (a instanceof String) {
                        n = (String) a;
                    } else if (a instanceof JSONObject) {
                        n = ((JSONObject) a).optString("name", "");
                    }
                    if (n.isEmpty()) continue;
                    if (names.length() > 0) names.append(", ");
                    names.append(n);
                }
            }
        } catch (Exception ignored) {}
        return names.toString();
    }

    /**
     * The single-message generate with an explicit token cap,
     * shared by generate(String, GenListener), which passes the
     * core default cap, and generateRaw, which passes the
     * caller's cap for this step.
     */
    private void generate(final String userText, final int maxTokens,
                          final GenListener l) {
        if (!isReady()) {
            Core.nativeDiag("local provider generate refused: model not loaded");
            if (l != null) l.onDone(false);
            return;
        }
        final LlamaBridge b = bridge;
        final String system = pendingSystem;
        pendingSystem = "";
        new Thread(() -> {
            boolean ok = false;
            try {
                b.nativeSetSystemPrompt(system);
                b.setTokenListener(piece -> {
                    if (l != null) l.onPiece(piece);
                });
                ok = b.nativeGenerate(
                    userText.getBytes(StandardCharsets.UTF_8),
                    maxTokens);
            } catch (Throwable t) {
                Core.nativeDiag("local provider generate ERROR: " + t);
                ok = false;
            }
            if (l != null) l.onDone(ok);
        }).start();
    }

    /**
     * Reduces a messages JSON array to the content of its last
     * "user" row. On any parse failure the raw string itself is
     * the prompt, so a malformed step still generates from what
     * the caller sent rather than from nothing.
     */
    private static String lastUserText(String messagesJson) {
        if (messagesJson == null) return "";
        try {
            JSONArray rows = new JSONArray(messagesJson);
            String lastUser = "";
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                if ("user".equals(row.optString("role", ""))) {
                    lastUser = row.optString("content", "");
                }
            }
            return lastUser;
        } catch (Exception e) {
            Core.nativeDiag("local provider raw messages parse failed,"
                + " using the raw text");
            return messagesJson;
        }
    }

    @Override
    public void release() {
        ready = false;
        if (bridge != null) {
            try { bridge.nativeFree(); } catch (Throwable ignored) {}
            bridge = null;
        }
    }

    /** The model file this provider serves, for path building. */
    public static String modelPathFor(java.io.File filesDir, ModelEntry e) {
        return new File(filesDir, e.fileName).getAbsolutePath();
    }
}

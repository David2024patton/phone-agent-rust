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
    /** Fallback context when the core hands back no record
     *  for this entry (a user model the catalog does not
     *  carry): the value every load used before U5. */
    public static final int CTX_TOKENS = 4096;
    /** Fallback thread count on the same no-record path. */
    public static final int LOAD_THREADS = 4;
    public static final String PROVIDER_ID = "local";

    /**
     * This model's saved local limits (U5), read from the
     * core at load time: the context and thread counts the
     * load below uses, and the reply cap every generate
     * applies. Zero means no record was read, and the load
     * and generate paths fall back to the constants above
     * and the core's global token cap, exactly as builds
     * before this release behaved.
     */
    private volatile int limitsContext = 0;
    private volatile int limitsThreads = 0;
    private volatile int limitsOutput = 0;

    /** Reads this entry's limits record from the core. */
    private void readLimits() {
        limitsContext = 0;
        limitsThreads = 0;
        limitsOutput = 0;
        if (entry == null) return;
        try {
            int cores = Runtime.getRuntime().availableProcessors();
            String json = Core.nativeLocalLimitsJson(entry.id, cores, 0);
            if (json == null || json.trim().isEmpty()) return;
            JSONObject o = new JSONObject(json.trim());
            if (o.has("error")) return;
            limitsContext = o.optInt("context", 0);
            limitsThreads = o.optInt("threads", 0);
            limitsOutput = o.optInt("output", 0);
            Core.nativeDiag("local provider limits for " + entry.id
                + ": context=" + limitsContext
                + " threads=" + limitsThreads
                + " output=" + limitsOutput);
        } catch (Throwable t) {
            Core.nativeDiag("local provider limits read failed: " + t);
        }
    }

    private int loadContext() {
        return limitsContext > 0 ? limitsContext : CTX_TOKENS;
    }

    private int loadThreads() {
        return limitsThreads > 0 ? limitsThreads : LOAD_THREADS;
    }

    /** The token cap for one generate: the global cap, or
     *  this model's saved reply length when it is smaller. */
    private int cappedTokens(int requested) {
        if (limitsOutput > 0 && requested > limitsOutput) {
            return limitsOutput;
        }
        return requested;
    }

    private final ModelEntry entry;
    private final String modelPath;
    private final String diagPath;
    private LlamaBridge bridge;
    private volatile boolean ready = false;

    /**
     * What the loaded session can actually take in, read once
     * from the bridge after a multimodal load. Both flags stay
     * false after a plain text load: a text-only session claims
     * no senses, whatever the entry's row says.
     */
    public static final class MediaSupport {
        public final boolean vision;
        public final boolean audio;
        public final int audioSampleRate;

        MediaSupport(boolean vision, boolean audio, int audioSampleRate) {
            this.vision = vision;
            this.audio = audio;
            this.audioSampleRate = audioSampleRate;
        }
    }

    private volatile MediaSupport mediaSupport =
        new MediaSupport(false, false, 0);
    /** True when the current session was loaded as a pair. */
    private volatile boolean multimodalLoaded = false;
    /** Media tokens the last media turn consumed, snapshotted
     *  from the bridge when the turn finished (0 on text turns). */
    private volatile int lastMediaTokens = 0;

    /** The plain-words code and message of the last failed
     *  generate, in the same shape RemoteProvider keeps, so
     *  ChatEngine.lastFailureMessage can serve a local failure
     *  exactly like a remote one. Set at every failure settle
     *  in this class and cleared when a generate starts. */
    private volatile String lastErrorCode = "";
    private volatile String lastErrorMessage = "";

    /** The plain-words code of the last failure, or "". */
    public String lastErrorCode() {
        return lastErrorCode;
    }

    /** The plain-words message of the last failure, or "". */
    public String lastErrorMessage() {
        return lastErrorMessage;
    }

    /** Records one failure: the code, the plain-words cause,
     *  and the same cause on the diag channel at the same
     *  moment, so the thread text and the diag line agree. */
    private void recordFailure(String code, String cause) {
        lastErrorCode = code == null ? "" : code;
        lastErrorMessage = cause == null ? "" : cause;
        Core.nativeDiag("local provider: "
            + FailureText.diagLine(lastErrorMessage));
    }

    /** The native engine's last step note, read from the step
     *  mirror file the bridge writes (the diag path this
     *  provider was built with), or "" when it cannot be read. */
    private String lastNativeStep() {
        try {
            java.nio.file.Path path =
                java.nio.file.Paths.get(diagPath);
            byte[] bytes = java.nio.file.Files.readAllBytes(path);
            String text = new String(bytes,
                StandardCharsets.UTF_8).trim();
            int nl = text.lastIndexOf('\n');
            return nl >= 0 ? text.substring(nl + 1).trim() : text;
        } catch (Throwable t) {
            return "";
        }
    }

    /** Settles a native generate that returned false: the
     *  cause is the engine's own last step note. */
    private void recordNativeFailure() {
        recordFailure("local_engine",
            FailureText.localEngine(lastNativeStep()));
    }

    private void clearFailure() {
        lastErrorCode = "";
        lastErrorMessage = "";
    }

    /** The senses the loaded session reports. */
    public MediaSupport mediaSupport() {
        return mediaSupport;
    }

    public boolean multimodalLoaded() {
        return multimodalLoaded;
    }

    public int lastMediaTokens() {
        return lastMediaTokens;
    }

    /**
     * The system prompt carried by the most recent list-based
     * generate (the open thread's stored prompt, a Pal's
     * prompt in Phase 4). The single-message generate consumes
     * it, so it applies to exactly one turn and never leaks
     * into another thread's turn.
     */
    private String pendingSystem = "";

    /**
     * The current chat's effective NG10 stored thinking level
     * word, synced by ChatEngine exactly as it syncs the
     * remote provider's copy. Resolved against this entry's
     * local TOGGLE spec at generate time (localThinkingMode),
     * never stored clamped.
     */
    public volatile String thinkingStoredLevel = "";

    /** The chat's effective chosen custom levels (NG10 R5)
     *  as one JSON object ({key: name}), synced by
     *  ChatEngine beside thinkingStoredLevel, exactly as
     *  it syncs the remote provider's copy. */
    public volatile String thinkingCustomLevelsJson = "{}";

    /**
     * The bridge thinking instruction for the next turn
     * (NG10 R3b): the synced stored level resolved through
     * the same core seam the picker uses, mapped to 1 (on),
     * 0 (off), or -1 (no instruction: no stored level, or
     * the core cannot be reached, in which case the turn
     * renders exactly as it always has). The resolve call's
     * Context parameter is unused by the core seam, so null
     * is passed; the entry itself carries the facts.
     */
    private int localThinkingMode() {
        String stored = thinkingStoredLevel;
        if (stored == null || stored.isEmpty() || entry == null) {
            return -1;
        }
        JSONObject resolved = ThinkingSupport.resolve(
            null, "", entry.id, "chat", stored, entry, 0, true,
            entry.providerId, thinkingCustomLevelsJson);
        if (resolved == null) return -1;
        String level = resolved.optString("level", "");
        if (level.isEmpty()) return -1;
        return "off".equals(level) ? 0 : 1;
    }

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
                readLimits();
                if (bridge != null) {
                    try { bridge.nativeFree(); } catch (Throwable ignored) {}
                    bridge = null;
                    ready = false;
                }
                bridge = new LlamaBridge();
                bridge.nativeSetDiagPath(diagPath);
                mediaSupport = new MediaSupport(false, false, 0);
                multimodalLoaded = false;
                // A paired entry loads as a pair only when its
                // companion file is present complete next to the
                // model file. A missing or partial companion is
                // not an error: the model loads text only, and
                // its row says the senses are missing until the
                // companion arrives.
                String companionPath = companionPathIfComplete();
                if (companionPath != null) {
                    ok = bridge.nativeLoadMultimodal(modelPath,
                        companionPath, loadContext(), loadThreads());
                    if (ok) {
                        multimodalLoaded = true;
                        mediaSupport = readMediaSupport(bridge);
                        Core.nativeDiag("local provider loaded as a pair:"
                            + " vision=" + mediaSupport.vision
                            + " audio=" + mediaSupport.audio
                            + " audioSampleRate="
                            + mediaSupport.audioSampleRate);
                    } else {
                        Core.nativeDiag("local provider pair load failed,"
                            + " falling back to text only");
                        ok = bridge.nativeLoad(modelPath, loadContext(),
                            loadThreads());
                    }
                } else {
                    if (entry != null && entry.hasCompanion()) {
                        Core.nativeDiag("local provider: companion "
                            + entry.companionFileName + " missing or"
                            + " incomplete, loading text only; the"
                            + " senses are missing until it arrives");
                    }
                    ok = bridge.nativeLoad(modelPath, loadContext(),
                        loadThreads());
                }
            } catch (Throwable t) {
                Core.nativeDiag("local provider load ERROR: " + t);
                ok = false;
            }
            ready = ok;
            if (cb != null) cb.onLoaded(ok);
        }).start();
    }

    /**
     * The companion file's absolute path when the entry names
     * one and the file sits complete beside the model file,
     * else null. Completeness is the catalog rule: the file's
     * length equals the entry's companion byte count exactly.
     */
    private String companionPathIfComplete() {
        if (entry == null || !entry.hasCompanion()) return null;
        File dir = new File(modelPath).getParentFile();
        if (dir == null) return null;
        File comp = new File(dir, entry.companionFileName);
        if (!comp.exists() || comp.length() != entry.companionBytes) {
            return null;
        }
        return comp.getAbsolutePath();
    }

    /** Reads the bridge's media support JSON once after a pair load. */
    private static MediaSupport readMediaSupport(LlamaBridge b) {
        try {
            String json = b.nativeMediaSupportJson();
            if (json != null && !json.trim().isEmpty()) {
                JSONObject o = new JSONObject(json.trim());
                return new MediaSupport(
                    o.optBoolean("vision", false),
                    o.optBoolean("audio", false),
                    o.optInt("audioSampleRate", 0));
            }
        } catch (Throwable t) {
            Core.nativeDiag("local provider media support read failed: "
                + t);
        }
        return new MediaSupport(false, false, 0);
    }

    /**
     * List-based generate: the local session takes one
     * system text and one prompt per turn, so the history
     * is packed into exactly those two by the core's plain
     * compaction packer (U9): every system entry is joined
     * into the system text, and the non-system messages
     * become the prompt, the single user message alone or
     * a role-labeled transcript capped by the named
     * setting with any cap drop counted and marked, never
     * silent. Before U9 this path silently dropped
     * everything but the last user message and the last
     * system entry. Any failure of the packer falls back
     * to that previous reduction, with a diagnostic, so a
     * packer problem can never lose a turn.
     */
    @Override
    public void generate(final java.util.List<String[]> messages,
                         final GenListener l) {
        try {
            String json = Core.nativePlainLocalPrompt(
                historyJson(messages));
            JSONObject packed = new JSONObject(json);
            pendingSystem = packed.optString("system", "");
            generate(packed.optString("prompt", ""), l);
            return;
        } catch (Throwable t) {
            Core.nativeDiag("local provider history pack failed, "
                + "using the last user message: "
                + t.getClass().getSimpleName());
        }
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

    /** One history as the core's message JSON: an array of
     *  {"role","content"} objects, the shape the plain
     *  compaction packer reads. */
    private static String historyJson(
            final java.util.List<String[]> messages) throws Exception {
        JSONArray rows = new JSONArray();
        if (messages != null) {
            for (String[] m : messages) {
                if (m == null || m.length < 2) continue;
                JSONObject row = new JSONObject();
                row.put("role", m[0] == null ? "" : m[0]);
                row.put("content", m[1] == null ? "" : m[1]);
                rows.put(row);
            }
        }
        return rows.toString();
    }

    @Override
    public void generate(final String userText, final GenListener l) {
        generate(userText, cappedTokens(Core.nativeMaxTokens()), l);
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
        // The system entries ride the same pendingSystem
        // path as a list-based generate (U9): a step whose
        // messages carry a system instruction (a compaction
        // summary call is the plain path's case) must not
        // silently lose it the way the old last-user-only
        // reduction did.
        pendingSystem = systemText(messagesJson);
        generate(lastUserText(messagesJson), maxTokens, l);
    }

    /**
     * Reduces a messages JSON array to its system entries'
     * contents joined, in order. On any parse failure the
     * system reads as empty, exactly as a messages array
     * with no system row does.
     */
    private static String systemText(String messagesJson) {
        if (messagesJson == null) return "";
        try {
            JSONArray rows = new JSONArray(messagesJson);
            StringBuilder system = new StringBuilder();
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                if ("system".equals(row.optString("role", ""))) {
                    String text = row.optString("content", "");
                    if (text.isEmpty()) continue;
                    if (system.length() > 0) system.append("\n\n");
                    system.append(text);
                }
            }
            return system.toString();
        } catch (Exception e) {
            Core.nativeDiag("local provider raw system parse failed,"
                + " using no system text");
            return "";
        }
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
            recordFailure("local_not_loaded",
                "The on-device model is not loaded, so it could "
                + "not answer.");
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
            clearFailure();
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
                b.nativeSetLocalThinking(localThinkingMode());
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
                recordFailure("local_error",
                    FailureText.appFailure(
                        "The on-device tools generate", t));
                ok = false;
            }
            if (!ok) {
                noteCancelledIfAny();
                if (lastErrorMessage.isEmpty()) {
                    recordNativeFailure();
                }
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
                recordFailure("local_tool_call",
                    "The on-device model produced a tool call that "
                    + "could not be read: " + err);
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
    private void generate(final String userText, int maxTokens,
                          final GenListener l) {
        final int cap = cappedTokens(maxTokens);
        if (!isReady()) {
            Core.nativeDiag("local provider generate refused: model not loaded");
            recordFailure("local_not_loaded",
                "The on-device model is not loaded, so it could "
                + "not answer.");
            if (l != null) l.onDone(false);
            return;
        }
        final LlamaBridge b = bridge;
        final String system = pendingSystem;
        pendingSystem = "";
        new Thread(() -> {
            boolean ok = false;
            clearFailure();
            try {
                b.nativeSetSystemPrompt(system);
                b.nativeSetLocalThinking(localThinkingMode());
                b.setTokenListener(piece -> {
                    if (l != null) l.onPiece(piece);
                });
                ok = b.nativeGenerate(
                    userText.getBytes(StandardCharsets.UTF_8),
                    cap);
            } catch (Throwable t) {
                Core.nativeDiag("local provider generate ERROR: " + t);
                recordFailure("local_error",
                    FailureText.appFailure(
                        "The on-device generate", t));
                ok = false;
            }
            if (!ok) {
                noteCancelledIfAny();
                if (lastErrorMessage.isEmpty()) {
                    recordNativeFailure();
                }
            }
            if (l != null) l.onDone(ok);
        }).start();
    }

    /**
     * One media turn: the user text plus the attachments named
     * by mediaJson ([{"kind","path"}], the shape MediaItems
     * builds; an empty array is a plain text turn through the
     * media path). Mirrors generate(String, GenListener),
     * including the pendingSystem semantics: the system prompt
     * a list-based call lifted out applies to exactly this turn.
     * When the turn finishes, the bridge's media token count is
     * snapshotted into lastMediaTokens.
     */
    public void generateMedia(final String userText,
                              final String mediaJson,
                              final GenListener l) {
        if (!isReady()) {
            Core.nativeDiag("local provider media generate refused:"
                + " model not loaded");
            recordFailure("local_not_loaded",
                "The on-device model is not loaded, so it could "
                + "not answer.");
            if (l != null) l.onDone(false);
            return;
        }
        final LlamaBridge b = bridge;
        final String system = pendingSystem;
        pendingSystem = "";
        final String media = mediaJson == null ? "[]" : mediaJson;
        new Thread(() -> {
            boolean ok = false;
            clearFailure();
            try {
                b.nativeSetSystemPrompt(system);
                b.nativeSetLocalThinking(localThinkingMode());
                b.setTokenListener(piece -> {
                    if (l != null) l.onPiece(piece);
                });
                ok = b.nativeGenerateMedia(
                    userText.getBytes(StandardCharsets.UTF_8),
                    cappedTokens(Core.nativeMaxTokens()), media);
                lastMediaTokens = b.nativeLastMediaTokens();
            } catch (Throwable t) {
                Core.nativeDiag("local provider media generate ERROR: " + t);
                recordFailure("local_error",
                    FailureText.appFailure(
                        "The on-device media generate", t));
                ok = false;
            }
            if (!ok) {
                noteCancelledIfAny();
                if (lastErrorMessage.isEmpty()) {
                    recordNativeFailure();
                }
            }
            if (l != null) l.onDone(ok);
        }).start();
    }

    /**
     * List-based media generate: like generate(List, ...), the
     * history reduces to its last user message and a "system"
     * entry is lifted into pendingSystem for the media turn.
     */
    public void generateMedia(final java.util.List<String[]> messages,
                              final String mediaJson,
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
        generateMedia(lastUser, mediaJson, l);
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

    /**
     * Cuts the running generate mid step (KG17), the local
     * half of ChatEngine.cancelStep. The bridge cancel sets
     * the session's cancel token in the core; the generate
     * loop checks it once per token and ends the generate
     * as cancelled, so the step's listener settles with
     * onDone(false) and the run record settles stopped.
     * Safe to call when nothing is generating: the core
     * logs a plain no-op line when no model is loaded.
     */
    public void cancel() {
        LlamaBridge b = bridge;
        if (b == null) return;
        try {
            b.nativeCancelGenerate();
            Core.nativeDiag("local provider cancel requested");
            Core.nativePulse("generate_cancel_requested");
        } catch (Throwable t) {
            Core.nativeDiag("local provider cancel ERROR: " + t);
        }
    }


    /** Records a cancelled generate in the diagnostics and
     *  telemetry when the bridge says the last generate
     *  ended on a cancel (KG17). Event names only, never
     *  content, like every pulse in the app. */
    private void noteCancelledIfAny() {
        if (!lastGenerateCancelled()) return;
        Core.nativeDiag("local generate cancelled mid step");
        Core.nativePulse("generate_cancelled");
    }

    /** Whether the last generate on this provider ended
     *  on a cancel (KG17). */
    public boolean lastGenerateCancelled() {
        LlamaBridge b = bridge;
        if (b == null) return false;
        try {
            return b.nativeLastGenerateCancelled();
        } catch (Throwable t) {
            return false;
        }
    }

    @Override
    public void release() {
        ready = false;
        mediaSupport = new MediaSupport(false, false, 0);
        multimodalLoaded = false;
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

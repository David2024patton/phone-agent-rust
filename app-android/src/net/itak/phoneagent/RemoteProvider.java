package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * A provider that serves one model from a remote HTTP API: the
 * base URL and record come from ProviderStore, the API key
 * comes from KeyVault at call time and is never stored in a
 * field, never logged, and never included in a diagnostic line
 * without passing through the core redactor first. The record
 * carries the request wire it speaks (NG10 R3): the chat wire
 * by default, or the Anthropic, responses, or Gemini wire for
 * a typed record, with the body build, the URL, the key
 * header, and the stream parser all following the record.
 * Request building, stream decoding, and error classification
 * all live in the Rust core; this class only moves strings
 * and bytes across that seam and over the wire. All network
 * work runs on a worker thread owned here, so callbacks may
 * arrive off the UI thread.
 */
public class RemoteProvider implements Provider {

    /** Cap on an error body read for classification, in bytes. */
    private static final int ERROR_BODY_CAP = 8192;
    /** Cap on a /models body read for the reported-facts
     *  cache, in bytes. */
    private static final int MODELS_BODY_CAP = 1048576;
    /** Stream read buffer, in bytes. */
    private static final int CHUNK_BYTES = 8192;
    /** Cap on a Harness wire probe reply read, in bytes. */
    private static final int PROBE_BODY_CAP = 65536;
    /** The stored key literal that means no key on the Harness
     *  Zen road: it counts as empty and is never sent. */
    private static final String KEYLESS_KEY = "harness-keyless";
    /** Title sent on anonymous Harness Zen requests. */
    private static final String ANON_TITLE = "Alpha83";
    /** One stable session id for the whole process, sent as the
     *  x-opencode-session header on every Harness Zen request. */
    private static final String SESSION_ID =
        UUID.randomUUID().toString();

    private final Context appCtx;
    private final ProviderStore.Record rec;
    private final String modelId;

    private volatile boolean ready = false;
    /** The connection a generate is currently reading, so a
     *  cancel can cut it. Set inside generate before the response
     *  is read and cleared when that generate ends. */
    private volatile HttpURLConnection inFlight = null;
    /** Set by cancel(); a generate that fails with this set
     *  reports the plain code "cancelled". */
    private volatile boolean cancelled = false;
    /** Whether the current request is really reasoning, as
     *  resolved by resolveThinking: the KG18 stall guard's
     *  first-output window reads it in streamReply. */
    private volatile boolean streamThinkingActive = false;
    private volatile String lastErrorCode = "";
    private volatile String lastErrorMessage = "";
    /** NG14: HTTP status of the last step failure, or -1
     *  when no status was reported (transport failure). */
    private volatile int lastErrorStatus = -1;
    /** NG14: the last failure's Retry-After in seconds,
     *  or -1 when the door did not ask for a wait. */
    private volatile long lastRetryAfterSeconds = -1;
    /** NG14: the last failure's own retryable flag, or
     *  null when it took no position. Some(false) is the
     *  free-quota veto. */
    private volatile Boolean lastRetryable = null;
    private volatile boolean lastThought = false;
    private volatile String lastUsageJson = "";

    /**
     * The chat's effective NG10 stored thinking level word,
     * set by the engine before every turn and run (the Pal
     * seed, the thread's pick, or the global pick, resolved
     * by ThinkingSupport). Each request resolves it through
     * the core against the attempt's own door, model, and
     * wire, and the resolved native patch is merged into the
     * body in Rust at build time. Empty means no stored
     * pick: the core resolves its thinking_default_level
     * setting. The stored word is never rewritten here.
     */
    public volatile String thinkingStoredLevel = "";

    /** The chat's effective chosen custom levels (NG10 R5)
     *  as one JSON object ({key: name}), synced from the
     *  engine beside thinkingStoredLevel. The core reads
     *  the entry for this record's key at resolve time. */
    public volatile String thinkingCustomLevelsJson = "{}";

    /** The current model entry as the engine knows it, set
     *  alongside thinkingStoredLevel: its door-reported
     *  reasoning facts feed the resolve as the live entry.
     *  Null when the engine holds no entry for this provider
     *  (router attempts), where the resolve runs on the
     *  catalog and this provider's own /models cache. */
    public volatile ModelEntry thinkingEntry;

    /** Door-reported reasoning facts from this provider's
     *  own /models answer at load time, by model id: each
     *  value is one row of the core's reported-models JSON,
     *  in the same shape the resolve reads as a live entry. */
    private final java.util.Map<String, String> reportedCache =
        new java.util.HashMap<>();

    /** The tool calls the last generate's stream assembled, as
     *  a JSON array string of {"id","name","arguments"} rows,
     *  or "" when that generate carried none. Set inside
     *  streamReply before the generate's onDone fires. */
    public volatile String lastToolCallsJson = "";

    /** Token counts from the last successful generate, or -1
     *  when the service reported no usage for that turn. */
    public volatile long lastPromptTokens = -1;
    public volatile long lastCompletionTokens = -1;
    public volatile long lastTotalTokens = -1;

    /** The usage splits from the last successful generate
     *  (0.36.144), each -1 when the door did not report it:
     *  cache-read and cache-write tokens inside the prompt
     *  count, reasoning tokens inside the completion count,
     *  and the counted bytes of reasoning text (the basis
     *  for an honest estimate when no reasoning split was
     *  reported). */
    public volatile long lastCachedTokens = -1;
    public volatile long lastCacheWriteTokens = -1;
    public volatile long lastReasoningTokens = -1;
    public volatile long lastReasoningBytes = -1;

    public RemoteProvider(Context ctx, ProviderStore.Record rec,
                          String modelId) {
        this.appCtx = ctx != null ? ctx.getApplicationContext() : null;
        this.rec = rec;
        String wanted = modelId == null ? "" : modelId;
        if (appCtx != null && HarnessStore.isHarness(rec)) {
            String sanitized = HarnessStore.sanitize(
                appCtx, rec, wanted);
            if (!wanted.equals(sanitized)) {
                try {
                    Core.nativeDiag("harness: saved model " + wanted
                        + " is not available, using " + sanitized);
                } catch (Throwable ignored) {}
            }
            wanted = sanitized;
        }
        this.modelId = wanted;
    }

    @Override
    public String id() {
        return "remote:" + (rec != null ? rec.id : "");
    }

    @Override
    public String title() {
        return modelId;
    }

    @Override
    public boolean isReady() {
        return ready;
    }

    /** The plain-words code of the last failure, or "". */
    public String lastErrorCode() {
        return lastErrorCode;
    }

    /** The plain-words message of the last failure, or "". */
    public String lastErrorMessage() {
        return lastErrorMessage;
    }

    /** NG14: the last failure's HTTP status, or -1. */
    public int lastErrorStatus() {
        return lastErrorStatus;
    }

    /** NG14: the last failure's Retry-After seconds, or -1. */
    public long lastRetryAfterSeconds() {
        return lastRetryAfterSeconds;
    }

    /** NG14: the last failure's retryable flag, or null. */
    public Boolean lastRetryable() {
        return lastRetryable;
    }

    /** True when the last successful reply carried hidden
     *  thinking, as reported by the core stream decoder. */
    public boolean lastThought() {
        return lastThought;
    }

    /** The raw usage JSON of the last successful generate, or "". */
    public String lastUsageJson() {
        return lastUsageJson;
    }

    /** The model id this provider serves. */
    public String modelId() {
        return modelId;
    }

    /** The catalog provider key for this provider's record:
     *  its preset id when it has one, else its record id. */
    public String providerKey() {
        return rec == null ? "" : CatalogRows.providerKey(rec);
    }

    /** The wire token of a provider record (NG10 R3): the
     *  record's stored pin name read through the core's wire
     *  vocabulary. "chat" for an untyped record, a record
     *  stored before wire typing, or any core failure. */
    static String wireToken(ProviderStore.Record record) {
        if (record == null) return "chat";
        try {
            String token = Core.nativeHarnessWireToken(
                record.wirePin());
            return token == null || token.isEmpty() ? "chat" : token;
        } catch (Throwable t) {
            return "chat";
        }
    }

    /** This provider's wire token. */
    private String wireToken() {
        return wireToken(rec);
    }

    /** The /models path for one wire: the Anthropic wire
     *  versions its own path under the base; every other
     *  wire lists at "models". */
    static String modelsPath(String token) {
        return "anthropic".equals(token) ? "v1/models" : "models";
    }

    /** The generate URL for one wire on this record's base:
     *  the chat and responses wires hang their path off the
     *  base, the Anthropic wire carries its own version
     *  segment, and the Gemini wire names the model in the
     *  path, the way its provider builds the URL. */
    private String wireUrl(String token) {
        if ("anthropic".equals(token)) {
            return joinUrl(rec.baseUrl, "v1/messages");
        }
        if ("responses".equals(token)) {
            return joinUrl(rec.baseUrl, "responses");
        }
        if ("gemini".equals(token)) {
            return joinUrl(rec.baseUrl, "models/" + modelId
                + ":streamGenerateContent?alt=sse");
        }
        return joinUrl(rec.baseUrl, "chat/completions");
    }

    /** Opens a connection to a full URL with the wire's own
     *  key header: the Anthropic wire takes x-api-key plus
     *  its version header, the Gemini wire takes
     *  x-goog-api-key, and the chat and responses wires take
     *  the bearer header the plain road has always sent.
     *  A null or empty key sends no key header on any wire. */
    HttpURLConnection openForWire(String token, String url,
                                  String key)
            throws IOException {
        HttpURLConnection conn =
            ProviderNetwork.open(appCtx, rec, url);
        boolean hasKey = key != null && !key.isEmpty();
        if ("anthropic".equals(token)) {
            if (hasKey) conn.setRequestProperty("x-api-key", key);
            conn.setRequestProperty("anthropic-version",
                "2023-06-01");
        } else if ("gemini".equals(token)) {
            if (hasKey) {
                conn.setRequestProperty("x-goog-api-key", key);
            }
        } else if (hasKey) {
            conn.setRequestProperty("Authorization", "Bearer " + key);
        }
        return conn;
    }

    /** Caches the door-reported reasoning rows of one
     *  /models body, by model id, for later resolves. A body
     *  with no reported facts leaves the cache as it stands.
     *  A Gemini record's body parses in the Gemini shape
     *  (the core's reported-models parser has carried it
     *  since R1; R3 is its first caller with the flag set). */
    private void cacheReported(String modelsBody) {
        if (modelsBody == null || modelsBody.isEmpty()) return;
        try {
            String parsed = Core.nativeProviderReportedModelsJson(
                modelsBody, "gemini".equals(wireToken()));
            if (parsed == null || parsed.trim().isEmpty()) return;
            JSONArray rows = new JSONArray(parsed.trim());
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                String id = row.optString("id", "");
                if (!id.isEmpty()) reportedCache.put(id, row.toString());
            }
        } catch (Exception e) {
            Core.nativeDiag("remote load: reported reasoning "
                + "facts not cached: " + e);
        }
    }

    /**
     * The live-entry JSON for this provider's model: the
     * engine's current entry when it names this model, else
     * this provider's /models cache row, else the stored
     * custom-model tri-state for the model, else "" (no live
     * facts: the resolve runs on the catalog alone).
     */
    private String liveJson() {
        ModelEntry entry = thinkingEntry;
        if (entry != null && modelId.equals(entry.remoteModelId)) {
            String json = ThinkingSupport.liveJson(entry);
            if (!json.isEmpty()) return json;
        }
        String cached = reportedCache.get(modelId);
        if (cached != null) return cached;
        if (appCtx != null && rec != null) {
            try {
                for (ProviderStore.CustomModel m
                        : ProviderStore.customModels(appCtx, rec.id)) {
                    if (m != null && modelId.equals(m.id)
                            && m.reasoning != null) {
                        return new JSONObject()
                            .put("reasoning", m.reasoning)
                            .toString();
                    }
                }
            } catch (Exception ignored) {}
        }
        return "";
    }

    /**
     * Resolves this chat's stored thinking level for one
     * attempt (door, model, wire) through the core, and logs
     * the resolved detail line, the per-request thinking
     * record the picker also shows. Null when the core
     * cannot be reached: the caller then sends no patch and
     * its own cap, as before NG10.
     */
    private JSONObject resolveThinking(String baseUrl,
                                       String wireToken,
                                       int maxTokens) {
        try {
            String json = Core.nativeProviderThinkingJson(
                baseUrl == null ? "" : baseUrl, modelId,
                wireToken == null ? "chat" : wireToken,
                thinkingStoredLevel == null
                    ? "" : thinkingStoredLevel,
                liveJson(), maxTokens, false,
                rec == null || rec.id == null ? "" : rec.id,
                thinkingCustomLevelsJson == null
                    ? "" : thinkingCustomLevelsJson);
            if (json == null || json.isEmpty()) return null;
            JSONObject resolved = new JSONObject(json);
            // The KG18 stall guard's first-output window
            // follows the thinking level actually sent, so
            // the resolution records whether this request
            // is really reasoning; streamReply reads it.
            streamThinkingActive = resolved.optBoolean("active", false);
            Core.nativeDiag("thinking: "
                + resolved.optString("detail", "")
                + " [" + modelId + "]");
            return resolved;
        } catch (Throwable t) {
            Core.nativeDiag("thinking: resolve failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /**
     * True when the resolution refuses the send on a
     * request-time mapping error (NG10 R5): the error is
     * stored on the provider in the usual shape and the
     * caller settles the listener with false. A custom
     * mapping that does not validate or evaluate never
     * falls back silently, exactly as the original fails
     * the send with the mapping text.
     */
    private boolean mappingRefused(JSONObject resolved) {
        String error = ThinkingSupport.errorText(resolved);
        if (error.isEmpty()) return false;
        lastErrorCode = "reasoning_mapping";
        lastErrorMessage = error;
        Core.nativeDiag("remote generate failed: reasoning_mapping: "
            + error);
        Core.nativePulse("provider_request_error");
        return true;
    }

    @Override
    public void load(final LoadCallback cb) {
        new Thread(() -> {
            boolean ok = false;
            String key = null;
            try {
                if (rec == null || appCtx == null) {
                    lastErrorCode = "no_provider";
                    lastErrorMessage =
                        "The provider record is missing.";
                    Core.nativeDiag("remote load failed: no_provider");
                } else {
                    key = keyForRecord();
                    String token = wireToken();
                    HttpURLConnection conn = openForWire(token,
                        joinUrl(rec.baseUrl, modelsPath(token)), key);
                    conn.setRequestMethod("GET");
                    conn.setConnectTimeout(ProviderPresets.configInt(
                        ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
                    conn.setReadTimeout(ProviderPresets.configInt(
                        ProviderPresets.CONFIG_READ_TIMEOUT_MS, 30000));
                    int status = conn.getResponseCode();
                    if (status >= 200 && status < 300) {
                        // The /models body also carries the
                        // door-reported NG10 reasoning facts;
                        // cache its rows for the resolve.
                        String modelsBody = readUpTo(
                            conn.getInputStream(), MODELS_BODY_CAP);
                        cacheReported(modelsBody);
                        lastErrorCode = "";
                        lastErrorMessage = "";
                        ok = true;
                    } else {
                        String body = readUpTo(conn.getErrorStream(),
                            ERROR_BODY_CAP);
                        storeClassify(status, body);
                        Core.nativeDiag("remote load failed: "
                            + lastErrorCode);
                    }
                    conn.disconnect();
                }
            } catch (IOException e) {
                storeUnreachable(e);
                diagRedacted("remote load failed: unreachable: "
                    + lastErrorMessage, key);
            } catch (Throwable t) {
                lastErrorCode = "load_failed";
                lastErrorMessage = FailureText.appFailure(
                    "The provider load", t);
                diagRedacted("remote load failed: load_failed", key);
            }
            ready = ok;
            if (cb != null) cb.onLoaded(ok);
        }).start();
    }

    @Override
    public void generate(final String userText, final GenListener l) {
        List<String[]> messages = new ArrayList<String[]>();
        messages.add(new String[]{"user", userText == null ? "" : userText});
        generate(messages, l);
    }

    /**
     * Stops the in-flight generate, if any: sets the cancelled
     * flag and disconnects the connection it is reading, so the
     * blocked read fails and the generate settles as cancelled.
     */
    public void cancel() {
        cancelled = true;
        Core.nativePulse("generate_cancel_requested");
        HttpURLConnection conn = inFlight;
        if (conn != null) {
            try { conn.disconnect(); } catch (Throwable ignored) {}
        }
    }

    @Override
    public void generate(final List<String[]> messages,
                         final GenListener l) {
        generate(messagesJson(messages), Core.nativeMaxTokens(), null, l);
    }

    /**
     * Generates one model step from a messages JSON array given
     * verbatim, instead of a {role, content} list built here.
     * The JSON goes through the same core request builder as
     * generate(List), so rows carrying tool plumbing (assistant
     * rows with "tool_calls", tool rows with "tool_call_id")
     * pass through untouched, and maxTokens replaces the core
     * default cap for this call only. Streaming, error
     * classification, cancel(), and the lastError, lastThought,
     * lastUsage, and lastToolCallsJson bookkeeping are exactly
     * generate(List)'s, because both share the private core
     * below.
     */
    public void generateRaw(final String messagesJson,
                            final int maxTokens, final GenListener l) {
        generate(messagesJson == null ? "[]" : messagesJson,
            maxTokens, null, l);
    }

    /**
     * generateRaw with tool definitions: a non-empty toolsJson
     * (a JSON array of tool definitions) is added as the
     * request body's top-level tools array, the same field the
     * core's build_body_with_tools writes. Everything else is
     * generateRaw exactly.
     */
    public void generateRaw(final String messagesJson,
                            final int maxTokens, final String toolsJson,
                            final GenListener l) {
        generate(messagesJson == null ? "[]" : messagesJson,
            maxTokens, toolsJson, l);
    }

    /**
     * The shared posting and streaming core behind generate(List)
     * and generateRaw: builds the request body from a messages
     * JSON array and a token cap, posts it, streams the reply,
     * and settles the listener exactly once.
     */
    private void generate(final String messagesJson,
                          final int maxTokens, final String toolsJson,
                          final GenListener l) {
        new Thread(() -> {
            String key = null;
            boolean done = false;
            cancelled = false;
            lastToolCallsJson = "";
            // The last-generate facts describe THIS generate
            // only (0.36.144): a generate that fails before
            // its stream settles must not leave the previous
            // generate's usage or thought signal standing for
            // the engine's snapshot to pick up as this turn's.
            lastThought = false;
            lastUsageJson = "";
            parseUsage(null);
            try {
                if (rec == null || appCtx == null) {
                    lastErrorCode = "no_provider";
                    lastErrorMessage =
                        "The provider record is missing.";
                    Core.nativeDiag("remote generate failed: no_provider");
                    Core.nativePulse("provider_request_error");
                    done = true;
                    if (l != null) l.onDone(false);
                    return;
                }
                if (HarnessStore.isHarness(rec)) {
                    // The card toggle governs serving (U7): a
                    // built-in provider the user switched off
                    // refuses plainly instead of serving behind
                    // a card that says it is off. The record's
                    // own enabled flag follows the same toggle
                    // (ProvidersActivity syncs it), so either
                    // one being off refuses.
                    if (!ProviderSettings.harnessEnabled(appCtx)
                            || !rec.enabled) {
                        lastErrorCode = "provider_disabled";
                        lastErrorMessage =
                            "The Alpha83 provider is switched off. "
                                + "Turn it on in Providers to use it.";
                        Core.nativeDiag("harness generate failed: "
                            + "provider_disabled");
                        Core.nativePulse("provider_request_error");
                        done = true;
                        if (l != null) l.onDone(false);
                        return;
                    }
                    generateHarness(messagesJson, maxTokens,
                        toolsJson, l);
                    return;
                }
                // Key pool (KG8): the enabled keys of this
                // provider's pool in attempt order for this
                // request, from KeyPoolStore (the core cursor
                // picks the start). An empty pool falls back
                // to the legacy single key, which may itself
                // be absent on a keyless door. A pool holding
                // keys with none enabled fails plainly, as the
                // original does, before any request is sent.
                List<String> attempts =
                    KeyPoolStore.orderedValues(appCtx, rec.id);
                if (attempts.isEmpty()) {
                    if (KeyPoolStore.hasKeysNoneEnabled(appCtx,
                            rec.id)) {
                        lastErrorCode = "no_key_enabled";
                        lastErrorMessage = "Enable an API key in "
                            + "provider controls before using "
                            + "this connection.";
                        Core.nativeDiag("remote generate failed: "
                            + "no_key_enabled");
                        KeyPoolStore.noteNoneEnabled();
                        Core.nativePulse("provider_request_error");
                        done = true;
                        if (l != null) l.onDone(false);
                        return;
                    }
                    attempts.add(keyForRecord());
                }
                for (int attempt = 0; attempt < attempts.size();
                        attempt++) {
                key = attempts.get(attempt);
                // The record's own wire (NG10 R3): a chat
                // record takes the exact road it has always
                // taken; a typed record builds through the
                // wire seam, posts to its wire's URL with
                // its wire's key header, and streams through
                // its wire's parser.
                String token = wireToken();
                JSONObject resolved = resolveThinking(
                    rec.baseUrl, token, maxTokens);
                if (mappingRefused(resolved)) {
                    done = true;
                    if (l != null) l.onDone(false);
                    return;
                }
                int cap = ThinkingSupport.capTokens(
                    resolved, maxTokens);
                String patch = ThinkingSupport.patchJson(resolved);
                String mappingPatch =
                    ThinkingSupport.mappingPatchJson(resolved);
                String body;
                HttpURLConnection conn;
                if ("chat".equals(token)) {
                    body = Core.nativeProviderBuildRequestJson(
                        messagesJson, modelId, cap, patch,
                        mappingPatch);
                    body = applyTools(body, toolsJson);
                    conn = open("chat/completions", key);
                } else {
                    body = Core.nativeProviderBuildWireRequestJson(
                        messagesJson, modelId, cap,
                        toolsJson == null ? "" : toolsJson, token,
                        patch, mappingPatch);
                    conn = openForWire(token, wireUrl(token), key);
                }
                inFlight = conn;
                conn.setRequestMethod("POST");
                conn.setConnectTimeout(ProviderPresets.configInt(
                    ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
                // No read timeout on a streaming generate:
                // the socket itself carries no clock. The
                // KG18 stall guard in streamReply is the
                // activity watchdog instead: it fires only
                // when no bytes have arrived for the whole
                // named window, never on a slow but living
                // stream, and cancel() still cuts a stream
                // at once. The connect timeout above stays:
                // it only bounds waiting for the door to
                // answer at all. Read timeout 0 means no
                // timeout in HttpURLConnection.
                conn.setReadTimeout(0);
                conn.setRequestProperty("Content-Type",
                    "application/json");
                conn.setDoOutput(true);
                byte[] payload = (body == null ? "" : body)
                    .getBytes(StandardCharsets.UTF_8);
                OutputStream out = conn.getOutputStream();
                out.write(payload);
                out.close();

                int status = conn.getResponseCode();
                if (status >= 200 && status < 300) {
                    if ("chat".equals(token)) {
                        streamReply(conn, l);
                    } else {
                        streamReply(conn, l,
                            Core.nativeProviderStreamNewWire(token));
                    }
                    lastErrorCode = "";
                    lastErrorMessage = "";
                    Core.nativePulse("provider_request_ok");
                    done = true;
                    if (l != null) l.onDone(true);
                } else {
                    String errBody = readUpTo(conn.getErrorStream(),
                        ERROR_BODY_CAP);
                    storeClassify(status, errBody,
                        conn.getHeaderField("Retry-After"));
                    // Key pool (KG8): a refused or spent key
                    // advances to the next key in the pool
                    // while no reply text exists yet (an HTTP
                    // failure arrives before the stream opens),
                    // when the core's rotation decision allows
                    // it and another key remains. The failure
                    // that ends the walk has every pool key
                    // redacted from its message, as the
                    // original redacts, before it is shown or
                    // logged.
                    if (attempt < attempts.size() - 1
                            && KeyPoolStore.canRotate(status,
                                lastErrorCode)) {
                        KeyPoolStore.noteAdvance();
                        Core.nativeDiag("remote generate: key "
                            + "refused or spent ("
                            + lastErrorCode + "), trying the "
                            + "next key in the pool, attempt "
                            + (attempt + 2) + " of "
                            + attempts.size());
                        conn.disconnect();
                        continue;
                    }
                    if (attempts.size() > 1) {
                        KeyPoolStore.noteExhausted();
                    }
                    for (String v : attempts) {
                        if (v != null && !v.isEmpty()) {
                            lastErrorMessage = Core.nativeRedact(
                                lastErrorMessage, v);
                        }
                    }
                    diagRedacted("remote generate failed: "
                        + lastErrorCode + ": " + lastErrorMessage, key);
                    Core.nativePulse("provider_request_error");
                    done = true;
                    if (l != null) l.onDone(false);
                }
                conn.disconnect();
                break;
                }
            } catch (IOException e) {
                if (cancelled) {
                    storeCancelled();
                    Core.nativeDiag("remote generate cancelled");
                } else if (e instanceof StreamStallGuard.StalledException) {
                    storeStall(e.getMessage());
                    diagRedacted("remote generate failed: stream_stalled: "
                        + e.getMessage(), key);
                } else {
                    storeUnreachable(e);
                    diagRedacted("remote generate failed: unreachable: "
                        + lastErrorMessage, key);
                }
                Core.nativePulse("provider_request_error");
                if (!done && l != null) l.onDone(false);
            } catch (Throwable t) {
                if (cancelled) {
                    storeCancelled();
                    Core.nativeDiag("remote generate cancelled");
                } else {
                    lastErrorCode = "request_failed";
                    lastErrorMessage = FailureText.appFailure(
                        "The request", t);
                    diagRedacted("remote generate failed: request_failed: "
                        + lastErrorMessage, key);
                }
                Core.nativePulse("provider_request_error");
                if (!done && l != null) l.onDone(false);
            } finally {
                inFlight = null;
            }
        }).start();
    }

    /**
     * The shell-side chat wire extra: a non-empty tools array
     * added to a body the core built. Shared by the plain road
     * and the pooled Harness road, which speak the same chat
     * wire. (The NG10 thinking fields are not added here any
     * more: the core merges the resolved patch at build time.)
     * A body that does not parse is returned unchanged, with a
     * diagnostic line saying the tools were not carried.
     */
    private String applyTools(String body, String toolsJson) {
        boolean hasTools = toolsJson != null && !toolsJson.isEmpty();
        if (hasTools && body != null && !body.isEmpty()) {
            try {
                JSONObject bodyObj = new JSONObject(body);
                bodyObj.put("tools", new JSONArray(toolsJson));
                return bodyObj.toString();
            } catch (Exception e) {
                Core.nativeDiag("remote generate: request "
                    + "tools not carried, the request body "
                    + "or the tool definitions did not parse");
            }
        }
        return body;
    }

    /**
     * The Harness generate road (NG9), run on the same worker
     * thread as the plain generate that branched here. Pooled
     * models post keyless to their pool door on the chat wire;
     * custom models go through the Zen gate, a wire probe when
     * no pin is stored and probing is on, and the Zen door on
     * the pinned or probed wire. Every field contract of the
     * plain road (lastErrorCode, lastErrorMessage,
     * lastToolCallsJson, lastThought, usage) settles here too,
     * and the listener's onDone fires exactly once.
     */
    private void generateHarness(final String messagesJson,
                                 final int maxTokens,
                                 final String toolsJson,
                                 final GenListener l) {
        boolean done = false;
        String key = null;
        try {
            String route = HarnessStore.route(appCtx, modelId);
            if (!route.isEmpty()) {
                done = generateHarnessPooled(route, messagesJson,
                    maxTokens, toolsJson, l);
                return;
            }
            String gateError = HarnessStore.zenGateError(
                appCtx, rec, modelId);
            if (gateError != null && !gateError.isEmpty()) {
                lastErrorCode = "model_unavailable";
                lastErrorMessage = gateError;
                Core.nativeDiag("harness generate failed: "
                    + gateError);
                Core.nativePulse("provider_request_error");
                if (l != null) l.onDone(false);
                return;
            }
            String effectiveKey = effectiveHarnessKey();
            key = effectiveKey.isEmpty() ? null : effectiveKey;
            String token = HarnessStore.pinToken(appCtx, modelId);
            if ((token == null || token.isEmpty())
                    && ProviderPresets.harnessProbeEnabled()) {
                token = runProbe(modelId, effectiveKey);
            }
            String wire = token == null || token.isEmpty()
                ? "chat" : token;
            String zenJson = Core.nativeHarnessZenUrlJson(wire);
            JSONObject zen = new JSONObject(
                zenJson == null ? "{}" : zenJson);
            String url = joinUrl(zen.optString("base", ""),
                zen.optString("path", ""));
            JSONObject resolved = resolveThinking(
                zen.optString("base", ""), wire, maxTokens);
            if (mappingRefused(resolved)) {
                if (l != null) l.onDone(false);
                return;
            }
            String body = Core.nativeProviderBuildWireRequestJson(
                messagesJson, modelId,
                ThinkingSupport.capTokens(resolved, maxTokens),
                toolsJson == null ? "" : toolsJson, wire,
                ThinkingSupport.patchJson(resolved),
                ThinkingSupport.mappingPatchJson(resolved));
            HttpURLConnection conn = openAbsolute(url);
            inFlight = conn;
            conn.setRequestMethod("POST");
            conn.setConnectTimeout(ProviderPresets.configInt(
                ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
            conn.setReadTimeout(0);
            conn.setRequestProperty("Content-Type",
                "application/json");
            applyZenHeaders(conn, effectiveKey);
            conn.setDoOutput(true);
            byte[] payload = (body == null ? "" : body)
                .getBytes(StandardCharsets.UTF_8);
            OutputStream out = conn.getOutputStream();
            out.write(payload);
            out.close();
            int status = conn.getResponseCode();
            if (status >= 200 && status < 300) {
                streamReply(conn, l,
                    Core.nativeProviderStreamNewWire(wire));
                lastErrorCode = "";
                lastErrorMessage = "";
                Core.nativePulse("provider_request_ok");
                done = true;
                if (l != null) l.onDone(true);
            } else {
                String errBody = readUpTo(conn.getErrorStream(),
                    ERROR_BODY_CAP);
                storeClassify(status, errBody,
                        conn.getHeaderField("Retry-After"));
                diagRedacted("harness generate failed: "
                    + lastErrorCode + ": " + lastErrorMessage, key);
                Core.nativePulse("provider_request_error");
                done = true;
                if (l != null) l.onDone(false);
            }
            conn.disconnect();
        } catch (IOException e) {
            if (cancelled) {
                storeCancelled();
                Core.nativeDiag("harness generate cancelled");
            } else if (e instanceof StreamStallGuard.StalledException) {
                storeStall(e.getMessage());
                diagRedacted("harness generate failed: stream_stalled: "
                    + e.getMessage(), key);
            } else {
                storeUnreachable(e);
                diagRedacted("harness generate failed: unreachable: "
                    + lastErrorMessage, key);
            }
            Core.nativePulse("provider_request_error");
            if (!done && l != null) l.onDone(false);
        } catch (Throwable t) {
            if (cancelled) {
                storeCancelled();
                Core.nativeDiag("harness generate cancelled");
            } else {
                lastErrorCode = "request_failed";
                lastErrorMessage = FailureText.appFailure(
                    "The request", t);
                diagRedacted("harness generate failed: "
                    + "request_failed: " + lastErrorMessage, key);
            }
            Core.nativePulse("provider_request_error");
            if (!done && l != null) l.onDone(false);
        }
    }

    /**
     * The pooled Harness road: a keyless chat wire post to the
     * pool door for this model's route. No Authorization, no
     * x-api-key, and no Zen headers are sent, even when a key
     * exists for the record. Returns true when the listener has
     * been settled by this call's outcome handling.
     */
    private boolean generateHarnessPooled(String route,
                                          String messagesJson,
                                          int maxTokens,
                                          String toolsJson,
                                          GenListener l)
            throws IOException {
        String base = "kilo".equals(route)
            ? ProviderPresets.harnessKiloBaseUrl()
            : ProviderPresets.harnessPollinationsBaseUrl();
        JSONObject resolved = resolveThinking(
            base, "chat", maxTokens);
        if (mappingRefused(resolved)) {
            if (l != null) l.onDone(false);
            return true;
        }
        String body = Core.nativeProviderBuildRequestJson(
            messagesJson, modelId,
            ThinkingSupport.capTokens(resolved, maxTokens),
            ThinkingSupport.patchJson(resolved),
            ThinkingSupport.mappingPatchJson(resolved));
        body = applyTools(body, toolsJson);
        HttpURLConnection conn = openAbsolute(
            joinUrl(base, "chat/completions"));
        inFlight = conn;
        conn.setRequestMethod("POST");
        conn.setConnectTimeout(ProviderPresets.configInt(
            ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
        // No read timeout on a streaming generate, the same
        // shape as the plain road: the KG18 stall guard in
        // streamReply watches activity instead of the
        // socket carrying a clock.
        conn.setReadTimeout(0);
        conn.setRequestProperty("Content-Type", "application/json");
        conn.setRequestProperty("User-Agent",
            HarnessStore.USER_AGENT);
        conn.setDoOutput(true);
        byte[] payload = (body == null ? "" : body)
            .getBytes(StandardCharsets.UTF_8);
        OutputStream out = conn.getOutputStream();
        out.write(payload);
        out.close();
        int status = conn.getResponseCode();
        boolean settled;
        if (status >= 200 && status < 300) {
            streamReply(conn, l);
            lastErrorCode = "";
            lastErrorMessage = "";
            Core.nativePulse("provider_request_ok");
            settled = true;
            if (l != null) l.onDone(true);
        } else {
            String errBody = readUpTo(conn.getErrorStream(),
                ERROR_BODY_CAP);
            storeClassify(status, errBody,
                        conn.getHeaderField("Retry-After"));
            diagRedacted("harness generate failed: "
                + lastErrorCode + ": " + lastErrorMessage, null);
            Core.nativePulse("provider_request_error");
            settled = true;
            if (l != null) l.onDone(false);
        }
        conn.disconnect();
        return settled;
    }

    /**
     * The key for this record at call time. A ChatGPT
     * account record (KG7) first refreshes its vault
     * token through the core, which rotates the account
     * credentials when the token is due; every other
     * record reads the vault directly. The token value
     * is never logged here.
     */
    private String keyForRecord() {
        if (ChatGptAccounts.isChatGptProvider(rec.id)) {
            ChatGptAccounts.refreshVaultToken(appCtx, rec.id);
        }
        return KeyPoolStore.defaultValue(appCtx, rec.id);
    }

    /**
     * The effective Zen key for this record: its own stored key
     * first, else a borrowed OpenCode-branded key, with the
     * keyless literal counting as empty in both places. An
     * empty string means the request goes out anonymously.
     */
    private String effectiveHarnessKey() {
        String own = KeyVault.get(appCtx, rec.id);
        if (own != null && !own.isEmpty()
                && !KEYLESS_KEY.equals(own)) {
            return own;
        }
        String borrowed = HarnessStore.borrowedKey(appCtx, rec);
        if (borrowed != null && !borrowed.isEmpty()
                && !KEYLESS_KEY.equals(borrowed)) {
            return borrowed;
        }
        return "";
    }

    /**
     * The Zen header set, shared by the wire probe and the
     * custom generate: the process-stable session id, a fresh
     * request id, the client and project names, and the Harness
     * user agent. With an effective key the request carries a
     * bearer header; with none it carries no Authorization and
     * no x-api-key, and instead sends the anonymous referer and
     * title headers.
     */
    private void applyZenHeaders(HttpURLConnection conn, String key) {
        conn.setRequestProperty("x-opencode-session", SESSION_ID);
        conn.setRequestProperty("x-opencode-request",
            UUID.randomUUID().toString());
        conn.setRequestProperty("x-opencode-client", "harness");
        conn.setRequestProperty("x-opencode-project", "default");
        conn.setRequestProperty("User-Agent",
            HarnessStore.USER_AGENT);
        if (key != null && !key.isEmpty()) {
            conn.setRequestProperty("Authorization", "Bearer " + key);
        } else {
            conn.setRequestProperty("HTTP-Referer",
                ProviderPresets.configString(
                    ProviderPresets.CONFIG_HARNESS_ANONYMOUS_REFERER,
                    ProviderPresets.ANON_REFERER_FALLBACK));
            conn.setRequestProperty("X-Title", ANON_TITLE);
        }
    }

    /**
     * Runs the core's wire probe plan for one custom model, in
     * plan order, on this worker thread, and returns the wire
     * token of the first step the core accepts, pinning that
     * wire for the model. Returns an empty string when no step
     * accepts, in which case no pin is saved and the caller
     * defaults to the chat wire. Probe failures are swallowed
     * with a diagnostic line and treated as no winner.
     * HttpURLConnection has no write timeout, so the config's
     * harnessProbeWriteTimeoutMs value cannot be applied here;
     * the probe applies the connect and read timeouts only.
     */
    private String runProbe(String probeModelId, String key) {
        try {
            String planJson = Core.nativeHarnessProbePlanJson(
                probeModelId);
            JSONArray plan = new JSONArray(
                planJson == null ? "[]" : planJson);
            for (int i = 0; i < plan.length(); i++) {
                JSONObject step = plan.optJSONObject(i);
                if (step == null) continue;
                String wire = step.optString("wire", "");
                String url = step.optString("url", "");
                String stepBody = step.optString("body", "");
                if (url.isEmpty()) continue;
                HttpURLConnection conn = null;
                try {
                    conn = openAbsolute(url);
                    conn.setRequestMethod("POST");
                    conn.setConnectTimeout(
                        ProviderPresets.harnessProbeConnectTimeoutMs());
                    conn.setReadTimeout(
                        ProviderPresets.harnessProbeReadTimeoutMs());
                    conn.setRequestProperty("Content-Type",
                        "application/json");
                    applyZenHeaders(conn, key);
                    conn.setDoOutput(true);
                    OutputStream out = conn.getOutputStream();
                    out.write((stepBody == null ? "" : stepBody)
                        .getBytes(StandardCharsets.UTF_8));
                    out.close();
                    int status = conn.getResponseCode();
                    InputStream in = status >= 200 && status < 300
                        ? conn.getInputStream()
                        : conn.getErrorStream();
                    String reply = readUpTo(in, PROBE_BODY_CAP);
                    boolean accepts;
                    try {
                        accepts = Core.nativeHarnessProbeAccepts(
                            status, reply == null ? "" : reply);
                    } catch (Throwable t) {
                        accepts = false;
                    }
                    if (accepts) {
                        HarnessStore.savePin(appCtx, probeModelId,
                            wire);
                        Core.nativeDiag("harness probe: model "
                            + probeModelId + " pinned to wire "
                            + wire);
                        return wire;
                    }
                } catch (Throwable t) {
                    Core.nativeDiag("harness probe: one step failed ("
                        + t.getClass().getSimpleName()
                        + "), trying the next step");
                } finally {
                    if (conn != null) {
                        try { conn.disconnect(); }
                        catch (Throwable ignored) {}
                    }
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("harness probe failed ("
                + t.getClass().getSimpleName()
                + "), using the default wire");
        }
        return "";
    }

    /** Opens a connection to a full absolute URL, with no
     *  headers set. The Harness roads name whole URLs (pool
     *  doors, Zen doors, probe steps), unlike the plain road's
     *  base plus path joins. */
    private HttpURLConnection openAbsolute(String url)
            throws IOException {
        return ProviderNetwork.openProxyOnly(appCtx,
            rec == null ? null : rec.id, url);
    }

    @Override
    public void release() {
        ready = false;
    }

    /**
     * Reads the streamed reply: each chunk goes to a core stream
     * session, the visible text it returns is emitted, and at end
     * of stream the thought flag and usage are recorded and the
     * finish remainder is emitted. Last, before the session is
     * freed, any tool calls the stream assembled are stashed in
     * lastToolCallsJson and reported through onToolCalls, so a
     * step listener sees them before its onDone fires.
     */
    private void streamReply(HttpURLConnection conn, GenListener l)
            throws IOException {
        streamReply(conn, l, Core.nativeProviderStreamNew());
    }

    /**
     * streamReply over a stream session the caller already
     * opened: the plain and pooled roads pass a session from
     * nativeProviderStreamNew (through the overload above, so
     * their behavior is unchanged), and the custom Harness road
     * passes a wire session from nativeProviderStreamNewWire.
     * Feeding, finishing, and freeing are identical either way.
     */
    private void streamReply(HttpURLConnection conn, GenListener l,
                             long handle)
            throws IOException {
        // KG18: the stall guard rides this read loop, the
        // one seam every road (plain, Zen, pooled) streams
        // through. Every read is the guard's proof of life;
        // when the guard fires it disconnects the
        // connection, the blocked read wakes, and the loop
        // settles with the stall's plain-words cause.
        StreamStallGuard guard = StreamStallGuard.start(conn, handle,
            rec == null ? "" : rec.baseUrl, streamThinkingActive,
            modelId == null ? "" : modelId);
        // The live polls (0.36.144): the last tool-call and
        // usage JSON fired to the listener, so a change is
        // fired once, not per chunk.
        String liveCallsFired = "";
        String liveUsageFired = "";
        try {
            InputStream in = conn.getInputStream();
            byte[] buf = new byte[CHUNK_BYTES];
            int n;
            try {
                while ((n = in.read(buf)) != -1) {
                    // A cancel that lands mid stream (KG17)
                    // settles this generate as cancelled, never
                    // as a success: the disconnect in cancel()
                    // can end the read cleanly, so the flag is
                    // checked per chunk and again after the
                    // loop, and a set flag throws into the
                    // caller's cancelled handling.
                    if (cancelled) {
                        throw new IOException("cancelled");
                    }
                    if (n == 0) continue;
                    byte[] chunk = new byte[n];
                    System.arraycopy(buf, 0, chunk, 0, n);
                    String visible = guard.feed(chunk);
                    if (visible != null && !visible.isEmpty()
                            && l != null) {
                        l.onPiece(visible);
                    }
                    // The live surfaces ride the same beat:
                    // the calls assembled so far and the
                    // usage reported so far, each fired only
                    // when it changed. A door that reports
                    // neither simply never fires.
                    if (l != null) {
                        String callsNow =
                            Core.nativeProviderStreamToolCallsJson(handle);
                        if (callsNow != null && !callsNow.isEmpty()
                                && !"[]".equals(callsNow.trim())
                                && !callsNow.equals(liveCallsFired)) {
                            liveCallsFired = callsNow;
                            l.onToolCallsLive(callsNow);
                        }
                        String usageNow =
                            Core.nativeProviderStreamUsageJson(handle);
                        if (usageNow != null && !usageNow.isEmpty()
                                && !usageNow.equals(liveUsageFired)) {
                            liveUsageFired = usageNow;
                            l.onUsageLive(usageNow);
                        }
                    }
                }
            } catch (IOException e) {
                guard.throwIfFired();
                throw e;
            }
            if (cancelled) {
                throw new IOException("cancelled");
            }
            guard.throwIfFired();
            lastThought = Core.nativeProviderStreamThought(handle);
            Core.nativeDiag("remote generate thought=" + lastThought);
            String usage = Core.nativeProviderStreamUsageJson(handle);
            lastUsageJson = usage == null ? "" : usage;
            parseUsage(lastUsageJson);
            String rest = Core.nativeProviderStreamFinish(handle);
            if (rest != null && !rest.isEmpty() && l != null) {
                l.onPiece(rest);
            }
            String toolCalls =
                Core.nativeProviderStreamToolCallsJson(handle);
            if (toolCalls != null && !toolCalls.isEmpty()
                    && !"[]".equals(toolCalls.trim())) {
                lastToolCallsJson = toolCalls;
                if (l != null) l.onToolCalls(toolCalls);
            } else {
                lastToolCallsJson = "";
            }
        } finally {
            guard.stop();
            Core.nativeProviderStreamFree(handle);
        }
    }

    private void parseUsage(String usageJson) {
        lastPromptTokens = -1;
        lastCompletionTokens = -1;
        lastTotalTokens = -1;
        lastCachedTokens = -1;
        lastCacheWriteTokens = -1;
        lastReasoningTokens = -1;
        lastReasoningBytes = -1;
        if (usageJson == null || usageJson.isEmpty()) return;
        try {
            JSONObject o = new JSONObject(usageJson);
            lastPromptTokens = o.optLong("prompt_tokens",
                o.optLong("promptTokens", -1));
            lastCompletionTokens = o.optLong("completion_tokens",
                o.optLong("completionTokens", -1));
            lastTotalTokens = o.optLong("total_tokens",
                o.optLong("totalTokens", -1));
            // The splits (0.36.144): each key is present in
            // the stream JSON only when the door reported
            // it, so an absent key keeps the -1 (not
            // reported), never a guessed zero.
            if (o.has("cachedTokens")) {
                lastCachedTokens = o.optLong("cachedTokens", -1);
            }
            if (o.has("cacheWriteTokens")) {
                lastCacheWriteTokens = o.optLong("cacheWriteTokens", -1);
            }
            if (o.has("reasoningTokens")) {
                lastReasoningTokens = o.optLong("reasoningTokens", -1);
            }
            if (o.has("reasoningBytes")) {
                lastReasoningBytes = o.optLong("reasoningBytes", -1);
            }
        } catch (Exception e) {
            Core.nativeDiag("remote usage parse failed");
        }
    }

    /** Opens a connection to one API path on the record base URL,
     *  with the bearer header set when a key exists. */
    private HttpURLConnection open(String path, String key)
            throws IOException {
        HttpURLConnection conn = ProviderNetwork.open(appCtx, rec,
            joinUrl(rec.baseUrl, path));
        if (key != null && !key.isEmpty()) {
            conn.setRequestProperty("Authorization", "Bearer " + key);
        }
        return conn;
    }

    /** Joins a base URL and a path with exactly one slash, whether
     *  or not the base ends with one. */
    static String joinUrl(String base, String path) {
        String b = base == null ? "" : base.trim();
        while (b.endsWith("/")) b = b.substring(0, b.length() - 1);
        return b + "/" + path;
    }

    private static String messagesJson(List<String[]> messages) {
        try {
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
        } catch (Exception e) {
            Core.nativeDiag("remote messages build failed");
            return "[]";
        }
    }

    private void storeClassify(int status, String body) {
        storeClassify(status, body, "");
    }

    /** storeClassify with the response's Retry-After
     *  header: the NG14 retry facts ride along (status,
     *  Retry-After, retryable flag, and the free-limit
     *  normalization, which rewrites the code and message
     *  when it applies). */
    private void storeClassify(int status, String body,
                               String retryAfterHeader) {
        try {
            JSONObject o = new JSONObject(
                Core.nativeProviderClassifyJson(status,
                    body == null ? "" : body));
            lastErrorCode = o.optString("code", "");
            lastErrorMessage = o.optString("message", "");
        } catch (Exception e) {
            lastErrorCode = "http_error";
            lastErrorMessage = "The service returned an error (HTTP "
                + status + ").";
        }
        if (lastErrorMessage == null || lastErrorMessage.isEmpty()) {
            lastErrorMessage = "The service returned an error (HTTP "
                + status + ").";
        }
        lastErrorStatus = status;
        lastRetryAfterSeconds = -1;
        lastRetryable = null;
        try {
            JSONObject r = new JSONObject(
                Core.nativeProviderRetryJson(status,
                    body == null ? "" : body,
                    retryAfterHeader == null ? "" : retryAfterHeader,
                    System.currentTimeMillis()));
            if (r.has("retry_after_seconds")
                    && !r.isNull("retry_after_seconds")) {
                lastRetryAfterSeconds = r.optLong(
                    "retry_after_seconds", -1);
            }
            if (r.has("retryable") && !r.isNull("retryable")) {
                lastRetryable = r.optBoolean("retryable");
            }
            // Guarded by isNull, not by the string: on
            // Android, optString coerces a JSON null to
            // the literal text "null", which would
            // overwrite the classified code and message
            // with that word (seen live in the 0.36.30
            // proof drive, diag "remote generate failed:
            // null: null").
            String freeCode = "";
            if (r.has("free_code") && !r.isNull("free_code")) {
                freeCode = r.optString("free_code", "");
            }
            if (!freeCode.isEmpty()) {
                lastErrorCode = freeCode;
                String freeMessage = "";
                if (r.has("free_message")
                        && !r.isNull("free_message")) {
                    freeMessage = r.optString("free_message", "");
                }
                if (!freeMessage.isEmpty()) {
                    lastErrorMessage = freeMessage;
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("remote retry facts failed: " + e);
        }
    }

    /** A stall the KG18 guard fired: the thread and the
     *  diag channel name the stall in plain words, never a
     *  bare marker (the 0.36.62 FailureText discipline). */
    private void storeStall(String plain) {
        lastErrorStatus = -1;
        lastRetryAfterSeconds = -1;
        lastRetryable = null;
        lastErrorCode = "stream_stalled";
        lastErrorMessage = plain == null || plain.isEmpty()
            ? "The model sent nothing for a long while mid-reply, "
                + "so the connection looked dead."
            : plain;
    }

    private void storeCancelled() {
        lastErrorCode = "cancelled";
        lastErrorMessage = "The request was stopped.";
        lastErrorStatus = -1;
        lastRetryAfterSeconds = -1;
        lastRetryable = null;
    }

    private void storeUnreachable() {
        storeUnreachable(null);
    }

    /** storeUnreachable with the transport failure's own
     *  detail, so the thread text names why the connection
     *  failed (refused, timed out, a name that does not
     *  resolve) and not only that it failed. */
    private void storeUnreachable(Throwable t) {
        lastErrorStatus = -1;
        lastRetryAfterSeconds = -1;
        lastRetryable = null;
        lastErrorCode = "unreachable";
        String detail = "";
        if (t != null) {
            detail = t.getClass().getSimpleName();
            String m = t.getMessage();
            if (m != null && !m.isEmpty()) detail += ": " + m;
        }
        lastErrorMessage = FailureText.unreachable(
            hostOf(rec == null ? "" : rec.baseUrl), detail);
    }

    private static String hostOf(String baseUrl) {
        try {
            String h = new URL(baseUrl).getHost();
            if (h != null && !h.isEmpty()) return h;
        } catch (Exception ignored) {}
        return baseUrl == null ? "" : baseUrl;
    }

    /** Writes a diagnostic line with the key scrubbed out by the
     *  core redactor whenever a key is in play. */
    private static void diagRedacted(String line, String key) {
        try {
            if (key != null && !key.isEmpty()) {
                Core.nativeDiag(Core.nativeRedact(line, key));
            } else {
                Core.nativeDiag(line);
            }
        } catch (Throwable ignored) {}
    }

    private static String readUpTo(InputStream in, int cap) {
        if (in == null) return "";
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while (out.size() < cap
                    && (n = in.read(buf)) != -1) {
                int take = Math.min(n, cap - out.size());
                out.write(buf, 0, take);
            }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } catch (Exception e) {
            return "";
        }
    }

}

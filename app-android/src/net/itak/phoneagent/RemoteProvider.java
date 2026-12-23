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

/**
 * A provider that serves one model from a remote OpenAI-style
 * HTTP API: the base URL and record come from ProviderStore, the
 * API key comes from KeyVault at call time and is never stored in
 * a field, never logged, and never included in a diagnostic line
 * without passing through the core redactor first. Request
 * building, stream decoding, and error classification all live in
 * the Rust core; this class only moves strings and bytes across
 * that seam and over the wire. All network work runs on a worker
 * thread owned here, so callbacks may arrive off the UI thread.
 */
public class RemoteProvider implements Provider {

    /** Cap on an error body read for classification, in bytes. */
    private static final int ERROR_BODY_CAP = 8192;
    /** Stream read buffer, in bytes. */
    private static final int CHUNK_BYTES = 8192;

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
    private volatile String lastErrorCode = "";
    private volatile String lastErrorMessage = "";
    private volatile boolean lastThought = false;
    private volatile String lastUsageJson = "";

    /**
     * Thinking off for this provider's requests, set by the
     * engine from the chat's resolved thinking setting (the
     * model picker's Thinking switch). When true, each request
     * body carries the reasoning exclude object, the shape the
     * OpenAI-style doors that speak it honor by returning no
     * reasoning; doors that do not speak it ignore the field.
     * When false the body is exactly what it was before the
     * switch existed.
     */
    public volatile boolean thinkingOff = false;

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

    public RemoteProvider(Context ctx, ProviderStore.Record rec,
                          String modelId) {
        this.appCtx = ctx != null ? ctx.getApplicationContext() : null;
        this.rec = rec;
        this.modelId = modelId == null ? "" : modelId;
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
                    key = KeyVault.get(appCtx, rec.id);
                    HttpURLConnection conn = open("models", key);
                    conn.setRequestMethod("GET");
                    conn.setConnectTimeout(ProviderPresets.configInt(
                        ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
                    conn.setReadTimeout(ProviderPresets.configInt(
                        ProviderPresets.CONFIG_READ_TIMEOUT_MS, 30000));
                    int status = conn.getResponseCode();
                    if (status >= 200 && status < 300) {
                        drainQuietly(conn.getInputStream());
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
                storeUnreachable();
                diagRedacted("remote load failed: unreachable", key);
            } catch (Throwable t) {
                lastErrorCode = "load_failed";
                lastErrorMessage = "The provider could not be loaded.";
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
                key = KeyVault.get(appCtx, rec.id);
                String body = Core.nativeProviderBuildRequestJson(
                    messagesJson, modelId, maxTokens);
                boolean hasTools = toolsJson != null
                    && !toolsJson.isEmpty();
                if ((hasTools || thinkingOff)
                        && body != null && !body.isEmpty()) {
                    try {
                        JSONObject bodyObj = new JSONObject(body);
                        if (hasTools) {
                            bodyObj.put("tools",
                                new JSONArray(toolsJson));
                        }
                        if (thinkingOff) {
                            JSONObject reasoning = new JSONObject();
                            reasoning.put("exclude", true);
                            bodyObj.put("reasoning", reasoning);
                        }
                        body = bodyObj.toString();
                    } catch (Exception e) {
                        Core.nativeDiag("remote generate: request "
                            + "extras not carried, the request body "
                            + "or the tool definitions did not parse");
                    }
                }
                HttpURLConnection conn =
                    open("chat/completions", key);
                inFlight = conn;
                conn.setRequestMethod("POST");
                conn.setConnectTimeout(ProviderPresets.configInt(
                    ProviderPresets.CONFIG_CONNECT_TIMEOUT_MS, 15000));
                // No read timeout on a streaming generate: a
                // silent stream is never killed by a clock
                // (David's ruling, 2026-12-22). The old
                // stream idle timeout is gone; a stream that
                // goes quiet waits until the user stops it,
                // and cancel() still cuts it at once. The
                // connect timeout above stays: it only
                // bounds waiting for the door to answer at
                // all. Read timeout 0 means no timeout in
                // HttpURLConnection.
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
                    streamReply(conn, l);
                    lastErrorCode = "";
                    lastErrorMessage = "";
                    Core.nativePulse("provider_request_ok");
                    done = true;
                    if (l != null) l.onDone(true);
                } else {
                    String errBody = readUpTo(conn.getErrorStream(),
                        ERROR_BODY_CAP);
                    storeClassify(status, errBody);
                    diagRedacted("remote generate failed: "
                        + lastErrorCode + ": " + lastErrorMessage, key);
                    Core.nativePulse("provider_request_error");
                    done = true;
                    if (l != null) l.onDone(false);
                }
                conn.disconnect();
            } catch (IOException e) {
                if (cancelled) {
                    storeCancelled();
                    Core.nativeDiag("remote generate cancelled");
                } else {
                    storeUnreachable();
                    diagRedacted("remote generate failed: unreachable", key);
                }
                Core.nativePulse("provider_request_error");
                if (!done && l != null) l.onDone(false);
            } catch (Throwable t) {
                if (cancelled) {
                    storeCancelled();
                    Core.nativeDiag("remote generate cancelled");
                } else {
                    lastErrorCode = "request_failed";
                    lastErrorMessage = "The request failed unexpectedly.";
                    diagRedacted("remote generate failed: request_failed", key);
                }
                Core.nativePulse("provider_request_error");
                if (!done && l != null) l.onDone(false);
            } finally {
                inFlight = null;
            }
        }).start();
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
        long handle = Core.nativeProviderStreamNew();
        try {
            InputStream in = conn.getInputStream();
            byte[] buf = new byte[CHUNK_BYTES];
            int n;
            while ((n = in.read(buf)) != -1) {
                if (n == 0) continue;
                byte[] chunk = new byte[n];
                System.arraycopy(buf, 0, chunk, 0, n);
                String visible = Core.nativeProviderStreamFeed(
                    handle, chunk);
                if (visible != null && !visible.isEmpty()
                        && l != null) {
                    l.onPiece(visible);
                }
            }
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
            Core.nativeProviderStreamFree(handle);
        }
    }

    private void parseUsage(String usageJson) {
        lastPromptTokens = -1;
        lastCompletionTokens = -1;
        lastTotalTokens = -1;
        if (usageJson == null || usageJson.isEmpty()) return;
        try {
            JSONObject o = new JSONObject(usageJson);
            lastPromptTokens = o.optLong("prompt_tokens",
                o.optLong("promptTokens", -1));
            lastCompletionTokens = o.optLong("completion_tokens",
                o.optLong("completionTokens", -1));
            lastTotalTokens = o.optLong("total_tokens",
                o.optLong("totalTokens", -1));
        } catch (Exception e) {
            Core.nativeDiag("remote usage parse failed");
        }
    }

    /** Opens a connection to one API path on the record base URL,
     *  with the bearer header set when a key exists. */
    private HttpURLConnection open(String path, String key)
            throws IOException {
        URL url = new URL(joinUrl(rec.baseUrl, path));
        HttpURLConnection conn =
            (HttpURLConnection) url.openConnection();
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
    }

    private void storeCancelled() {
        lastErrorCode = "cancelled";
        lastErrorMessage = "The request was stopped.";
    }

    private void storeUnreachable() {
        lastErrorCode = "unreachable";
        lastErrorMessage = "Could not reach " + hostOf(rec.baseUrl)
            + ". Check the address and the network.";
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

    private static void drainQuietly(InputStream in) {
        if (in == null) return;
        try {
            byte[] buf = new byte[4096];
            while (in.read(buf) != -1) {
                // Discard: a models reply to a load probe is not used.
            }
        } catch (Exception ignored) {}
    }
}

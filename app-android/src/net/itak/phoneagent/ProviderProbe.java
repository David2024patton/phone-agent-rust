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
 * The connection test behind the provider form's Test button. It
 * first asks the service for its model list; when the service
 * does not list models, it falls back to a one-word completion
 * against the model the user typed. Every result is plain words a
 * person can act on. The key is used only for the request header,
 * is never stored, and every diagnostic line passes through the
 * core redactor with the key before it is written. This call
 * blocks on network I/O, so callers run it off the UI thread.
 */
public final class ProviderProbe {
    private ProviderProbe() {}

    /** Cap on a response body read by the probe, in bytes. */
    private static final int BODY_CAP = 262144;
    /** Cap on an error body read for classification, in bytes. */
    private static final int ERROR_BODY_CAP = 8192;

    /** The outcome of one test, in plain fields for the form. */
    public static final class ProbeResult {
        public boolean ok = false;
        /** Plain-words summary of what happened. */
        public String message = "";
        /** Model ids the service listed, empty when it did not. */
        public List<String> models = new ArrayList<String>();
        /** True when the pass came from the completion fallback
         *  rather than the model list. */
        public boolean usedCompletion = false;
    }

    /**
     * Tests one base URL. keyOrNull is the API key to send, or
     * null when the provider needs none. modelHint is the model
     * name the user typed, used only by the completion fallback.
     */
    public static ProbeResult test(Context ctx, String baseUrl,
                                   String keyOrNull, String modelHint) {
        return test(ctx, null, baseUrl, keyOrNull, modelHint);
    }

    /**
     * Tests one base URL for one saved provider record
     * (KG9): the probe opens through ProviderNetwork, so
     * the record's custom headers and its proxy ride the
     * test exactly as they ride a real request. A null
     * record probes a not-yet-saved provider: no stored
     * headers exist for it yet, and the global proxy still
     * applies.
     */
    public static ProbeResult test(Context ctx,
                                   ProviderStore.Record rec,
                                   String baseUrl,
                                   String keyOrNull, String modelHint) {
        ProbeResult result = new ProbeResult();
        int timeout = ProviderPresets.configInt(
            ProviderPresets.CONFIG_PROBE_TIMEOUT_MS, 15000);
        String key = keyOrNull;

        // First road: the model list.
        boolean tryCompletion = false;
        try {
            HttpURLConnection conn = open(ctx, rec, baseUrl, "models", key);
            conn.setRequestMethod("GET");
            conn.setConnectTimeout(timeout);
            conn.setReadTimeout(timeout);
            int status = conn.getResponseCode();
            if (status >= 200 && status < 300) {
                String body = readUpTo(conn.getInputStream(), BODY_CAP);
                result.models = parseModels(body);
                if (!result.models.isEmpty()) {
                    result.ok = true;
                    result.message = "Connected. " + result.models.size()
                        + " models found.";
                    diagRedacted("provider probe ok: models="
                        + result.models.size(), key);
                    conn.disconnect();
                    return result;
                }
                tryCompletion = true;
            } else if (status == 404 || status == 405) {
                tryCompletion = true;
            } else {
                String errBody = readUpTo(conn.getErrorStream(),
                    ERROR_BODY_CAP);
                result.message = classifyMessage(status, errBody);
                diagRedacted("provider probe failed: models list HTTP "
                    + status, key);
                conn.disconnect();
                return result;
            }
            conn.disconnect();
        } catch (IOException e) {
            result.message = unreachableMessage(baseUrl);
            diagRedacted("provider probe failed: unreachable", key);
            return result;
        } catch (Throwable t) {
            result.message = "The test failed unexpectedly.";
            diagRedacted("provider probe failed: unexpected error", key);
            return result;
        }

        // Second road: the service does not list models, so ask
        // the typed model for a one-word answer instead.
        if (tryCompletion) {
            if (modelHint == null || modelHint.trim().isEmpty()) {
                result.message = "The service does not list models, "
                    + "so type the model name first, then test again.";
                diagRedacted("provider probe failed: no model hint "
                    + "for the completion fallback", key);
                return result;
            }
            try {
                String messagesJson = probeMessagesJson();
                int maxTokens = ProviderPresets.configInt(
                    ProviderPresets.CONFIG_PROBE_MAX_TOKENS, 16);
                // A probe is an internal call: it carries no
                // thinking patch and no custom mapping patch
                // (NG10 internal calls resolve OFF, and a
                // probe sends no thinking fields).
                String body = Core.nativeProviderBuildRequestJson(
                    messagesJson, modelHint, maxTokens, "", "");
                HttpURLConnection conn =
                    open(ctx, rec, baseUrl, "chat/completions", key);
                conn.setRequestMethod("POST");
                conn.setConnectTimeout(timeout);
                conn.setReadTimeout(timeout);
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
                    String reply = readUpTo(conn.getInputStream(),
                        BODY_CAP);
                    if (hasChoice(reply)) {
                        result.ok = true;
                        result.usedCompletion = true;
                        result.message =
                            "Connected. The model answered.";
                        diagRedacted(
                            "provider probe ok: completion answered",
                            key);
                    } else {
                        result.message = "The service answered, but "
                            + "the reply held no answer to show.";
                        diagRedacted("provider probe failed: "
                            + "completion reply had no choice", key);
                    }
                } else {
                    String errBody = readUpTo(conn.getErrorStream(),
                        ERROR_BODY_CAP);
                    result.message = classifyMessage(status, errBody);
                    diagRedacted("provider probe failed: completion "
                        + "HTTP " + status, key);
                }
                conn.disconnect();
                return result;
            } catch (IOException e) {
                result.message = unreachableMessage(baseUrl);
                diagRedacted("provider probe failed: unreachable", key);
                return result;
            } catch (Throwable t) {
                result.message = "The test failed unexpectedly.";
                diagRedacted("provider probe failed: unexpected error",
                    key);
                return result;
            }
        }
        return result;
    }

    private static String probeMessagesJson() {
        try {
            JSONArray rows = new JSONArray();
            JSONObject row = new JSONObject();
            row.put("role", "user");
            row.put("content", "Reply with exactly one word: hello");
            rows.put(row);
            return rows.toString();
        } catch (Exception e) {
            return "[{\"role\":\"user\",\"content\":"
                + "\"Reply with exactly one word: hello\"}]";
        }
    }

    private static List<String> parseModels(String body) {
        List<String> out = new ArrayList<String>();
        if (body == null || body.isEmpty()) return out;
        try {
            String json = Core.nativeProviderModelsJson(body);
            JSONArray arr = new JSONArray(json == null ? "[]" : json);
            for (int i = 0; i < arr.length(); i++) {
                String id = arr.optString(i, "");
                if (!id.isEmpty()) out.add(id);
            }
        } catch (Exception e) {
            diagRedacted("provider probe: model list parse failed",
                null);
        }
        return out;
    }

    private static boolean hasChoice(String reply) {
        if (reply == null || reply.isEmpty()) return false;
        try {
            JSONObject o = new JSONObject(reply);
            JSONArray choices = o.optJSONArray("choices");
            return choices != null && choices.length() > 0;
        } catch (Exception e) {
            return false;
        }
    }

    private static String classifyMessage(int status, String body) {
        try {
            JSONObject o = new JSONObject(
                Core.nativeProviderClassifyJson(status,
                    body == null ? "" : body));
            String message = o.optString("message", "");
            if (message != null && !message.isEmpty()) return message;
        } catch (Exception ignored) {}
        return "The service returned an error (HTTP " + status + ").";
    }

    private static String unreachableMessage(String baseUrl) {
        return "Could not reach " + hostOf(baseUrl)
            + ". Check the address and the network.";
    }

    private static String hostOf(String baseUrl) {
        try {
            String h = new URL(baseUrl).getHost();
            if (h != null && !h.isEmpty()) return h;
        } catch (Exception ignored) {}
        return baseUrl == null ? "" : baseUrl;
    }

    private static HttpURLConnection open(Context ctx,
                                          ProviderStore.Record rec,
                                          String baseUrl, String path,
                                          String key) throws IOException {
        String full = RemoteProvider.joinUrl(baseUrl, path);
        HttpURLConnection conn = rec != null
            ? ProviderNetwork.open(ctx, rec, full)
            : ProviderNetwork.openProxyOnly(ctx, null, full);
        if (key != null && !key.isEmpty()) {
            conn.setRequestProperty("Authorization", "Bearer " + key);
        }
        return conn;
    }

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

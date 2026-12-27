package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;

/**
 * Shell-side glue for the ChatGPT subscription provider
 * (KG7, core module 30-provider-chatgpt). The account
 * store JSON lives only in the KeyVault under
 * STORE_RECORD; every protocol decision lives in the
 * Rust core behind the Core.nativeChatgpt* seam. This
 * class owns the two things only the shell can own: the
 * loopback receiver the browser returns to, and the
 * managed ProviderStore record a connected account
 * appears as.
 *
 * Token values never appear in a log line, a pulse, or
 * a diagnostic from this class. The access token moves
 * from the core reply into the KeyVault under the
 * provider id, where RemoteProvider reads it at call
 * time like any provider key.
 */
public final class ChatGptAccounts {
    private ChatGptAccounts() {}

    /** The KeyVault record holding the whole account
     *  store JSON (the rotating credentials). */
    public static final String STORE_RECORD = "chatgpt_accounts";

    /** The provider id prefix of a managed account. */
    public static final String PROVIDER_PREFIX = "chatgpt:";

    /** The current store JSON, or "" when no store has
     *  been written yet. */
    public static String storeJson(Context ctx) {
        String value = KeyVault.get(ctx, STORE_RECORD);
        return value == null ? "" : value;
    }

    /** Persist the store JSON the core handed back. An
     *  empty value removes the record. */
    public static void saveStore(Context ctx, String json) {
        if (json == null || json.isEmpty()) {
            KeyVault.remove(ctx, STORE_RECORD);
        } else {
            KeyVault.put(ctx, STORE_RECORD, json);
        }
    }

    /** True when a provider id names a ChatGPT account. */
    public static boolean isChatGptProvider(String id) {
        return id != null && id.startsWith(PROVIDER_PREFIX);
    }

    /**
     * Make sure the KeyVault copy of one account's
     * access token (under the provider id, where
     * RemoteProvider reads it) is current: ask the core
     * for a token, which refreshes when due, save the
     * possibly rotated store, and put the token in the
     * vault. Returns true when a token is in place. The
     * token value is never logged.
     */
    public static boolean refreshVaultToken(Context ctx,
                                            String providerId) {
        try {
            String reply = Core.nativeChatgptAccessToken(
                storeJson(ctx), providerId, false);
            JSONObject json = new JSONObject(reply);
            String updated = json.optString("storeJson", "");
            if (!updated.isEmpty()) saveStore(ctx, updated);
            if (!json.optBoolean("ok", false)) {
                ForgeBaseActivity.diag(
                    "chatgpt.event access_token_unavailable");
                return false;
            }
            String token = json.optString("token", "");
            if (token.isEmpty()) return false;
            KeyVault.put(ctx, providerId, token);
            return true;
        } catch (Throwable t) {
            ForgeBaseActivity.diag(
                "chatgpt.event access_token_refresh_failed");
            return false;
        }
    }

    /**
     * Apply one managed provider config the core built
     * ({id, name, type, base_url, model}): create or
     * update the ProviderStore record with that exact
     * id, make it the active selection on the config's
     * model, and refresh its vault token. The record is
     * managed by the Connected accounts screen; it is
     * not a saved API provider.
     */
    public static void applyConfig(Context ctx, JSONObject config) {
        try {
            String id = config.optString("id", "");
            if (id.isEmpty()) return;
            ProviderStore.Record record = new ProviderStore.Record(
                "", config.optString("name", "ChatGPT"),
                config.optString("base_url", ""));
            record.id = id;
            record.presetId = "";
            record.wire = config.optString("type",
                "OPENAI_RESPONSES");
            record.defaultModel = config.optString("model", "");
            record.hasKey = true;
            record.enabled = true;
            ProviderStore.save(ctx, record);
            ProviderStore.setActive(ctx, id,
                config.optString("model", ""));
            refreshVaultToken(ctx, id);
            ForgeBaseActivity.diag(
                "chatgpt.event provider_applied");
        } catch (Throwable t) {
            ForgeBaseActivity.diag(
                "chatgpt.event provider_apply_failed");
        }
    }

    /** Remove one account's managed record and its vault
     *  token, after a sign-out. */
    public static void removeAccount(Context ctx, String providerId) {
        try {
            ProviderStore.delete(ctx, providerId);
        } catch (Throwable ignored) {}
        KeyVault.remove(ctx, providerId);
    }

    /**
     * The loopback receiver, the original's
     * ChatGptLoopback shape: a ServerSocket on an
     * ephemeral 127.0.0.1 port, a 1 second accept
     * timeout so cancellation and the deadline are
     * polled, a 3 second socket timeout, and only a
     * GET /auth/callback? request line is considered.
     * Each candidate callback is validated by the core;
     * an invalid one gets a 400 page and does not
     * consume the attempt, a denied one ends the wait
     * with its refusal, and an accepted one returns its
     * (code, clientId) pair. Closing the receiver stops
     * the wait.
     */
    public static final class Loopback {
        private final ServerSocket server;

        public Loopback() throws Exception {
            server = new ServerSocket(0, 4,
                InetAddress.getByName("127.0.0.1"));
            server.setSoTimeout(1000);
        }

        /** The redirect URI the authorize URL carries. */
        public String redirectUri() {
            return "http://127.0.0.1:" + server.getLocalPort()
                + "/auth/callback";
        }

        public void close() {
            try { server.close(); } catch (Throwable ignored) {}
        }

        /** The outcome of one receive wait. */
        public static final class Result {
            public String code = "";
            public String clientId = "";
            public String error = "";
        }

        /**
         * Wait for the callback until the deadline. The
         * full callback URL is rebuilt and handed to the
         * core validator; the code it returns is a
         * one-time sign-in code, never logged.
         */
        public Result receive(String state,
                              String reconnectClientId,
                              long deadlineMs) {
            Result result = new Result();
            while (System.currentTimeMillis() < deadlineMs) {
                Socket socket;
                try {
                    socket = server.accept();
                } catch (SocketTimeoutException e) {
                    continue;
                } catch (Throwable t) {
                    result.error = "ChatGPT sign-in stopped.";
                    return result;
                }
                try {
                    socket.setSoTimeout(3000);
                    BufferedReader reader = new BufferedReader(
                        new InputStreamReader(
                            socket.getInputStream(),
                            StandardCharsets.UTF_8));
                    String line = reader.readLine();
                    if (line == null) continue;
                    String[] parts = line.trim().split(" ");
                    String path = parts.length > 1 ? parts[1] : "";
                    boolean validPath = parts.length > 0
                        && "GET".equals(parts[0])
                        && path.startsWith("/auth/callback?");
                    boolean accepted = false;
                    boolean denied = false;
                    String code = "";
                    String clientId = "";
                    String error = "";
                    if (validPath) {
                        String callbackUrl =
                            "http://127.0.0.1:" + server.getLocalPort()
                                + path;
                        JSONObject verdict = new JSONObject(
                            Core.nativeChatgptValidateCallback(
                                callbackUrl, state,
                                reconnectClientId == null
                                    ? "" : reconnectClientId));
                        accepted = verdict.optBoolean(
                            "accepted", false);
                        denied = verdict.optBoolean(
                            "denied", false);
                        code = verdict.optString("code", "");
                        clientId = verdict.optString(
                            "clientId", "");
                        error = verdict.optString("error", "");
                    }
                    String body = accepted
                        ? "<h2>Return to Alpha83</h2><p>The app is"
                            + " finishing your ChatGPT connection.</p>"
                        : "<h2>Invalid sign-in response</h2><p>Please"
                            + " return to Alpha83 and try again.</p>";
                    byte[] bytes = body.getBytes(
                        StandardCharsets.UTF_8);
                    String head = "HTTP/1.1 "
                        + (accepted ? "200 OK" : "400 Bad Request")
                        + "\r\nContent-Type: text/html;"
                        + " charset=utf-8\r\nContent-Length: "
                        + bytes.length
                        + "\r\nCache-Control: no-store"
                        + "\r\nReferrer-Policy: no-referrer"
                        + "\r\nConnection: close\r\n\r\n";
                    OutputStream out = socket.getOutputStream();
                    out.write(head.getBytes(StandardCharsets.UTF_8));
                    out.write(bytes);
                    out.flush();
                    if (accepted) {
                        if (denied) {
                            result.error = error;
                        } else {
                            result.code = code;
                            result.clientId = clientId;
                        }
                        return result;
                    }
                } catch (Throwable ignored) {
                    // A malformed or stalled connection does
                    // not consume the attempt.
                } finally {
                    try { socket.close(); } catch (Throwable ignored) {}
                }
            }
            result.error =
                "ChatGPT sign-in timed out. Please try again.";
            return result;
        }
    }
}

package net.itak.phoneagent;

import android.content.Context;
import android.util.Base64;

import org.json.JSONObject;

import java.net.InetSocketAddress;
import java.net.Proxy;
import java.nio.charset.StandardCharsets;

/**
 * Per-provider proxy (KG9): the shell half of the one
 * policy whose rules live in the Rust core (pa-cloud-brain
 * provider_proxy, reached through Core.nativeProviderProxy*).
 * This class only stores, loads, resolves, and converts.
 *
 * Storage: one provider's proxy record lives in the
 * KeyVault under "proxy:" plus the record id; the global
 * proxy lives under "proxy:global". A record can carry a
 * password, so the whole record is Keystore-wrapped like
 * an API key, is never part of the ProviderStore record,
 * and is never logged: toString shows mode and type only,
 * like the original's ProviderProxy.
 *
 * Modes are the original's: INHERIT (use the global proxy;
 * a global INHERIT means no proxy), DIRECT (no proxy,
 * ignoring the global), CUSTOM (this record's host and
 * port). Types are HTTP (credentials ride as a
 * Proxy-Authorization header) and SOCKS5 (no credentials).
 */
public final class ProviderProxy {
    private ProviderProxy() {}

    /** KeyVault key prefix for one provider's proxy record:
     *  the full key is this prefix plus the record id. */
    public static final String VAULT_PREFIX = "proxy:";
    /** KeyVault key of the global proxy record. */
    public static final String GLOBAL_VAULT_KEY = "proxy:global";

    public static final String MODE_INHERIT = "INHERIT";
    public static final String MODE_DIRECT = "DIRECT";
    public static final String MODE_CUSTOM = "CUSTOM";
    public static final String TYPE_HTTP = "HTTP";
    public static final String TYPE_SOCKS5 = "SOCKS5";

    /** One proxy record. The password is secret: it never
     *  appears in toString, a diagnostic line, or a pulse. */
    public static final class Record {
        public String mode = MODE_INHERIT;
        public String type = TYPE_HTTP;
        public String host = "";
        public int port = 8080;
        public String username = "";
        public String password = "";

        @Override
        public String toString() {
            return "ProviderProxy(mode=" + mode
                + ", type=" + type + ")";
        }
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try {
            Core.nativePulse(event);
        } catch (Throwable ignored) {}
    }

    /** The default port for a fresh custom proxy, from the
     *  named setting in the provider config JSON. */
    public static int defaultPort() {
        return ProviderPresets.configInt(
            ProviderPresets.CONFIG_PROVIDER_PROXY_DEFAULT_PORT, 8080);
    }

    /** A fresh INHERIT record seeded from the settings. */
    public static Record fresh() {
        Record r = new Record();
        r.port = defaultPort();
        return r;
    }

    /** The storage JSON for one record. Secret-bearing:
     *  the result goes only to the KeyVault or the core
     *  resolve seam. */
    public static String toJson(Record r) {
        if (r == null) r = fresh();
        try {
            JSONObject o = new JSONObject();
            o.put("mode", r.mode);
            o.put("type", r.type);
            o.put("host", r.host);
            o.put("port", r.port);
            o.put("username", r.username);
            o.put("password", r.password);
            return o.toString();
        } catch (Exception e) {
            diag("provider proxy: record could not be encoded ("
                + e.getClass().getSimpleName() + ")");
            return "{}";
        }
    }

    /** One record from its storage JSON, or null when the
     *  body does not parse as a record at all. */
    public static Record fromJson(String json) {
        if (json == null || json.isEmpty()) return null;
        try {
            JSONObject o = new JSONObject(json);
            Record r = fresh();
            r.mode = o.optString("mode", MODE_INHERIT);
            r.type = o.optString("type", TYPE_HTTP);
            r.host = o.optString("host", "");
            r.port = o.optInt("port", r.port);
            r.username = o.optString("username", "");
            r.password = o.optString("password", "");
            return r;
        } catch (Exception e) {
            diag("provider proxy: stored record could not be read ("
                + e.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** The first problem with this record, in the core's
     *  words, or an empty string when it is clean. */
    public static String validate(Record r) {
        try {
            String err = Core.nativeProviderProxyValidate(toJson(r));
            return err == null ? "" : err;
        } catch (Throwable t) {
            return "Enter a proxy host without a URL, path or credentials.";
        }
    }

    /** The stored record for one provider, or a fresh
     *  INHERIT record when nothing is stored. */
    public static Record load(Context ctx, String recordId) {
        if (ctx == null || recordId == null) return fresh();
        Record r = fromJson(
            KeyVault.getSecret(ctx, VAULT_PREFIX + recordId));
        return r == null ? fresh() : r;
    }

    /** The stored global record, or a fresh INHERIT record
     *  when nothing is stored. */
    public static Record loadGlobal(Context ctx) {
        if (ctx == null) return fresh();
        Record r = fromJson(KeyVault.getSecret(ctx, GLOBAL_VAULT_KEY));
        return r == null ? fresh() : r;
    }

    /**
     * Validate and store one provider's proxy record. An
     * INHERIT record removes the stored one (inherit is the
     * absence of an override, the original's storage rule).
     * Returns the validation error, or "" on success.
     */
    public static String save(Context ctx, String recordId, Record r) {
        if (ctx == null || recordId == null) {
            return "Enter a proxy host without a URL, path or credentials.";
        }
        String err = validate(r);
        if (!err.isEmpty()) return err;
        if (r == null || MODE_INHERIT.equals(r.mode)) {
            KeyVault.removeSecret(ctx, VAULT_PREFIX + recordId);
        } else {
            KeyVault.putSecret(ctx, VAULT_PREFIX + recordId, toJson(r));
        }
        diag("provider proxy: saved for one provider ("
            + (r == null ? MODE_INHERIT : r.mode) + ")");
        pulse("provider_proxy_saved");
        return "";
    }

    /** Validate and store the global proxy record. An
     *  INHERIT global removes the stored one. */
    public static String saveGlobal(Context ctx, Record r) {
        if (ctx == null) {
            return "Enter a proxy host without a URL, path or credentials.";
        }
        String err = validate(r);
        if (!err.isEmpty()) return err;
        if (r == null || MODE_INHERIT.equals(r.mode)) {
            KeyVault.removeSecret(ctx, GLOBAL_VAULT_KEY);
        } else {
            KeyVault.putSecret(ctx, GLOBAL_VAULT_KEY, toJson(r));
        }
        diag("provider proxy: global saved ("
            + (r == null ? MODE_INHERIT : r.mode) + ")");
        pulse("provider_proxy_saved");
        return "";
    }

    /** Remove one provider's stored proxy (provider delete
     *  path). */
    public static void remove(Context ctx, String recordId) {
        if (ctx == null || recordId == null) return;
        KeyVault.removeSecret(ctx, VAULT_PREFIX + recordId);
    }

    /**
     * The proxy in force for one provider: its own record,
     * or the global record when it inherits, resolved and
     * checked in the core. Throws an IOException-shaped
     * failure (as a RuntimeException carrying the core's
     * line) when a saved proxy is invalid: an invalid proxy
     * is a hard failure, never a silent direct connection.
     */
    public static Record resolve(Context ctx, String recordId) {
        Record per = load(ctx, recordId);
        Record global = loadGlobal(ctx);
        try {
            String out = Core.nativeProviderProxyResolveJson(
                toJson(per), toJson(global));
            JSONObject o = new JSONObject(out == null ? "{}" : out);
            if (!o.optBoolean("ok", false)) {
                throw new IllegalStateException(
                    o.optString("error",
                        "Saved provider proxy is invalid. "
                            + "Review provider controls."));
            }
            Record picked = fromJson(
                o.optJSONObject("proxy").toString());
            return picked == null ? fresh() : picked;
        } catch (IllegalStateException e) {
            throw e;
        } catch (Exception e) {
            throw new IllegalStateException(
                "Saved provider proxy is invalid. "
                    + "Review provider controls.");
        }
    }

    /** The java.net.Proxy for a resolved record, or
     *  Proxy.NO_PROXY when the record means no proxy
     *  (INHERIT after resolution, or DIRECT). */
    public static Proxy toJavaProxy(Record r) {
        if (r == null || !MODE_CUSTOM.equals(r.mode)) {
            return Proxy.NO_PROXY;
        }
        Proxy.Type type = TYPE_SOCKS5.equals(r.type)
            ? Proxy.Type.SOCKS : Proxy.Type.HTTP;
        return new Proxy(type,
            InetSocketAddress.createUnresolved(r.host, r.port));
    }

    /** The Proxy-Authorization header value for a resolved
     *  HTTP proxy with credentials, or null when there is
     *  nothing to send. SOCKS5 records carry no credentials
     *  (the core's validation refuses them). The result is
     *  secret-bearing: it goes on the wire only. */
    public static String authorizationHeader(Record r) {
        if (r == null || !MODE_CUSTOM.equals(r.mode)
                || !TYPE_HTTP.equals(r.type)) {
            return null;
        }
        String user = r.username == null ? "" : r.username;
        String pass = r.password == null ? "" : r.password;
        if (user.isEmpty() && pass.isEmpty()) return null;
        String pair = user + ":" + pass;
        return "Basic " + Base64.encodeToString(
            pair.getBytes(StandardCharsets.UTF_8), Base64.NO_WRAP);
    }
}

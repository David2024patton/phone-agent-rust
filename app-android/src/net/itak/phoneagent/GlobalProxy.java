package net.itak.phoneagent;

import android.content.Context;
import android.content.SharedPreferences;

import java.io.IOException;
import java.net.Authenticator;
import java.net.HttpURLConnection;
import java.net.InetSocketAddress;
import java.net.PasswordAuthentication;
import java.net.Proxy;
import java.net.URL;

/**
 * The global proxy for provider traffic (KG13), a port of
 * the original's ProviderProxy and ProviderNetwork rules.
 *
 * One saved setting, edited on the Global proxy screen:
 * a mode (INHERIT for the system default route, DIRECT
 * for no proxy, CUSTOM for the host and port named here),
 * a type (HTTP or SOCKS5), a host, a port, and optional
 * HTTP credentials. The password lives in KeyVault under
 * a fixed record id, never in these preferences and never
 * in a diagnostic line.
 *
 * Precedence: a per-provider proxy set to DIRECT or
 * CUSTOM wins over this global one (that is KG9, still
 * open; no per-provider proxy exists in this build, so
 * every provider connection resolves through here). A
 * per-provider INHERIT, or none, falls through to this
 * setting. The named core switch globalProxyEnabled
 * turns the global setting off without erasing it.
 *
 * Provider traffic only: chat requests, provider probes,
 * and provider model lists open through here. A saved
 * CUSTOM setting that fails validation refuses the
 * connection with the validation message; traffic never
 * silently falls back to direct, matching the original.
 * Validation itself is the core's rule, asked through
 * Core.nativeGlobalProxyError, with a local mirror used
 * only when the core cannot be reached.
 */
public final class GlobalProxy {
    private GlobalProxy() {}

    public static final String PREFS_FILE = "global_proxy";

    public static final String KEY_MODE = "mode";
    public static final String KEY_TYPE = "type";
    public static final String KEY_HOST = "host";
    public static final String KEY_PORT = "port";

    public static final String MODE_INHERIT = "INHERIT";
    public static final String MODE_DIRECT = "DIRECT";
    public static final String MODE_CUSTOM = "CUSTOM";

    public static final String TYPE_HTTP = "HTTP";
    public static final String TYPE_SOCKS5 = "SOCKS5";

    /** KeyVault record id holding the proxy password. */
    public static final String VAULT_ID = "global_proxy";

    /** Core config keys (nativeProviderConfigJson). */
    public static final String CONFIG_ENABLED = "globalProxyEnabled";
    public static final String CONFIG_DEFAULT_PORT =
        "globalProxyDefaultPort";
    public static final String CONFIG_HOST_MAX = "globalProxyHostMaxChars";
    public static final String CONFIG_USER_MAX =
        "globalProxyUsernameMaxChars";
    public static final String CONFIG_PASS_MAX =
        "globalProxyPasswordMaxChars";

    public static final int FALLBACK_DEFAULT_PORT = 8080;
    public static final int FALLBACK_HOST_MAX = 253;
    public static final int FALLBACK_USER_MAX = 1024;
    public static final int FALLBACK_PASS_MAX = 4096;

    public static final String EVENT_SAVED = "global_proxy_saved";
    public static final String EVENT_APPLIED = "global_proxy_applied";
    public static final String EVENT_REFUSED = "global_proxy_refused";
    public static final String EVENT_TEST_OK = "global_proxy_test_ok";
    public static final String EVENT_TEST_FAILED =
        "global_proxy_test_failed";

    /** One proxy setting, fields public for the editor. */
    public static final class Spec {
        public String mode = MODE_INHERIT;
        public String type = TYPE_HTTP;
        public String host = "";
        public int port = FALLBACK_DEFAULT_PORT;
        public String username = "";
        public String password = "";
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE);
    }

    private static void diag(String event, Spec spec) {
        try {
            Core.nativeDiag(event + " mode="
                + spec.mode.toLowerCase(java.util.Locale.US)
                + " type=" + spec.type.toLowerCase(java.util.Locale.US));
        } catch (Throwable ignored) {}
    }

    public static int defaultPort(Context ctx) {
        return ProviderPresets.configInt(CONFIG_DEFAULT_PORT,
            FALLBACK_DEFAULT_PORT);
    }

    public static boolean featureEnabled(Context ctx) {
        return ProviderPresets.configBoolean(CONFIG_ENABLED, true);
    }

    /** The saved global proxy, password read from the vault. */
    public static Spec load(Context ctx) {
        Spec spec = new Spec();
        SharedPreferences p = prefs(ctx);
        spec.mode = p.getString(KEY_MODE, MODE_INHERIT);
        if (spec.mode == null) spec.mode = MODE_INHERIT;
        spec.type = p.getString(KEY_TYPE, TYPE_HTTP);
        if (spec.type == null) spec.type = TYPE_HTTP;
        spec.host = p.getString(KEY_HOST, "");
        if (spec.host == null) spec.host = "";
        spec.port = p.getInt(KEY_PORT, defaultPort(ctx));
        spec.password = KeyVault.get(ctx, VAULT_ID);
        if (spec.password == null) spec.password = "";
        return spec;
    }

    /**
     * Validates and saves one setting. Returns the first
     * validation problem in plain words, or null on success.
     * The username rides in the clear preferences beside the
     * host (it is not a secret); the password goes to the
     * vault, and an empty password clears the vault entry.
     */
    public static String save(Context ctx, Spec spec) {
        String error = error(spec);
        if (error != null && !error.isEmpty()) return error;
        prefs(ctx).edit()
            .putString(KEY_MODE, spec.mode)
            .putString(KEY_TYPE, spec.type)
            .putString(KEY_HOST, spec.host.trim())
            .putInt(KEY_PORT, spec.port)
            .apply();
        prefs(ctx).edit()
            .putString("username", spec.username).apply();
        if (spec.password == null || spec.password.isEmpty()) {
            KeyVault.remove(ctx, VAULT_ID);
        } else {
            KeyVault.put(ctx, VAULT_ID, spec.password);
        }
        Spec saved = load(ctx);
        saved.username = spec.username;
        diag(EVENT_SAVED, saved);
        return null;
    }

    /** The saved username (not a secret; the password is
     *  never in these preferences). */
    public static String savedUsername(Context ctx) {
        String u = prefs(ctx).getString("username", "");
        return u == null ? "" : u;
    }

    /** Loads the full spec including the saved username. */
    public static Spec loadFull(Context ctx) {
        Spec spec = load(ctx);
        spec.username = savedUsername(ctx);
        return spec;
    }

    /**
     * The core's validation verdict for a draft, or the
     * local mirror's when the core cannot be reached.
     * Returns null or empty when the draft is usable.
     */
    public static String error(Spec spec) {
        try {
            return Core.nativeGlobalProxyError(spec.mode, spec.type,
                spec.host, spec.port, spec.username, spec.password);
        } catch (Throwable t) {
            return localError(spec);
        }
    }

    /** Mirror of the core rule, used only offline of it. */
    static String localError(Spec spec) {
        if (!MODE_CUSTOM.equals(spec.mode)) return null;
        String host = spec.host == null ? "" : spec.host;
        if (host.isEmpty() || host.length() > FALLBACK_HOST_MAX
                || host.contains("://")) {
            return "Enter a proxy host without a URL, path or credentials.";
        }
        for (int i = 0; i < host.length(); i++) {
            char c = host.charAt(i);
            if (Character.isWhitespace(c) || c == '/' || c == '\\'
                    || c == '@' || c == '?' || c == '#'
                    || Character.isISOControl(c)) {
                return "Enter a proxy host without a URL, path or credentials.";
            }
        }
        if (spec.port < 1 || spec.port > 65535) {
            return "Enter a port from 1 to 65535.";
        }
        String user = spec.username == null ? "" : spec.username;
        String pass = spec.password == null ? "" : spec.password;
        if (user.length() > FALLBACK_USER_MAX
                || pass.length() > FALLBACK_PASS_MAX
                || user.contains(":")) {
            return "Enter valid proxy credentials.";
        }
        if (TYPE_SOCKS5.equals(spec.type)
                && (!user.isEmpty() || !pass.isEmpty())) {
            return "Proxy authentication is available for HTTP proxies.";
        }
        return null;
    }

    /** A short human summary of the saved setting, for the
     *  Providers row and the editor header. Never carries
     *  credentials; the host and port are the user's own
     *  setting shown back to them on their own screen. */
    public static String summary(Context ctx) {
        Spec spec = load(ctx);
        if (!featureEnabled(ctx)) return "Off in core settings";
        if (MODE_DIRECT.equals(spec.mode)) return "Direct, no proxy";
        if (MODE_CUSTOM.equals(spec.mode)) {
            return spec.type + " " + spec.host + ":" + spec.port;
        }
        return "System default";
    }

    /**
     * Opens one provider connection honoring the saved
     * global proxy. This is the single door provider
     * traffic opens connections through.
     */
    public static HttpURLConnection open(Context ctx, URL url)
            throws IOException {
        Spec spec = loadFull(ctx);
        if (!featureEnabled(ctx) || MODE_INHERIT.equals(spec.mode)) {
            return (HttpURLConnection) url.openConnection();
        }
        if (MODE_DIRECT.equals(spec.mode)) {
            return (HttpURLConnection) url.openConnection(Proxy.NO_PROXY);
        }
        String error = error(spec);
        if (error != null && !error.isEmpty()) {
            diag(EVENT_REFUSED, spec);
            throw new IOException(error);
        }
        Proxy.Type kind = TYPE_SOCKS5.equals(spec.type)
            ? Proxy.Type.SOCKS : Proxy.Type.HTTP;
        Proxy proxy = new Proxy(kind, InetSocketAddress.createUnresolved(
            spec.host.trim(), spec.port));
        if (kind == Proxy.Type.HTTP && !spec.username.isEmpty()) {
            installAuthenticator(spec);
        }
        diag(EVENT_APPLIED, spec);
        return (HttpURLConnection) url.openConnection(proxy);
    }

    /** Convenience for callers holding a URL string. */
    public static HttpURLConnection open(Context ctx, String url)
            throws IOException {
        return open(ctx, new URL(url));
    }

    private static void installAuthenticator(final Spec spec) {
        final String host = spec.host.trim();
        final int port = spec.port;
        final String user = spec.username;
        final String pass = spec.password == null ? "" : spec.password;
        Authenticator.setDefault(new Authenticator() {
            @Override
            protected PasswordAuthentication getPasswordAuthentication() {
                if (getRequestorType() != RequestorType.PROXY) return null;
                String h = getRequestingHost();
                if (h != null && !h.equalsIgnoreCase(host)) return null;
                if (getRequestingPort() != -1
                        && getRequestingPort() != port) return null;
                return new PasswordAuthentication(user,
                    pass.toCharArray());
            }
        });
    }

    /** Diag for the editor's test outcome; names only. */
    public static void diagTest(Context ctx, boolean ok) {
        diag(ok ? EVENT_TEST_OK : EVENT_TEST_FAILED, load(ctx));
    }
}

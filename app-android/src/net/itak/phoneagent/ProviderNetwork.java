package net.itak.phoneagent;

import android.content.Context;

import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.Proxy;
import java.net.URL;

/**
 * Provider traffic only (KG9): the one place a connection
 * to a provider door is opened, so a provider's custom
 * headers and its proxy are applied on every request
 * through that provider, with no road that forgets them.
 * RemoteProvider (chat, wire probes, pooled doors),
 * ProviderProbe (the Test connection check), and
 * ModelCatalog (the /models fetch) all open through here.
 *
 * The proxy in force is resolved in the core
 * (ProviderProxy.resolve): the provider's own record, or
 * the global record when the provider inherits. A saved
 * proxy that fails validation fails the request with the
 * core's plain line: a failed proxy never silently falls
 * back to a direct connection (the original's rule).
 *
 * Nothing secret is logged here: diag lines carry the
 * proxy mode and type only, and header values never
 * appear (ProviderHeaders owns its own name-only line).
 */
public final class ProviderNetwork {
    private ProviderNetwork() {}

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    /**
     * Open a connection to a full URL for one provider
     * record: its proxy, its proxy credentials, and its
     * custom headers all applied.
     */
    public static HttpURLConnection open(Context ctx,
                                         ProviderStore.Record rec,
                                         String url) throws IOException {
        HttpURLConnection conn = openWithProxy(ctx,
            rec == null ? null : rec.id, url);
        if (rec != null) {
            ProviderHeaders.apply(conn, ctx, rec);
        }
        return conn;
    }

    /**
     * Open a connection to a full URL with only the proxy
     * for one provider id applied (no custom headers). The
     * pooled Harness roads use this: the built-in provider
     * is not header-editable, but its traffic still follows
     * its proxy like every other provider's.
     */
    public static HttpURLConnection openProxyOnly(
            Context ctx, String providerId, String url)
            throws IOException {
        return openWithProxy(ctx, providerId, url);
    }

    private static HttpURLConnection openWithProxy(
            Context ctx, String providerId, String url)
            throws IOException {
        ProviderProxy.Record resolved;
        try {
            resolved = ProviderProxy.resolve(ctx, providerId);
        } catch (IllegalStateException e) {
            // The original's rule: an invalid saved proxy is
            // a hard failure, never a silent direct route.
            diag("provider proxy: request refused, "
                + "saved proxy invalid");
            try {
                Core.nativePulse("provider_proxy_invalid");
            } catch (Throwable ignored) {}
            throw new IOException(e.getMessage());
        }
        Proxy proxy = ProviderProxy.toJavaProxy(resolved);
        HttpURLConnection conn = (HttpURLConnection)
            new URL(url).openConnection(proxy);
        String auth = ProviderProxy.authorizationHeader(resolved);
        if (auth != null) {
            conn.setRequestProperty("Proxy-Authorization", auth);
        }
        if (ProviderProxy.MODE_CUSTOM.equals(resolved.mode)) {
            diag("provider proxy: request routed via "
                + resolved.type + " proxy");
            try {
                Core.nativePulse("provider_proxy_used");
            } catch (Throwable ignored) {}
        }
        return conn;
    }
}

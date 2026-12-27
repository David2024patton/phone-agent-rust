package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.net.HttpURLConnection;
import java.util.ArrayList;
import java.util.List;

/**
 * Custom provider headers (KG9): the shell half of the one
 * policy whose rules live in the Rust core
 * (pa-cloud-brain provider_headers, reached through
 * Core.nativeProviderHeaders*). This class only stores,
 * loads, and applies.
 *
 * Storage: the whole list for one provider, values
 * included, lives in the KeyVault under "headers:" plus
 * the record id, wrapped by the Android Keystore exactly
 * like the provider's API key. Header values can carry
 * credentials, so no value is ever logged, put in a
 * diagnostic line, or sent in a telemetry pulse; the diag
 * lines here carry counts and names only. A provider's
 * headers are never part of its ProviderStore record.
 *
 * Application: every connection opened for a provider
 * through ProviderNetwork gets the enabled headers. When
 * any header is enabled, redirects are turned off for that
 * provider's connections, so a custom header never rides
 * a redirect to another door (the original's rule).
 */
public final class ProviderHeaders {
    private ProviderHeaders() {}

    /** KeyVault key prefix for one provider's header list:
     *  the full key is this prefix plus the record id. */
    public static final String VAULT_PREFIX = "headers:";

    /** One custom header. The value is secret: toString
     *  shows the name and the enabled flag only, like the
     *  original's ProviderHeader. */
    public static final class Header {
        public String name;
        public String value;
        public boolean enabled;

        public Header(String name, String value, boolean enabled) {
            this.name = name == null ? "" : name;
            this.value = value == null ? "" : value;
            this.enabled = enabled;
        }

        @Override
        public String toString() {
            return "ProviderHeader(name=" + name
                + ", enabled=" + enabled + ")";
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

    /** Whether custom headers may be edited for and applied
     *  to this record. The rule itself lives in the core. */
    public static boolean editable(ProviderStore.Record rec) {
        if (rec == null) return false;
        try {
            return Core.nativeProviderHeadersEditable(
                rec.presetId == null ? "" : rec.presetId,
                rec.baseUrl == null ? "" : rec.baseUrl);
        } catch (Throwable t) {
            return false;
        }
    }

    /** The stored header list for one provider, values
     *  included. Empty when nothing is stored, when the
     *  record is not header-editable, or on any read
     *  failure (with a diagnostic line that names no value). */
    public static List<Header> load(Context ctx, ProviderStore.Record rec) {
        List<Header> out = new ArrayList<Header>();
        if (ctx == null || rec == null || rec.id == null) return out;
        if (!editable(rec)) return out;
        String json = KeyVault.getSecret(ctx, VAULT_PREFIX + rec.id);
        if (json == null || json.isEmpty()) return out;
        try {
            JSONArray rows = new JSONArray(json);
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                out.add(new Header(
                    row.optString("name", ""),
                    row.optString("value", ""),
                    row.optBoolean("enabled", true)));
            }
        } catch (Exception e) {
            diag("provider headers: stored list could not be read ("
                + e.getClass().getSimpleName()
                + "), treating it as empty");
            return new ArrayList<Header>();
        }
        return out;
    }

    /** The storage JSON for a header list. Secret-bearing:
     *  the result goes only to the KeyVault. */
    public static String toJson(List<Header> headers) {
        try {
            JSONArray rows = new JSONArray();
            if (headers != null) {
                for (Header h : headers) {
                    JSONObject row = new JSONObject();
                    row.put("name", h.name);
                    row.put("value", h.value);
                    row.put("enabled", h.enabled);
                    rows.put(row);
                }
            }
            return rows.toString();
        } catch (Exception e) {
            diag("provider headers: list could not be encoded ("
                + e.getClass().getSimpleName() + ")");
            return "[]";
        }
    }

    /** The first problem with this list, in the core's
     *  words, or an empty string when the list is clean. */
    public static String validate(List<Header> headers) {
        try {
            String err = Core.nativeProviderHeadersValidate(
                toJson(headers));
            return err == null ? "" : err;
        } catch (Throwable t) {
            return "Enter a valid header name.";
        }
    }

    /**
     * Validate, normalize (names trimmed, in the core), and
     * store one provider's header list in the KeyVault. An
     * empty list removes the stored one. Returns the
     * validation error, or an empty string on success.
     */
    public static String save(Context ctx, ProviderStore.Record rec,
                              List<Header> headers) {
        if (ctx == null || rec == null || rec.id == null) {
            return "Enter a valid header name.";
        }
        String err = validate(headers);
        if (!err.isEmpty()) return err;
        String normalized;
        try {
            normalized = Core.nativeProviderHeadersNormalizedJson(
                toJson(headers));
        } catch (Throwable t) {
            normalized = null;
        }
        if (normalized == null || normalized.isEmpty()
                || "[]".equals(normalized)) {
            KeyVault.removeSecret(ctx, VAULT_PREFIX + rec.id);
            diag("provider headers: cleared for one provider");
            pulse("provider_headers_cleared");
            return "";
        }
        KeyVault.putSecret(ctx, VAULT_PREFIX + rec.id, normalized);
        int count = 0;
        try {
            count = new JSONArray(normalized).length();
        } catch (Exception ignored) {}
        diag("provider headers: saved " + count
            + " header(s) for one provider");
        pulse("provider_headers_saved");
        return "";
    }

    /** Remove one provider's stored headers (provider
     *  delete path). */
    public static void remove(Context ctx, String recordId) {
        if (ctx == null || recordId == null) return;
        KeyVault.removeSecret(ctx, VAULT_PREFIX + recordId);
    }

    /** True when the list carries at least one enabled
     *  header: the redirect rule's trigger. */
    public static boolean anyEnabled(List<Header> headers) {
        if (headers == null) return false;
        for (Header h : headers) {
            if (h.enabled) return true;
        }
        return false;
    }

    /**
     * Apply a provider's enabled headers to one open
     * connection, and turn redirects off when any header
     * was applied. Called by ProviderNetwork for every
     * provider connection; never logs a value.
     */
    static void apply(HttpURLConnection conn, Context ctx,
                      ProviderStore.Record rec) {
        if (conn == null || ctx == null || rec == null) return;
        List<Header> headers = load(ctx, rec);
        boolean applied = false;
        for (Header h : headers) {
            if (!h.enabled) continue;
            conn.setRequestProperty(h.name, h.value);
            applied = true;
        }
        if (applied) {
            conn.setInstanceFollowRedirects(false);
            diag("provider headers: applied to one request (names only: "
                + namesOf(headers) + ")");
        }
    }

    /** Enabled header names, comma joined, for diagnostics.
     *  Names are not secrets; values never appear here. */
    private static String namesOf(List<Header> headers) {
        StringBuilder sb = new StringBuilder();
        for (Header h : headers) {
            if (!h.enabled) continue;
            if (sb.length() > 0) sb.append(", ");
            sb.append(h.name);
        }
        return sb.toString();
    }
}

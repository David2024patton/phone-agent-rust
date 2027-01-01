package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The Discover surface's road into the one skill
 * store (0.36.150): the marketplace catalog door
 * KG34 built. The catalog read, the bundle fetch, and
 * the install and remove calls are the same JNI calls
 * MarketplaceActivity makes, with the same config
 * (the marketplace_catalog_url setting and its fetch
 * timeout). This class exists so the Discover Skills
 * tab installs through that store instead of growing
 * a second one; MarketplaceActivity remains the
 * store's full screen.
 */
public final class DiscoverSkillStore {
    private DiscoverSkillStore() {}

    /** The catalog read's outcome: whether the door is
     *  set up at all, whether the read failed, and the
     *  listings it carried. */
    public static final class MarketplaceRead {
        public boolean configured;
        public boolean failed;
        public final List<DiscoverCatalog.ListingInput> listings =
            new ArrayList<>();
    }

    /** Read the catalog door. Network: call off the
     *  main thread. An unconfigured door is a plain
     *  state, not a failure. */
    public static MarketplaceRead readMarketplace(Context ctx) {
        MarketplaceRead out = new MarketplaceRead();
        String url = "";
        int timeoutMs = 20000;
        try {
            JSONObject cfg = new JSONObject(
                Core.nativeMarketplaceConfigJson());
            url = cfg.optString("catalog_url", "");
            timeoutMs = cfg.optInt("fetch_timeout_ms", 20000);
        } catch (Throwable ignored) { }
        if (url == null || url.isEmpty()) {
            out.configured = false;
            return out;
        }
        out.configured = true;
        try {
            String text = fetchText(url, timeoutMs);
            JSONObject root = new JSONObject(
                Core.nativeMarketplaceCatalogJson(text));
            if (!root.optBoolean("ok", false)) {
                out.failed = true;
                return out;
            }
            JSONArray entries = root.optJSONArray("entries");
            if (entries != null) {
                for (int i = 0; i < entries.length(); i++) {
                    JSONObject entry = entries.optJSONObject(i);
                    if (entry == null) continue;
                    JSONObject listing = entry.optJSONObject("listing");
                    if (listing == null) continue;
                    DiscoverCatalog.ListingInput l =
                        new DiscoverCatalog.ListingInput();
                    l.name = listing.optString("name", "");
                    l.description = listing.optString("description", "");
                    l.source = listing.optString("source", "");
                    l.installed = entry.optBoolean("installed", false);
                    l.listingJson = listing.toString();
                    l.bundleUrl = entry.optString("bundle_url", "");
                    out.listings.add(l);
                }
            }
        } catch (Throwable t) {
            out.failed = true;
        }
        return out;
    }

    /** Install one listing through the store: fetch its
     *  bundle, hand listing and bundle to the same
     *  install call the store screen uses, report the
     *  outcome in plain words, then run the callback so
     *  the surface re-reads its state. */
    public static void install(final Activity act,
                               final DiscoverCatalog.Entry entry,
                               final Runnable onDone) {
        Toast.makeText(act, "Installing " + entry.name + "...",
            Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            String result;
            try {
                int timeoutMs = 20000;
                try {
                    JSONObject cfg = new JSONObject(
                        Core.nativeMarketplaceConfigJson());
                    timeoutMs = cfg.optInt("fetch_timeout_ms", 20000);
                } catch (Throwable ignored) { }
                String bundle = fetchText(entry.bundleUrl, timeoutMs);
                result = Core.nativeMarketplaceInstallJson(
                    entry.listingJson, bundle);
            } catch (Throwable t) {
                result = "";
            }
            final String r = result;
            act.runOnUiThread(() -> {
                try {
                    JSONObject out = new JSONObject(r);
                    if (out.optBoolean("ok", false)) {
                        try { Core.nativePulse("marketplace_installed"); }
                        catch (Throwable ignored) { }
                        Toast.makeText(act,
                            "Installed " + out.optString("name"),
                            Toast.LENGTH_SHORT).show();
                    } else {
                        try { Core.nativePulse("marketplace_failed"); }
                        catch (Throwable ignored) { }
                        Toast.makeText(act, out.optString("reason",
                            "That install could not be completed. "
                                + "Nothing was changed."),
                            Toast.LENGTH_LONG).show();
                    }
                } catch (Throwable t) {
                    try { Core.nativePulse("marketplace_failed"); }
                    catch (Throwable ignored) { }
                    Toast.makeText(act,
                        "That install could not be completed. "
                            + "Nothing was changed.",
                        Toast.LENGTH_LONG).show();
                }
                if (onDone != null) onDone.run();
            });
        }).start();
    }

    /** Remove one installed listing through the store,
     *  the same remove call the store screen uses. */
    public static void remove(final Activity act,
                              final DiscoverCatalog.Entry entry,
                              final Runnable onDone) {
        new Thread(() -> {
            String result;
            try {
                result = Core.nativeMarketplaceRemoveJson(entry.listingJson);
            } catch (Throwable t) {
                result = "";
            }
            final String r = result;
            act.runOnUiThread(() -> {
                try {
                    JSONObject out = new JSONObject(r);
                    if (out.optBoolean("ok", false)) {
                        try { Core.nativePulse("marketplace_removed"); }
                        catch (Throwable ignored) { }
                        Toast.makeText(act, "Removed " + entry.name,
                            Toast.LENGTH_SHORT).show();
                    } else {
                        Toast.makeText(act, out.optString("reason",
                            "That remove could not be completed."),
                            Toast.LENGTH_LONG).show();
                    }
                } catch (Throwable t) {
                    Toast.makeText(act,
                        "That remove could not be completed.",
                        Toast.LENGTH_LONG).show();
                }
                if (onDone != null) onDone.run();
            });
        }).start();
    }

    static String fetchText(String url, int timeoutMs) throws Exception {
        HttpURLConnection conn =
            (HttpURLConnection) new URL(url).openConnection();
        conn.setConnectTimeout(timeoutMs);
        conn.setReadTimeout(timeoutMs);
        try (BufferedReader reader = new BufferedReader(
                new InputStreamReader(conn.getInputStream(),
                    StandardCharsets.UTF_8))) {
            StringBuilder sb = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) {
                sb.append(line).append('\n');
            }
            return sb.toString();
        } finally {
            conn.disconnect();
        }
    }
}

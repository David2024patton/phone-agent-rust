package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The Discover surface's state reader (0.36.150). One
 * job: read the same stores the existing screens read
 * and fill DiscoverCatalog's plain inputs, so the
 * surface adds no second source of truth.
 *
 * The reads, and the screens that own them:
 * - Forges: SignInListActivity's row list for which
 *   forges exist, ForgeConnections for who is signed
 *   in (it runs each forge's own sign-in check).
 * - Providers: AddProviderSheet.connectable for what
 *   can connect, ProviderStore for what is saved,
 *   HarnessStore and ProviderSettings for the built-in
 *   pool's state.
 * - ChatGPT: the core account read over the
 *   ChatGptAccounts store, the read ChatGptActivity
 *   renders.
 * - MCP: Core.nativeMcpServersJson, the read
 *   McpActivity renders.
 * - Telegram: the KeyVault record TelegramActivity
 *   checks.
 * - Skills: Core.nativeSkillsCatalogJson, the read
 *   SkillsActivity renders.
 *
 * Local and JNI reads only, no network; the caller
 * still runs it off the main thread. The marketplace
 * listings live in DiscoverSkillStore (that read is a
 * network fetch).
 */
public final class DiscoverState {
    private DiscoverState() {}

    /** Forge routing, read from the sign-in list
     *  itself: name to real logo drawable, name to the
     *  sign-in screen class. */
    public static final class ForgeRoutes {
        public final Map<String, Integer> iconByName = new HashMap<>();
        public final Map<String, Class<?>> targetByName = new HashMap<>();
    }

    public static ForgeRoutes forgeRoutes() {
        ForgeRoutes routes = new ForgeRoutes();
        for (SignInListActivity.RowData row : SignInListActivity.rows()) {
            routes.iconByName.put(row.title, row.iconRes);
            routes.targetByName.put(row.title, row.target);
        }
        return routes;
    }

    /** Read every store once into the catalog inputs. */
    public static DiscoverCatalog.Inputs readInputs(Context ctx) {
        DiscoverCatalog.Inputs in = new DiscoverCatalog.Inputs();

        // Forges: the sign-in list says which exist;
        // ForgeConnections says who is signed in.
        Map<String, String> logins = new HashMap<>();
        try {
            for (ForgeConnections.Link link : ForgeConnections.signedIn(ctx)) {
                logins.put(link.forgeName, link.login);
            }
        } catch (Throwable ignored) { }
        for (SignInListActivity.RowData row : SignInListActivity.rows()) {
            DiscoverCatalog.ForgeInput f = new DiscoverCatalog.ForgeInput();
            f.name = row.title;
            String login = logins.get(row.title);
            f.login = login == null ? "" : login;
            in.forges.add(f);
        }

        // Providers: the sheet's connect test says what
        // can connect; the catalog's own entries carry
        // the initials for the letter tiles.
        Map<String, String> initialsByName = new HashMap<>();
        for (ProviderCatalog.Entry e : ProviderCatalog.allEntries()) {
            initialsByName.put(e.name, e.initials);
        }
        for (String[] pair : AddProviderSheet.connectable()) {
            DiscoverCatalog.ProviderOption opt =
                new DiscoverCatalog.ProviderOption();
            opt.name = pair[0];
            opt.presetId = pair[1];
            String ini = initialsByName.get(pair[0]);
            opt.initials = ini == null ? "" : ini;
            in.providerOptions.add(opt);
        }

        // Saved records: the built-in pool's record and
        // the ChatGPT accounts' records are set aside;
        // the pool and the accounts speak for themselves.
        in.builtinName = ProviderCatalog.HARNESS_NAME;
        try {
            HarnessStore.ensureServingRecord(ctx);
        } catch (Throwable ignored) { }
        in.harnessEnabled = ProviderSettings.harnessEnabled(ctx);
        String activeId = ProviderStore.activeId(ctx);
        in.activeRecordId = activeId == null ? "" : activeId;
        try {
            ProviderStore.Record serving = HarnessStore.servingRecord(ctx);
            in.harnessActive = serving != null
                && serving.id != null && serving.id.equals(in.activeRecordId);
        } catch (Throwable ignored) { }
        List<ProviderStore.Record> records = ProviderStore.list(ctx);
        for (ProviderStore.Record rec : records) {
            if (rec == null) continue;
            if (HarnessStore.isHarness(rec)) continue;
            if (ChatGptAccounts.isChatGptProvider(rec.id)) continue;
            DiscoverCatalog.RecordInput r = new DiscoverCatalog.RecordInput();
            r.id = rec.id == null ? "" : rec.id;
            r.presetId = rec.presetId == null ? "" : rec.presetId;
            r.name = rec.name == null ? "" : rec.name;
            r.host = hostOf(rec.baseUrl);
            in.records.add(r);
        }

        // ChatGPT accounts, through the core read the
        // accounts screen renders.
        try {
            JSONObject reply = new JSONObject(Core.nativeChatgptAccountsJson(
                ChatGptAccounts.storeJson(ctx)));
            JSONArray accounts = reply.optJSONArray("accounts");
            in.chatGptAccounts = accounts == null ? 0 : accounts.length();
            in.chatGptConnected = in.chatGptAccounts > 0;
        } catch (Throwable ignored) { }

        // MCP servers, the read the MCP screen renders.
        try {
            JSONObject root = new JSONObject(Core.nativeMcpServersJson());
            JSONArray servers = root.optJSONArray("servers");
            in.mcpServers = servers == null ? 0 : servers.length();
        } catch (Throwable ignored) { }

        // Telegram: the record the Telegram screen checks.
        try {
            in.telegramConnected =
                KeyVault.get(ctx, TelegramActivity.TOKEN_RECORD) != null;
        } catch (Throwable ignored) { }

        // Installed skills, the read the Skills screen
        // renders: name, description, pin state, source,
        // enabled.
        try {
            JSONObject catalog = new JSONObject(Core.nativeSkillsCatalogJson());
            JSONArray skills = catalog.optJSONArray("skills");
            if (skills != null) {
                for (int i = 0; i < skills.length(); i++) {
                    JSONObject s = skills.optJSONObject(i);
                    if (s == null) continue;
                    DiscoverCatalog.SkillInput sk =
                        new DiscoverCatalog.SkillInput();
                    sk.name = s.optString("name", "");
                    sk.description = s.optString("description", "");
                    sk.pinState = s.optString("state", "");
                    sk.source = s.optString("source", "");
                    sk.enabled = s.optBoolean("enabled", true);
                    in.skills.add(sk);
                }
            }
        } catch (Throwable ignored) { }

        return in;
    }

    /** The host line for a saved provider's row: the
     *  base URL without its scheme, the way the
     *  Providers screen's own rows read. */
    static String hostOf(String baseUrl) {
        if (baseUrl == null) return "";
        String h = baseUrl;
        int scheme = h.indexOf("://");
        if (scheme >= 0) h = h.substring(scheme + 3);
        return h;
    }
}

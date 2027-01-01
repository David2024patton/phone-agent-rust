package net.itak.phoneagent;

import java.util.List;

/**
 * Standalone tests for DiscoverCatalog, the pure
 * catalog decisions of the Discover surface (0.36.150).
 * No Android runtime is needed: compile this file
 * together with DiscoverCatalog.java and
 * DiscoverConfig.java and run it.
 *
 *   javac -d /tmp/dct DiscoverConfig.java \
 *       DiscoverCatalog.java DiscoverCatalogTest.java
 *   java -cp /tmp/dct net.itak.phoneagent.DiscoverCatalogTest
 *
 * The shapes pinned: the catalog holds only entries
 * the app can connect; the harness pool is one
 * built-in entry, never three rows; a saved record
 * marks its preset connected and the active record
 * marks it Active; saved records no catalog row claims
 * join Installed only; categories prune when empty;
 * skill badges come only from the store's pin states;
 * search matches name and description; the list page
 * order is alphabetical.
 */
public final class DiscoverCatalogTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    private static DiscoverCatalog.Entry byId(
            List<DiscoverCatalog.Entry> entries, String id) {
        for (DiscoverCatalog.Entry e : entries) {
            if (id.equals(e.id)) return e;
        }
        return null;
    }

    private static DiscoverCatalog.Entry byName(
            List<DiscoverCatalog.Entry> entries, String name) {
        for (DiscoverCatalog.Entry e : entries) {
            if (name.equals(e.name)) return e;
        }
        return null;
    }

    private static int countName(
            List<DiscoverCatalog.Entry> entries, String name) {
        int n = 0;
        for (DiscoverCatalog.Entry e : entries) {
            if (name.equals(e.name)) n++;
        }
        return n;
    }

    private static DiscoverCatalog.Inputs fixture() {
        DiscoverCatalog.Inputs in = new DiscoverCatalog.Inputs();
        in.builtinName = "Alpha83";
        in.harnessEnabled = true;
        in.harnessActive = true;
        in.activeRecordId = "p-openrouter";

        DiscoverCatalog.ForgeInput gh = new DiscoverCatalog.ForgeInput();
        gh.name = "GitHub";
        gh.login = "david2024patton";
        in.forges.add(gh);
        DiscoverCatalog.ForgeInput gl = new DiscoverCatalog.ForgeInput();
        gl.name = "GitLab";
        gl.login = "";
        in.forges.add(gl);

        String[][] opts = {
            {"AlphaFlux server door", "server-door", "A"},
            {"Custom endpoint", "custom", ""},
            {"OpenRouter", "openrouter", "O"},
            {"Ollama", "ollama", "O"},
            {"Ollama (local)", "ollama", "O"},
            {"Kilo", "harness", "K"},
            {"Pollinations", "harness", "P"},
        };
        for (String[] o : opts) {
            DiscoverCatalog.ProviderOption p =
                new DiscoverCatalog.ProviderOption();
            p.name = o[0];
            p.presetId = o[1];
            p.initials = o[2];
            in.providerOptions.add(p);
        }

        DiscoverCatalog.RecordInput rec =
            new DiscoverCatalog.RecordInput();
        rec.id = "p-openrouter";
        rec.presetId = "openrouter";
        rec.name = "My OpenRouter";
        rec.host = "openrouter.ai";
        in.records.add(rec);
        DiscoverCatalog.RecordInput extra =
            new DiscoverCatalog.RecordInput();
        extra.id = "p-custom-1";
        extra.presetId = "something-else";
        extra.name = "Garage server";
        extra.host = "192.168.1.50:8080";
        in.records.add(extra);

        in.chatGptConnected = true;
        in.chatGptAccounts = 2;
        in.mcpServers = 1;
        in.telegramConnected = false;

        DiscoverCatalog.SkillInput s1 = new DiscoverCatalog.SkillInput();
        s1.name = "pdf-maker";
        s1.description = "Makes PDFs.";
        s1.pinState = "needs_approval";
        s1.source = "user";
        s1.enabled = true;
        in.skills.add(s1);
        DiscoverCatalog.SkillInput s2 = new DiscoverCatalog.SkillInput();
        s2.name = "web-search";
        s2.description = "Searches the web.";
        s2.pinState = "built_in";
        s2.source = "built_in";
        s2.enabled = true;
        in.skills.add(s2);
        DiscoverCatalog.SkillInput s3 = new DiscoverCatalog.SkillInput();
        s3.name = "old-skill";
        s3.description = "Edited since approval.";
        s3.pinState = "changed";
        s3.source = "user";
        s3.enabled = false;
        in.skills.add(s3);

        DiscoverCatalog.ListingInput l1 =
            new DiscoverCatalog.ListingInput();
        l1.name = "pdf-maker";
        l1.description = "Makes PDFs.";
        l1.source = "store";
        l1.installed = true;
        l1.listingJson = "{}";
        l1.bundleUrl = "https://example.invalid/bundle";
        in.listings.add(l1);
        DiscoverCatalog.ListingInput l2 =
            new DiscoverCatalog.ListingInput();
        l2.name = "trip-planner";
        l2.description = "Plans trips.";
        l2.source = "store";
        l2.installed = false;
        l2.listingJson = "{}";
        l2.bundleUrl = "https://example.invalid/bundle2";
        in.listings.add(l2);
        return in;
    }

    public static void main(String[] args) {
        DiscoverCatalog.Catalog c = DiscoverCatalog.build(fixture());

        // The catalog: builtin + 4 providers + 2 forges
        // + chatgpt + mcp + telegram = 10.
        check("all count", c.connectorsAll.size() == 10);
        check("no kilo row", byName(c.connectorsAll, "Kilo") == null);
        check("no pollinations row",
            byName(c.connectorsAll, "Pollinations") == null);
        check("ollama once", countName(c.connectorsAll, "Ollama") == 1);
        check("no ollama local dupe",
            byName(c.connectorsAll, "Ollama (local)") == null);

        DiscoverCatalog.Entry builtin = byId(c.connectorsAll, "builtin");
        check("builtin present", builtin != null);
        check("builtin word active",
            DiscoverConfig.STATE_ACTIVE.equals(builtin.stateWord));
        check("builtin never plus",
            builtin.state == DiscoverCatalog.STATE_PRESENT);

        DiscoverCatalog.Entry or =
            byId(c.connectorsAll, "provider:openrouter");
        check("openrouter active",
            or.state == DiscoverCatalog.STATE_ACTIVE);
        check("openrouter record id", "p-openrouter".equals(or.recordId));
        DiscoverCatalog.Entry door =
            byId(c.connectorsAll, "provider:server-door");
        check("server door add",
            door.state == DiscoverCatalog.STATE_ADD);

        DiscoverCatalog.Entry gh = byId(c.connectorsAll, "forge:GitHub");
        check("github connected",
            gh.state == DiscoverCatalog.STATE_CONNECTED);
        DiscoverCatalog.Entry gl = byId(c.connectorsAll, "forge:GitLab");
        check("gitlab add", gl.state == DiscoverCatalog.STATE_ADD);
        check("github logo key", "logo:GitHub".equals(gh.logoKey));

        // Installed: builtin, openrouter (record face),
        // github (login line), chatgpt, mcp, extra record.
        check("installed count", c.connectorsInstalled.size() == 6);
        DiscoverCatalog.Entry orIn =
            byId(c.connectorsInstalled, "provider:openrouter");
        check("installed uses record name",
            "My OpenRouter".equals(orIn.name));
        check("installed uses record host",
            "openrouter.ai".equals(orIn.description));
        DiscoverCatalog.Entry ghIn =
            byId(c.connectorsInstalled, "forge:GitHub");
        check("installed forge shows login",
            "david2024patton".equals(ghIn.description));
        check("installed has no gitlab",
            byId(c.connectorsInstalled, "forge:GitLab") == null);
        check("installed has no telegram",
            byId(c.connectorsInstalled, "telegram") == null);
        DiscoverCatalog.Entry cg =
            byId(c.connectorsInstalled, "chatgpt");
        check("chatgpt accounts line",
            "2 accounts connected".equals(cg.description));
        DiscoverCatalog.Entry mcp = byId(c.connectorsInstalled, "mcp");
        check("mcp server line",
            "1 server connected".equals(mcp.description));
        DiscoverCatalog.Entry extra =
            byId(c.connectorsInstalled, "record:p-custom-1");
        check("extra record installed", extra != null);
        check("extra record not in all",
            byId(c.connectorsAll, "record:p-custom-1") == null);
        check("extra record connected state",
            extra.state == DiscoverCatalog.STATE_CONNECTED);

        // Categories: all five hold entries here.
        check("five categories", c.categories.size() == 5);
        check("models first",
            DiscoverConfig.CAT_MODELS.equals(c.categories.get(0).id));
        check("models hold builtin and providers",
            c.categories.get(0).entries.size() == 5);
        check("code holds forges",
            c.categories.get(1).entries.size() == 2);

        // Skills.
        check("skills installed count", c.skillsInstalled.size() == 3);
        DiscoverCatalog.Entry sk =
            byId(c.skillsInstalled, "skill:pdf-maker");
        check("skill installed state",
            sk.state == DiscoverCatalog.STATE_INSTALLED);
        check("needs approval badge",
            DiscoverConfig.BADGE_NEEDS_APPROVAL.equals(sk.badge));
        DiscoverCatalog.Entry sk2 =
            byId(c.skillsInstalled, "skill:web-search");
        check("built in skill no badge", sk2.badge == null);
        DiscoverCatalog.Entry sk3 =
            byId(c.skillsInstalled, "skill:old-skill");
        check("changed badge",
            DiscoverConfig.BADGE_CHANGED.equals(sk3.badge));
        check("disabled skill keeps flag", !sk3.enabled);

        check("skills all count", c.skillsAll.size() == 2);
        DiscoverCatalog.Entry li =
            byId(c.skillsAll, "listing:pdf-maker");
        check("listing installed",
            li.state == DiscoverCatalog.STATE_INSTALLED);
        DiscoverCatalog.Entry li2 =
            byId(c.skillsAll, "listing:trip-planner");
        check("listing add",
            li2.state == DiscoverCatalog.STATE_ADD);

        // Badge discipline, direct.
        check("approved no badge",
            DiscoverCatalog.badgeFor("approved") == null);
        check("built_in pin no badge",
            DiscoverCatalog.badgeFor("built_in") == null);
        check("empty no badge", DiscoverCatalog.badgeFor("") == null);
        check("null no badge", DiscoverCatalog.badgeFor(null) == null);

        // Search and order.
        check("search name",
            DiscoverCatalog.filter(c.connectorsAll, "git").size() == 2);
        check("search description",
            DiscoverCatalog.filter(c.connectorsAll, "telegram bot")
                .size() == 1);
        check("search empty query",
            DiscoverCatalog.filter(c.connectorsAll, "").size()
                == c.connectorsAll.size());
        check("search no match",
            DiscoverCatalog.filter(c.connectorsAll, "zzzz").isEmpty());
        List<DiscoverCatalog.Entry> alpha =
            DiscoverCatalog.alphabetical(c.connectorsAll);
        check("alphabetical first",
            "Alpha83".equals(alpha.get(0).name));
        check("alphabetical keeps size",
            alpha.size() == c.connectorsAll.size());
        boolean sorted = true;
        for (int i = 1; i < alpha.size(); i++) {
            if (alpha.get(i - 1).name.compareToIgnoreCase(
                    alpha.get(i).name) > 0) sorted = false;
        }
        check("alphabetical sorted", sorted);

        // Empty world: nothing is connected, but the
        // catalog doors still stand (the built-in, the
        // ChatGPT door, the MCP door, the Telegram
        // door), Installed holds the built-in alone,
        // and the code category prunes away.
        DiscoverCatalog.Catalog empty =
            DiscoverCatalog.build(new DiscoverCatalog.Inputs());
        check("empty all is the four doors",
            empty.connectorsAll.size() == 4);
        check("empty installed is builtin only",
            empty.connectorsInstalled.size() == 1);
        check("empty categories prune", empty.categories.size() == 4);
        check("empty skills", empty.skillsInstalled.isEmpty()
            && empty.skillsAll.isEmpty());
        DiscoverCatalog.Entry eb = empty.connectorsAll.get(0);
        check("empty builtin word off",
            DiscoverConfig.STATE_OFF.equals(eb.stateWord));

        // Built-in words: enabled and idle reads Built-in.
        DiscoverCatalog.Inputs idle = new DiscoverCatalog.Inputs();
        idle.harnessEnabled = true;
        idle.harnessActive = false;
        DiscoverCatalog.Catalog idleC = DiscoverCatalog.build(idle);
        check("idle builtin word",
            DiscoverConfig.STATE_BUILT_IN.equals(
                idleC.connectorsAll.get(0).stateWord));

        System.out.println("DiscoverCatalogTest: " + passed
            + " checks passed");
    }
}

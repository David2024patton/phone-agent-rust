package net.itak.phoneagent;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * The Discover catalog, generated from the app's real
 * registries (0.36.150). Pure Java: the Android side
 * (DiscoverState) reads the stores the existing screens
 * read and hands plain inputs in; this class decides
 * what the surface shows. No entry exists here that the
 * app cannot actually connect, install, or open today,
 * and every state word is computed from those reads,
 * never stored twice.
 *
 * The provider rows come from the Add provider sheet's
 * own connect test: DiscoverState passes the names that
 * resolve to a real connect form there, so a catalog
 * name with no working flow (a "Not built yet" slot)
 * never reaches this class. Kilo and Pollinations are
 * not rows: both resolve to the one built-in pool,
 * which is the single built-in entry here.
 *
 * Pinned by DiscoverCatalogTest.
 */
public final class DiscoverCatalog {
    private DiscoverCatalog() {}

    // Entry kinds.
    public static final int KIND_FORGE = 0;
    public static final int KIND_PROVIDER = 1;
    public static final int KIND_BUILTIN = 2;
    public static final int KIND_CHATGPT = 3;
    public static final int KIND_MCP = 4;
    public static final int KIND_TELEGRAM = 5;
    public static final int KIND_SKILL = 6;
    public static final int KIND_LISTING = 7;

    // Row states: what the row's right end shows.
    /** A plus button: the connect or install action. */
    public static final int STATE_ADD = 0;
    /** The word Connected. */
    public static final int STATE_CONNECTED = 1;
    /** The word Active (the serving provider). */
    public static final int STATE_ACTIVE = 2;
    /** The word Installed (skills and listings). */
    public static final int STATE_INSTALLED = 3;
    /** No plus; the state word says what it is
     *  (the built-in entry: Built-in, Active, or Off). */
    public static final int STATE_PRESENT = 4;

    /** One row of the surface. */
    public static final class Entry {
        public String id = "";
        public int kind;
        public String name = "";
        public String description = "";
        public String categoryId = "";
        /** "logo:<forge name>", "letter:<initials>", or
         *  "icon:<drawable name>"; DiscoverRows resolves
         *  it against the app's real assets. */
        public String logoKey = "";
        public int state = STATE_ADD;
        public String stateWord = "";
        /** A store-known badge (skills only), or null. */
        public String badge;
        /** Provider record backing this entry, or "". */
        public String recordId = "";
        public String presetId = "";
        /** Forge name for routing, or "". */
        public String targetKey = "";
        /** Skills: the enabled flag and source word. */
        public boolean enabled = true;
        public String source = "";
        /** Listings: the store payload for install. */
        public String listingJson = "";
        public String bundleUrl = "";
    }

    /** One category block of the Discover tab. */
    public static final class CategoryBlock {
        public String id = "";
        public String label = "";
        public final List<Entry> entries = new ArrayList<>();
    }

    /** The built catalog: every list the three tabs and
     *  the list page render, with real counts. */
    public static final class Catalog {
        public final List<Entry> connectorsAll = new ArrayList<>();
        public final List<Entry> connectorsInstalled = new ArrayList<>();
        public final List<CategoryBlock> categories = new ArrayList<>();
        public final List<Entry> skillsInstalled = new ArrayList<>();
        public final List<Entry> skillsAll = new ArrayList<>();
    }

    // ---- Plain inputs (DiscoverState fills these) ----

    public static final class ForgeInput {
        public String name = "";
        /** The signed-in login, or "" when signed out. */
        public String login = "";
    }

    public static final class ProviderOption {
        public String name = "";
        public String presetId = "";
        public String initials = "";
    }

    public static final class RecordInput {
        public String id = "";
        public String presetId = "";
        public String name = "";
        public String host = "";
    }

    public static final class SkillInput {
        public String name = "";
        public String description = "";
        /** The pin state word the store reports
         *  (built_in, approved, needs_approval, changed). */
        public String pinState = "";
        /** The source word (built_in, user, project). */
        public String source = "";
        public boolean enabled = true;
    }

    public static final class ListingInput {
        public String name = "";
        public String description = "";
        public String source = "";
        public boolean installed;
        public String listingJson = "";
        public String bundleUrl = "";
    }

    public static final class Inputs {
        public final List<ForgeInput> forges = new ArrayList<>();
        public final List<ProviderOption> providerOptions = new ArrayList<>();
        /** Saved provider records, harness and ChatGPT
         *  records already set aside by the reader. */
        public final List<RecordInput> records = new ArrayList<>();
        public String activeRecordId = "";
        public boolean chatGptConnected;
        public int chatGptAccounts;
        public int mcpServers;
        public boolean telegramConnected;
        public boolean harnessEnabled;
        public boolean harnessActive;
        public String builtinName = "";
        public final List<SkillInput> skills = new ArrayList<>();
        public final List<ListingInput> listings = new ArrayList<>();
    }

    // ---- The build ----

    public static Catalog build(Inputs in) {
        Catalog out = new Catalog();
        if (in == null) return out;

        // The built-in pool first: it ships with the app,
        // so it is always installed; its word is Active
        // when it serves, Built-in when on, Off when the
        // user turned it off on the Providers screen.
        Entry builtin = new Entry();
        builtin.id = "builtin";
        builtin.kind = KIND_BUILTIN;
        builtin.name = in.builtinName == null || in.builtinName.isEmpty()
            ? "Alpha83" : in.builtinName;
        builtin.description = DiscoverConfig.descriptionOf("builtin");
        builtin.categoryId = DiscoverConfig.categoryOf("builtin");
        builtin.logoKey = "letter:" + initialsOf(builtin.name);
        builtin.state = STATE_PRESENT;
        builtin.stateWord = in.harnessActive
            ? DiscoverConfig.STATE_ACTIVE
            : in.harnessEnabled ? DiscoverConfig.STATE_BUILT_IN
                : DiscoverConfig.STATE_OFF;
        out.connectorsAll.add(builtin);
        out.connectorsInstalled.add(builtin);

        // Providers: one row per preset the sheet can
        // connect, first name per preset wins, the
        // harness preset skipped (the built-in above is
        // that pool). A saved record with the same
        // preset marks the row connected, and the
        // active record marks it Active.
        Set<String> seenPresets = new HashSet<>();
        Set<String> matchedRecords = new HashSet<>();
        for (ProviderOption opt : in.providerOptions) {
            if (opt == null || opt.presetId == null
                || opt.presetId.isEmpty()) continue;
            if ("harness".equals(opt.presetId)) continue;
            if (!seenPresets.add(opt.presetId)) continue;
            Entry e = new Entry();
            e.id = "provider:" + opt.presetId;
            e.kind = KIND_PROVIDER;
            e.name = opt.name == null ? "" : opt.name;
            e.presetId = opt.presetId;
            e.description = DiscoverConfig.descriptionOf(e.id);
            e.categoryId = DiscoverConfig.categoryOf(e.id);
            e.logoKey = "letter:" + (opt.initials == null
                || opt.initials.isEmpty()
                ? initialsOf(e.name) : opt.initials);
            RecordInput rec = firstRecord(in.records, opt.presetId);
            if (rec != null) {
                matchedRecords.add(rec.id);
                e.recordId = rec.id;
                if (rec.id.equals(in.activeRecordId)) {
                    e.state = STATE_ACTIVE;
                    e.stateWord = DiscoverConfig.STATE_ACTIVE;
                } else {
                    e.state = STATE_CONNECTED;
                    e.stateWord = DiscoverConfig.STATE_CONNECTED;
                }
                out.connectorsInstalled.add(installedCopy(e, rec));
            }
            out.connectorsAll.add(e);
        }

        // Forges, in sign-in list order.
        for (ForgeInput f : in.forges) {
            if (f == null || f.name == null || f.name.isEmpty()) continue;
            Entry e = new Entry();
            e.id = "forge:" + f.name;
            e.kind = KIND_FORGE;
            e.name = f.name;
            e.targetKey = f.name;
            e.description = DiscoverConfig.descriptionOf(e.id);
            e.categoryId = DiscoverConfig.categoryOf(e.id);
            e.logoKey = "logo:" + f.name;
            if (f.login != null && !f.login.isEmpty()) {
                e.state = STATE_CONNECTED;
                e.stateWord = DiscoverConfig.STATE_CONNECTED;
                Entry copy = copyOf(e);
                copy.description = f.login;
                out.connectorsInstalled.add(copy);
            }
            out.connectorsAll.add(e);
        }

        // ChatGPT subscription accounts.
        Entry chatgpt = new Entry();
        chatgpt.id = "chatgpt";
        chatgpt.kind = KIND_CHATGPT;
        chatgpt.name = "ChatGPT";
        chatgpt.description = DiscoverConfig.descriptionOf("chatgpt");
        chatgpt.categoryId = DiscoverConfig.categoryOf("chatgpt");
        chatgpt.logoKey = "letter:C";
        if (in.chatGptConnected) {
            chatgpt.state = STATE_CONNECTED;
            chatgpt.stateWord = DiscoverConfig.STATE_CONNECTED;
            Entry copy = copyOf(chatgpt);
            copy.description = in.chatGptAccounts == 1
                ? "1 account connected"
                : in.chatGptAccounts + " accounts connected";
            out.connectorsInstalled.add(copy);
        }
        out.connectorsAll.add(chatgpt);

        // MCP servers.
        Entry mcp = new Entry();
        mcp.id = "mcp";
        mcp.kind = KIND_MCP;
        mcp.name = "MCP servers";
        mcp.description = DiscoverConfig.descriptionOf("mcp");
        mcp.categoryId = DiscoverConfig.categoryOf("mcp");
        mcp.logoKey = "icon:router";
        if (in.mcpServers > 0) {
            mcp.state = STATE_CONNECTED;
            mcp.stateWord = DiscoverConfig.STATE_CONNECTED;
            Entry copy = copyOf(mcp);
            copy.description = in.mcpServers == 1
                ? "1 server connected"
                : in.mcpServers + " servers connected";
            out.connectorsInstalled.add(copy);
        }
        out.connectorsAll.add(mcp);

        // Telegram.
        Entry telegram = new Entry();
        telegram.id = "telegram";
        telegram.kind = KIND_TELEGRAM;
        telegram.name = "Telegram";
        telegram.description = DiscoverConfig.descriptionOf("telegram");
        telegram.categoryId = DiscoverConfig.categoryOf("telegram");
        telegram.logoKey = "icon:plane";
        if (in.telegramConnected) {
            telegram.state = STATE_CONNECTED;
            telegram.stateWord = DiscoverConfig.STATE_CONNECTED;
            out.connectorsInstalled.add(copyOf(telegram));
        }
        out.connectorsAll.add(telegram);

        // Saved records no catalog row claims (a custom
        // endpoint under the user's own name, say): they
        // are installed things, so they join Installed
        // with their own name and host line. They never
        // join All; All is the catalog.
        for (RecordInput rec : in.records) {
            if (rec == null || matchedRecords.contains(rec.id)) continue;
            Entry e = new Entry();
            e.id = "record:" + rec.id;
            e.kind = KIND_PROVIDER;
            e.name = rec.name == null ? "" : rec.name;
            e.presetId = rec.presetId == null ? "" : rec.presetId;
            e.recordId = rec.id;
            e.description = rec.host == null || rec.host.isEmpty()
                ? DiscoverConfig.descriptionOf("provider:custom")
                : rec.host;
            e.categoryId = DiscoverConfig.categoryOf("provider:custom");
            e.logoKey = "letter:" + initialsOf(e.name);
            if (rec.id.equals(in.activeRecordId)) {
                e.state = STATE_ACTIVE;
                e.stateWord = DiscoverConfig.STATE_ACTIVE;
            } else {
                e.state = STATE_CONNECTED;
                e.stateWord = DiscoverConfig.STATE_CONNECTED;
            }
            out.connectorsInstalled.add(e);
        }

        // Categories for the Discover tab, in config
        // order, empties pruned.
        for (java.util.Map.Entry<String, String> cat
                : DiscoverConfig.categories().entrySet()) {
            CategoryBlock block = new CategoryBlock();
            block.id = cat.getKey();
            block.label = cat.getValue();
            for (Entry e : out.connectorsAll) {
                if (block.id.equals(e.categoryId)) block.entries.add(e);
            }
            if (!block.entries.isEmpty()) out.categories.add(block);
        }

        // Skills: the installed registry first.
        for (SkillInput s : in.skills) {
            if (s == null || s.name == null || s.name.isEmpty()) continue;
            Entry e = new Entry();
            e.id = "skill:" + s.name;
            e.kind = KIND_SKILL;
            e.name = s.name;
            e.description = s.description == null ? "" : s.description;
            e.logoKey = "icon:file";
            e.state = STATE_INSTALLED;
            e.stateWord = DiscoverConfig.STATE_INSTALLED;
            e.enabled = s.enabled;
            e.source = s.source == null ? "" : s.source;
            e.badge = badgeFor(s.pinState);
            out.skillsInstalled.add(e);
        }

        // Then the marketplace listings, the store's own
        // installed flag deciding the row state.
        for (ListingInput l : in.listings) {
            if (l == null || l.name == null || l.name.isEmpty()) continue;
            Entry e = new Entry();
            e.id = "listing:" + l.name;
            e.kind = KIND_LISTING;
            e.name = l.name;
            e.description = l.description == null ? "" : l.description;
            e.logoKey = "icon:file";
            e.source = l.source == null ? "" : l.source;
            e.listingJson = l.listingJson == null ? "" : l.listingJson;
            e.bundleUrl = l.bundleUrl == null ? "" : l.bundleUrl;
            if (l.installed) {
                e.state = STATE_INSTALLED;
                e.stateWord = DiscoverConfig.STATE_INSTALLED;
            }
            out.skillsAll.add(e);
        }

        return out;
    }

    /** The only badges the surface shows: the two pin
     *  states where the store itself says the skill
     *  needs the owner's eye. Anything else is no badge. */
    public static String badgeFor(String pinState) {
        if ("needs_approval".equals(pinState)) {
            return DiscoverConfig.BADGE_NEEDS_APPROVAL;
        }
        if ("changed".equals(pinState)) {
            return DiscoverConfig.BADGE_CHANGED;
        }
        return null;
    }

    /** Search: a row matches when its name or its
     *  description carries the query, case-insensitive.
     *  An empty query matches everything. */
    public static boolean matches(Entry e, String query) {
        if (query == null || query.trim().isEmpty()) return true;
        if (e == null) return false;
        String q = query.trim().toLowerCase();
        return (e.name != null && e.name.toLowerCase().contains(q))
            || (e.description != null
                && e.description.toLowerCase().contains(q));
    }

    public static List<Entry> filter(List<Entry> entries, String query) {
        List<Entry> out = new ArrayList<>();
        if (entries == null) return out;
        for (Entry e : entries) {
            if (matches(e, query)) out.add(e);
        }
        return out;
    }

    /** The full-list page order: alphabetical by name,
     *  case-insensitive. Returns a new list. */
    public static List<Entry> alphabetical(List<Entry> entries) {
        List<Entry> out = new ArrayList<>();
        if (entries != null) out.addAll(entries);
        Collections.sort(out, new Comparator<Entry>() {
            @Override public int compare(Entry a, Entry b) {
                String an = a.name == null ? "" : a.name;
                String bn = b.name == null ? "" : b.name;
                return an.compareToIgnoreCase(bn);
            }
        });
        return out;
    }

    // ---- Small helpers ----

    private static RecordInput firstRecord(List<RecordInput> records,
                                           String presetId) {
        if (records == null) return null;
        for (RecordInput r : records) {
            if (r != null && presetId.equals(r.presetId)) return r;
        }
        return null;
    }

    /** The Installed copy of a connected provider row:
     *  the record's own name and host line, since the
     *  user may have renamed it. */
    private static Entry installedCopy(Entry e, RecordInput rec) {
        Entry copy = copyOf(e);
        if (rec.name != null && !rec.name.isEmpty()) copy.name = rec.name;
        if (rec.host != null && !rec.host.isEmpty()) {
            copy.description = rec.host;
        }
        return copy;
    }

    private static Entry copyOf(Entry e) {
        Entry c = new Entry();
        c.id = e.id;
        c.kind = e.kind;
        c.name = e.name;
        c.description = e.description;
        c.categoryId = e.categoryId;
        c.logoKey = e.logoKey;
        c.state = e.state;
        c.stateWord = e.stateWord;
        c.badge = e.badge;
        c.recordId = e.recordId;
        c.presetId = e.presetId;
        c.targetKey = e.targetKey;
        c.enabled = e.enabled;
        c.source = e.source;
        c.listingJson = e.listingJson;
        c.bundleUrl = e.bundleUrl;
        return c;
    }

    private static String initialsOf(String name) {
        if (name == null || name.isEmpty()) return "?";
        return name.substring(0, 1).toUpperCase();
    }
}

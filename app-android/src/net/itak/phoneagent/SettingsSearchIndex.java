package net.itak.phoneagent;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The deep settings search index (KG40, 0.36.96): every
 * page the settings list opens, plus the controls inside
 * the pages that declare them, in the original's shape
 * (SettingsNavigation's allSettingsEntries: each page,
 * then each setting inside one).
 *
 * The index is built from the same data the pages render,
 * never from a hand-kept copy that can drift:
 *
 * - Page entries come from SettingsActivity's own section
 *   data, handed over by {@link #addPageEntries}: each
 *   row's title, subtitle, page key, and open action are
 *   read off the row as built.
 * - Tool entries are derived from the three tool settings
 *   sheets the core hands over (the chat tools sheet
 *   ToolsActivity renders, the workspace tools sheet, and
 *   the settings tools sheet): each tool's title and
 *   description in the sheet become one control entry
 *   whose anchor is that title, the very string the page
 *   renders on the row, inside the family group the page
 *   heads the card with.
 * - Voice entries are declared by VoiceActivity beside
 *   its cards ({@code VoiceActivity.SEARCH_ENTRIES}),
 *   from the same label constants its rows render.
 *
 * Matching is the settings list's own shape (trimmed,
 * case-insensitive substring) widened to the fields a
 * control entry carries: title, description, page title,
 * and within labels. Results keep index order except that
 * a control entry ranks above its own page entry, as in
 * the original, so searching for a control lands on the
 * control.
 *
 * The config (the deep index switch and the landing
 * values) comes from the named settings through
 * Core.nativeSettingsSearchConfigJson. Diagnostics and
 * pulses carry event names and counts only: a query is
 * user content and never rides either channel.
 */
public final class SettingsSearchIndex {

    /** The config the index and the landing run on. */
    public static final class Config {
        public final boolean enabled;
        public final long highlightMs;
        public final int scrollMarginDp;
        public final int highlightAlphaPercent;
        public final int settleAttempts;

        Config(boolean enabled, long highlightMs, int scrollMarginDp,
                int highlightAlphaPercent, int settleAttempts) {
            this.enabled = enabled;
            this.highlightMs = highlightMs;
            this.scrollMarginDp = scrollMarginDp;
            this.highlightAlphaPercent = highlightAlphaPercent;
            this.settleAttempts = settleAttempts;
        }

        /** The shipped defaults, used only when the core
         *  reply cannot be read; the values mirror the
         *  01-config defaults so a broken read degrades to
         *  the same behavior, and the failure is on diag. */
        static Config fallback() {
            return new Config(true, 2600, 72, 55, 8);
        }
    }

    private static Config cachedConfig;

    /** The current config, read once per process. */
    public static Config config() {
        if (cachedConfig != null) return cachedConfig;
        try {
            String json = Core.nativeSettingsSearchConfigJson();
            JSONObject o = new JSONObject(json);
            cachedConfig = new Config(
                o.optBoolean("enabled", true),
                o.optLong("highlight_ms", 2600),
                o.optInt("scroll_margin_dp", 72),
                o.optInt("highlight_alpha_percent", 55),
                o.optInt("settle_attempts", 8));
        } catch (Throwable t) {
            Core.nativeDiag("settings search: config read failed ("
                + t.getClass().getSimpleName() + ")");
            cachedConfig = Config.fallback();
        }
        return cachedConfig;
    }

    private final List<SettingsDestination> entries =
        new ArrayList<>();

    /** Add page entries built from SettingsActivity's own
     *  rows. Called once per index build, with the rows as
     *  built, so a renamed row renames its entry. */
    public void addPageEntries(List<SettingsDestination> pages) {
        entries.addAll(pages);
    }

    /** Add the tool control entries, derived from the
     *  three tool settings sheets. A sheet that cannot be
     *  read contributes nothing and says so on diag, the
     *  pages' own failure shape. */
    public void addToolEntries() {
        addToolSheet(loadJson(() -> Core.nativeToolSettingsJson(),
            "chat tools"), SettingsDestination.PAGE_TOOLS,
            ToolsActivity.MASTER_TITLE,
            ToolsActivity.MASTER_TITLE);
        addToolSheet(loadJson(() -> Core.nativeWorkspaceSettingsJson(),
            "workspace tools"), SettingsDestination.PAGE_TOOLS,
            ToolsActivity.MASTER_TITLE,
            ToolsActivity.WS_MASTER_TITLE);
        addToolSheet(loadJson(
            () -> Core.nativeSettingsToolsSettingsJson(),
            "settings tools"), SettingsDestination.PAGE_TOOLS,
            ToolsActivity.MASTER_TITLE,
            ToolsActivity.ST_MASTER_TITLE);
        // The Web reading group on the same page: its two
        // fields are controls the page renders under that
        // group title, so they are entries with that group
        // as their within, anchored on their field lines.
        List<String> web = new ArrayList<>();
        web.add(ToolsActivity.WEB_GROUP_TITLE);
        entries.add(SettingsDestination.controlEntry(
            ToolsActivity.WEB_GROUP_TITLE,
            ToolsActivity.ENDPOINT_LINE,
            SettingsDestination.PAGE_TOOLS,
            ToolsActivity.MASTER_TITLE,
            ToolsActivity.WEB_GROUP_TITLE, web));
    }

    private interface JsonDoor {
        String get() throws Exception;
    }

    private JSONObject loadJson(JsonDoor door, String what) {
        try {
            String json = door.get();
            if (json == null || json.isEmpty()) return null;
            return new JSONObject(json);
        } catch (Throwable t) {
            Core.nativeDiag("settings search: " + what
                + " sheet read failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    private void addToolSheet(JSONObject sheet, String page,
            String pageTitle, String groupTitle) {
        if (sheet == null) return;
        JSONArray tools = sheet.optJSONArray("tools");
        if (tools == null) return;
        List<String> within = new ArrayList<>();
        within.add(groupTitle);
        for (int i = 0; i < tools.length(); i++) {
            JSONObject tool = tools.optJSONObject(i);
            if (tool == null) continue;
            String title = tool.optString("title", "");
            if (title.isEmpty()) {
                title = tool.optString("name", "");
            }
            if (title.isEmpty()) continue;
            entries.add(SettingsDestination.controlEntry(
                title, tool.optString("description", ""),
                page, pageTitle, title, within));
        }
    }

    /** Add a page's own declared control entries. */
    public void addDeclaredEntries(SettingsDestination[] declared) {
        if (declared == null) return;
        for (SettingsDestination d : declared) {
            if (d != null) entries.add(d);
        }
    }

    /** Build the whole index. Page entries must be added
     *  first by the caller (they come from the caller's own
     *  rows); this adds the derived and declared controls. */
    public static SettingsSearchIndex build(
            List<SettingsDestination> pages) {
        SettingsSearchIndex index = new SettingsSearchIndex();
        index.addPageEntries(pages);
        index.addToolEntries();
        index.addDeclaredEntries(VoiceActivity.SEARCH_ENTRIES);
        Core.nativeDiag("settings search: index built, "
            + index.entries.size() + " entries");
        return index;
    }

    /** The entries matching a query: index order, except a
     *  control entry ranks above its own page entry when
     *  both match, as in the original. An empty query
     *  returns nothing (the caller renders its full list
     *  for an empty query, as today). */
    public List<SettingsDestination> search(String query) {
        List<SettingsDestination> out = new ArrayList<>();
        String q = query == null ? "" : query.trim();
        if (q.isEmpty()) return out;
        List<SettingsDestination> controls = new ArrayList<>();
        List<SettingsDestination> pages = new ArrayList<>();
        for (SettingsDestination e : entries) {
            if (!e.matches(q)) continue;
            if (e.primary) {
                pages.add(e);
            } else {
                controls.add(e);
            }
        }
        // A page steps aside when one of its own controls
        // matched, the original's rule.
        List<SettingsDestination> keptPages = new ArrayList<>();
        for (SettingsDestination p : pages) {
            boolean shadowed = false;
            for (SettingsDestination c : controls) {
                if (c.page.equals(p.page)) {
                    shadowed = true;
                    break;
                }
            }
            if (!shadowed) keptPages.add(p);
        }
        out.addAll(controls);
        out.addAll(keptPages);
        return out;
    }

    /** Entry count, for diagnostics and tests of the build. */
    public int size() {
        return entries.size();
    }
}

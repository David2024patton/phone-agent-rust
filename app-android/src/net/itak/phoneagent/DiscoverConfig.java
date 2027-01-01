package net.itak.phoneagent;

import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Named config for the Discover surface (0.36.150): the
 * tab words, the page titles and subtitles, the category
 * list and order, which category each catalog entry
 * belongs to, and the one-line plain description each
 * entry carries. Nothing about the surface's wording or
 * grouping lives anywhere else.
 *
 * The catalog itself is NOT config: DiscoverCatalog
 * generates the entries from the app's real registries
 * (the provider rows are the names the Add provider
 * sheet can actually connect, the forges are the sign-in
 * list, the skills are the store's own reads). This file
 * only names how those real entries are presented.
 *
 * Pure Java on purpose: DiscoverCatalogTest pins the
 * catalog decisions against this config with no Android
 * runtime.
 */
public final class DiscoverConfig {
    private DiscoverConfig() {}

    // ---- Surface words ----

    public static final String SURFACE_TITLE = "Discover";
    public static final String TAB_DISCOVER = "Discover";
    public static final String TAB_CONNECTORS = "Connectors";
    public static final String TAB_SKILLS = "Skills";

    public static final String CONNECTORS_TITLE = "Connectors";
    public static final String CONNECTORS_SUBTITLE =
        "Connect your accounts and services so your Pros "
        + "can do more with them.";

    public static final String SKILLS_TITLE = "Skills";
    public static final String SKILLS_SUBTITLE =
        "Skills teach your Pros new jobs. Add one from the "
        + "catalog, or make your own.";

    public static final String SEARCH_HINT = "Search";
    public static final String ALL_TITLE = "All";
    public static final String INSTALLED_HEADING = "Installed";
    public static final String ALL_HEADING = "All";

    public static final String STATE_CONNECTED = "Connected";
    public static final String STATE_ACTIVE = "Active";
    public static final String STATE_INSTALLED = "Installed";
    public static final String STATE_BUILT_IN = "Built-in";
    public static final String STATE_OFF = "Off";

    public static final String BADGE_NEEDS_APPROVAL = "Needs approval";
    public static final String BADGE_CHANGED = "Changed since approval";

    /** The marketplace door is not set up on this install. */
    public static final String SKILLS_NO_CATALOG =
        "No skill catalog is set up yet. The catalog door "
        + "lives in Settings, under Skills.";

    /** The catalog door answered but could not be read. */
    public static final String SKILLS_CATALOG_FAILED =
        "The skill catalog could not be loaded. Check the "
        + "connection and reopen this tab.";

    public static final String LOADING = "Loading...";
    public static final String NO_MATCHES = "Nothing matches that search.";

    // ---- The create door on the Skills tab ----

    public static final String CREATE_WITH_ASSISTANT = "Create with the assistant";
    public static final String CREATE_WITH_ASSISTANT_SUB =
        "Describe the goal and a Pro writes the skill for you.";
    public static final String CREATE_MANUALLY = "Create manually";
    public static final String CREATE_MANUALLY_SUB =
        "Write the skill yourself in the editor.";
    public static final String CREATE_GOAL_HINT =
        "What should the skill do?";
    public static final String CREATE_GOAL_TITLE = "Create a skill";

    /** The run text the assistant-create door opens a chat
     *  with. The %s is the goal the user described. The
     *  agent-authored road (the skill tools) does the
     *  writing; the skill lands live in the library. */
    public static final String CREATE_SKILL_RUN_TEXT =
        "Create a skill for me. It should do this: %s. "
        + "Write it with the skill tools so it lands in "
        + "my skill library, ready to use.";

    // ---- Categories (Discover tab) ----
    //
    // In the spirit of the reference's plain category
    // labels, pruned to the categories that hold at
    // least one real entry; DiscoverCatalog drops any
    // category left empty, so this list is the ceiling,
    // never a promise.

    public static final String CAT_MODELS = "models";
    public static final String CAT_CODE = "code";
    public static final String CAT_ACCOUNTS = "accounts";
    public static final String CAT_TOOLS = "tools";
    public static final String CAT_MESSAGING = "messaging";

    /** Category id to label, in display order. */
    public static Map<String, String> categories() {
        Map<String, String> out = new LinkedHashMap<>();
        out.put(CAT_MODELS, "Models and endpoints");
        out.put(CAT_CODE, "Code hosts");
        out.put(CAT_ACCOUNTS, "Accounts");
        out.put(CAT_TOOLS, "Tools and servers");
        out.put(CAT_MESSAGING, "Messaging");
        return out;
    }

    // ---- Entry presentation ----
    //
    // Keyed by the entry keys DiscoverCatalog builds:
    // "provider:<presetId>", "forge:<name>", and the
    // fixed keys "builtin", "chatgpt", "mcp", "telegram".

    public static String categoryOf(String entryKey) {
        if (entryKey == null) return CAT_MODELS;
        if (entryKey.startsWith("forge:")) return CAT_CODE;
        if ("chatgpt".equals(entryKey)) return CAT_ACCOUNTS;
        if ("mcp".equals(entryKey)) return CAT_TOOLS;
        if ("telegram".equals(entryKey)) return CAT_MESSAGING;
        return CAT_MODELS;
    }

    /** The one-line plain description for an entry key,
     *  or "" when the key has no written line (the row
     *  then shows its state line only). */
    public static String descriptionOf(String entryKey) {
        if (entryKey == null) return "";
        switch (entryKey) {
            case "builtin":
                return "The built-in free model pool. "
                    + "No key needed.";
            case "chatgpt":
                return "Use your ChatGPT subscription "
                    + "as a model door.";
            case "mcp":
                return "Servers that lend their tools "
                    + "to your agent.";
            case "telegram":
                return "Talk to your agent through a "
                    + "Telegram bot you control.";
            case "provider:server-door":
                return "AlphaFlux's own model door, "
                    + "run on our servers.";
            case "provider:my-server":
                return "Your own computer at home, "
                    + "working as a model door.";
            case "provider:custom":
                return "Any endpoint that speaks the "
                    + "standard chat format.";
            case "provider:openrouter":
                return "One key opens models from many "
                    + "makers.";
            case "provider:anthropic":
                return "Claude models, straight from "
                    + "Anthropic.";
            case "provider:gemini":
                return "Google's Gemini models, straight "
                    + "from Google.";
            case "provider:openai":
                return "OpenAI's models, straight from "
                    + "OpenAI.";
            case "provider:groq":
                return "Fast hosted models on Groq's "
                    + "hardware.";
            case "provider:deepseek":
                return "DeepSeek's models, straight from "
                    + "DeepSeek.";
            case "provider:together":
                return "Open models hosted by Together.";
            case "provider:mistral":
                return "Mistral's models, straight from "
                    + "Mistral.";
            case "provider:ollama":
                return "Models running on your own "
                    + "machine with Ollama.";
            case "provider:lmstudio":
                return "Models running on your own "
                    + "machine with LM Studio.";
            case "forge:GitHub":
                return "Your repos, issues, and code, "
                    + "in your chats.";
            case "forge:GitLab":
                return "Your GitLab projects and issues, "
                    + "in your chats.";
            case "forge:Forgejo":
                return "Your Forgejo repos and issues, "
                    + "in your chats.";
            case "forge:Bitbucket":
                return "Your Bitbucket repos, in your "
                    + "chats.";
            case "forge:Azure DevOps":
                return "Your Azure DevOps projects, in "
                    + "your chats.";
            case "forge:SourceHut":
                return "Your SourceHut repos, in your "
                    + "chats.";
            default:
                return "";
        }
    }
}

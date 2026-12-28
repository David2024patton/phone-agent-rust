package net.itak.phoneagent;

import java.util.ArrayList;
import java.util.List;

/**
 * The provider catalog, as named config data in one place. Every
 * provider name, subline kind, model count, and badge the provider
 * screens and the Add provider sheet render comes from here, never
 * from literals scattered through the UI files. Counts are data:
 * the sheet search hint and the All providers sublines are computed
 * from these entries, so adding a provider here updates them all.
 */
public final class ProviderCatalog {
    private ProviderCatalog() {}

    // Subline kinds: what a catalog row says under its name.
    public static final int KIND_KEY = 0;
    public static final int KIND_LOCAL = 1;
    public static final int KIND_COUNT = 2;
    public static final int KIND_CUSTOM = 3;
    public static final int KIND_FREE = 4;

    /** One catalog row. */
    public static final class Entry {
        public final String name;
        public final String initials;
        public final int kind;
        public final int modelCount;
        public final boolean isNew;

        Entry(String name, String initials, int kind,
              int modelCount, boolean isNew) {
            this.name = name;
            this.initials = initials;
            this.kind = kind;
            this.modelCount = modelCount;
            this.isNew = isNew;
        }

        /** The row subline, derived from the kind and the count. */
        public String subline() {
            switch (kind) {
                case KIND_LOCAL:
                    return "Runs locally without a key";
                case KIND_COUNT:
                    return modelCount + (modelCount == 1
                        ? " model" : " models");
                case KIND_CUSTOM:
                    return "Connect any compatible API or local server";
                case KIND_FREE:
                    return "Free \u00B7 no key needed";
                case KIND_KEY:
                default:
                    return "API key required";
            }
        }
    }

    // The built-in provider shown on the Providers list screen.
    // Only its name lives here. Its counts and Active word are
    // NOT catalog data (U7): they come live from the core card
    // decision over the real serving pool, through
    // HarnessStore.cardJson, so the card can never claim models
    // or a serving state the provider does not have.
    public static final String HARNESS_NAME = "Alpha83";
    public static final boolean HARNESS_BUILT_IN = true;

    /** Status line for the built-in provider card, formatted
     *  from live counts the core card decision computed. */
    public static String harnessStatus(int enabledModels,
                                       int totalModels,
                                       boolean active) {
        StringBuilder sb = new StringBuilder();
        if (HARNESS_BUILT_IN) sb.append("Built-in \u00B7 ");
        sb.append(enabledModels).append('/').append(totalModels);
        sb.append(totalModels == 1 ? " model" : " models");
        if (active) sb.append(" \u00B7 Active");
        return sb.toString();
    }

    /** Sheet step 1, first block: the featured rows, in order. */
    public static List<Entry> featured() {
        List<Entry> out = new ArrayList<>();
        out.add(new Entry("AlphaFlux server door", "A", KIND_KEY, 0, false));
        out.add(new Entry("A2Agent", "A", KIND_KEY, 0, true));
        out.add(new Entry("Custom endpoint", "", KIND_CUSTOM, 0, false));
        out.add(new Entry("Kilo", "K", KIND_FREE, 0, false));
        out.add(new Entry("Pollinations", "P", KIND_FREE, 0, false));
        return out;
    }

    /** Sheet step 1, Popular section, in captured order. */
    public static List<Entry> popular() {
        List<Entry> out = new ArrayList<>();
        out.add(new Entry("OpenRouter", "O", KIND_KEY, 0, false));
        out.add(new Entry("Anthropic", "A", KIND_KEY, 0, false));
        out.add(new Entry("Gemini", "G", KIND_KEY, 0, false));
        out.add(new Entry("OpenAI", "O", KIND_KEY, 0, false));
        out.add(new Entry("OpenAI (Responses)", "O", KIND_KEY, 0, false));
        out.add(new Entry("Groq", "G", KIND_KEY, 0, false));
        out.add(new Entry("DeepSeek", "D", KIND_KEY, 0, false));
        out.add(new Entry("Together", "T", KIND_KEY, 0, false));
        out.add(new Entry("Mistral", "M", KIND_KEY, 0, false));
        out.add(new Entry("Ollama", "O", KIND_LOCAL, 0, false));
        out.add(new Entry("LM Studio", "LS", KIND_LOCAL, 0, false));
        return out;
    }

    /** Sheet step 1, All providers section, in captured order. */
    public static List<Entry> allProviders() {
        List<Entry> out = new ArrayList<>();
        out.add(new Entry("302.AI", "3", KIND_COUNT, 134, false));
        out.add(new Entry("50X", "5", KIND_COUNT, 1, false));
        out.add(new Entry("Abacus", "A", KIND_COUNT, 86, false));
        out.add(new Entry("AbliteratedLLM", "A", KIND_COUNT, 16, false));
        out.add(new Entry("abliteration.ai", "A", KIND_COUNT, 5, false));
        out.add(new Entry("above.dev", "A", KIND_COUNT, 10, false));
        return out;
    }

    /** Every catalog entry, featured first, each name once. */
    public static List<Entry> allEntries() {
        List<Entry> out = new ArrayList<>();
        out.addAll(featured());
        out.addAll(popular());
        out.addAll(allProviders());
        return out;
    }

    /** Live catalog size, for the sheet search hint. */
    public static int totalCount() {
        return allEntries().size();
    }
}

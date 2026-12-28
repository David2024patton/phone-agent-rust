package net.itak.phoneagent;

/**
 * One model the first-run chooser offers, exactly as the Rust core
 * describes it in the chooser JSON. The fit verdict and the
 * recommended flag are computed in Rust; Java only renders them.
 *
 * The provider facts (provider name, context window, capability
 * flags, rate line) are filled in by ModelCatalog from the real
 * provider that serves the entry, so the model picker can render
 * the reference subtitle, chips, and rate lines from data instead
 * of inventing them. A capability flag is true only when this
 * build honestly supports it for the model; an empty rate line
 * means the provider has no rate limit to report, and renderers
 * must omit the line rather than print a placeholder.
 */
public final class ModelEntry {
    public final String id;
    public final String title;
    public final String blurb;
    /** Plain typing-speed line for the card, from the Rust catalog. */
    public final String speedLine;
    public final String url;
    public final String fileName;
    public final long bytes;
    public final String sizeText;
    /** Rust fit verdict: "comfort", "tight", or "toobig". */
    public final String fit;
    public final boolean recommended;
    /** Display name of the provider serving this model. */
    public final String providerName;
    /** Context window the provider runs this model with, in tokens. */
    public final int contextTokens;
    /** True only when the provider reports hidden thinking for it. */
    public final boolean supportsThinking;
    /** True only when this build wires tool calling to the model. */
    public final boolean supportsTools;
    /** True only when this build wires image input to the model. */
    public final boolean supportsImages;
    /** Provider rate line, or empty when there is no rate limit. */
    public final String rateLine;
    /**
     * Companion (mmproj) file facts for a multimodal pair, from
     * the library rows: the companion download address, its file
     * name and exact byte count. Empty and 0 for a model with no
     * companion. A pair is whole only when both files are on the
     * phone at their exact byte counts.
     */
    public final String companionUrl;
    public final String companionFileName;
    public final long companionBytes;
    /**
     * Plain-words senses line for a paired model, for example
     * "Sees photos, hears audio". Empty for a text-only model.
     */
    public final String senses;
    /** True when the pair's companion carries audio input. */
    public final boolean supportsAudio;
    /**
     * Id of the ProviderStore record serving this model, for a
     * remote entry. Empty for a local entry: the on-device engine
     * has no provider record.
     */
    public final String providerId;
    /**
     * The model id the remote provider knows this model by, for
     * a remote entry. Empty for a local entry.
     */
    public final String remoteModelId;
    /**
     * True when this entry is one of the user's own custom model
     * ids for its provider (ProviderStore custom models), whether
     * the provider's fetched list also carries the id or not.
     * False for every catalog and fetched entry.
     */
    public final boolean custom;
    /**
     * The user's stored reasoning flag for a custom model:
     * Boolean.TRUE when they marked it a reasoning model, null
     * when unknown or not marked. Null on every non-custom entry.
     */
    public final Boolean reasoning;
    /**
     * The reasoning flag the serving door itself reported for
     * this model in its /models answer (NG10), or null when
     * the door reported none. Filled by the remote fetch;
     * null on local and pool entries.
     */
    public final Boolean reportedReasoning;
    /**
     * The effort vocabulary the door reported for this model
     * (NG10), in the door's normalized order, or null when
     * the door reported none.
     */
    public final String[] reasoningEfforts;
    /**
     * The default effort the door reported for this model
     * (NG10), or null when it reported none or the default
     * was not one of the reported efforts.
     */
    public final String defaultReasoningEffort;

    ModelEntry(String id, String title, String blurb, String speedLine,
               String url, String fileName, long bytes, String sizeText,
               String fit, boolean recommended) {
        this(id, title, blurb, speedLine, url, fileName, bytes, sizeText,
            fit, recommended, "", 0, false, false, false, "");
    }

    ModelEntry(String id, String title, String blurb, String speedLine,
               String url, String fileName, long bytes, String sizeText,
               String fit, boolean recommended, String providerName,
               int contextTokens, boolean supportsThinking,
               boolean supportsTools, boolean supportsImages,
               String rateLine) {
        this(id, title, blurb, speedLine, url, fileName, bytes, sizeText,
            fit, recommended, providerName, contextTokens,
            supportsThinking, supportsTools, supportsImages, rateLine,
            "", "");
    }

    ModelEntry(String id, String title, String blurb, String speedLine,
               String url, String fileName, long bytes, String sizeText,
               String fit, boolean recommended, String providerName,
               int contextTokens, boolean supportsThinking,
               boolean supportsTools, boolean supportsImages,
               String rateLine, String providerId, String remoteModelId) {
        this(id, title, blurb, speedLine, url, fileName, bytes, sizeText,
            fit, recommended, providerName, contextTokens,
            supportsThinking, supportsTools, supportsImages, rateLine,
            providerId, remoteModelId, "", "", 0, "", false);
    }

    ModelEntry(String id, String title, String blurb, String speedLine,
               String url, String fileName, long bytes, String sizeText,
               String fit, boolean recommended, String providerName,
               int contextTokens, boolean supportsThinking,
               boolean supportsTools, boolean supportsImages,
               String rateLine, String providerId, String remoteModelId,
               String companionUrl, String companionFileName,
               long companionBytes, String senses, boolean supportsAudio) {
        this(id, title, blurb, speedLine, url, fileName, bytes, sizeText,
            fit, recommended, providerName, contextTokens,
            supportsThinking, supportsTools, supportsImages, rateLine,
            providerId, remoteModelId, companionUrl, companionFileName,
            companionBytes, senses, supportsAudio, false, null);
    }

    ModelEntry(String id, String title, String blurb, String speedLine,
               String url, String fileName, long bytes, String sizeText,
               String fit, boolean recommended, String providerName,
               int contextTokens, boolean supportsThinking,
               boolean supportsTools, boolean supportsImages,
               String rateLine, String providerId, String remoteModelId,
               String companionUrl, String companionFileName,
               long companionBytes, String senses, boolean supportsAudio,
               boolean custom, Boolean reasoning) {
        this.id = id;
        this.title = title;
        this.blurb = blurb;
        this.speedLine = speedLine;
        this.url = url;
        this.fileName = fileName;
        this.bytes = bytes;
        this.sizeText = sizeText;
        this.fit = fit;
        this.recommended = recommended;
        this.providerName = providerName == null ? "" : providerName;
        this.contextTokens = contextTokens;
        this.supportsThinking = supportsThinking;
        this.supportsTools = supportsTools;
        this.supportsImages = supportsImages;
        this.rateLine = rateLine == null ? "" : rateLine;
        this.providerId = providerId == null ? "" : providerId;
        this.remoteModelId = remoteModelId == null ? "" : remoteModelId;
        this.companionUrl = companionUrl == null ? "" : companionUrl;
        this.companionFileName = companionFileName == null
            ? "" : companionFileName;
        this.companionBytes = companionBytes;
        this.senses = senses == null ? "" : senses;
        this.supportsAudio = supportsAudio;
        this.custom = custom;
        this.reasoning = reasoning;
        this.reportedReasoning = null;
        this.reasoningEfforts = null;
        this.defaultReasoningEffort = null;
    }

    /**
     * A copy of an existing entry carrying the door-reported
     * NG10 reasoning facts (see withCustom for the sibling
     * pattern). Every other fact is carried over unchanged.
     */
    ModelEntry(ModelEntry src, Boolean reportedReasoning,
               String[] reasoningEfforts,
               String defaultReasoningEffort) {
        this.id = src.id;
        this.title = src.title;
        this.blurb = src.blurb;
        this.speedLine = src.speedLine;
        this.url = src.url;
        this.fileName = src.fileName;
        this.bytes = src.bytes;
        this.sizeText = src.sizeText;
        this.fit = src.fit;
        this.recommended = src.recommended;
        this.providerName = src.providerName;
        this.contextTokens = src.contextTokens;
        this.supportsThinking = src.supportsThinking;
        this.supportsTools = src.supportsTools;
        this.supportsImages = src.supportsImages;
        this.rateLine = src.rateLine;
        this.providerId = src.providerId;
        this.remoteModelId = src.remoteModelId;
        this.companionUrl = src.companionUrl;
        this.companionFileName = src.companionFileName;
        this.companionBytes = src.companionBytes;
        this.senses = src.senses;
        this.supportsAudio = src.supportsAudio;
        this.custom = src.custom;
        this.reasoning = src.reasoning;
        this.reportedReasoning = reportedReasoning;
        this.reasoningEfforts = reasoningEfforts;
        this.defaultReasoningEffort = defaultReasoningEffort;
    }

    /** A copy of this entry with the door-reported NG10
     *  reasoning facts attached. */
    public ModelEntry withReported(Boolean reportedReasoning,
                                   String[] reasoningEfforts,
                                   String defaultReasoningEffort) {
        return new ModelEntry(this, reportedReasoning,
            reasoningEfforts, defaultReasoningEffort);
    }

    /**
     * A copy of this entry marked as one of the user's custom
     * models, with its reasoning flag set to exactly the given
     * stored value (Boolean.TRUE or null). Every other fact is
     * carried over unchanged.
     */
    public ModelEntry withCustom(Boolean reasoning) {
        return new ModelEntry(
            id, title, blurb, speedLine, url, fileName, bytes, sizeText,
            fit, recommended, providerName, contextTokens,
            supportsThinking, supportsTools, supportsImages, rateLine,
            providerId, remoteModelId, companionUrl, companionFileName,
            companionBytes, senses, supportsAudio, true, reasoning);
    }

    /**
     * A copy of this entry with the custom mark cleared and the
     * reasoning flag dropped: the plain fetched or catalog entry
     * again, for when the user removes the custom model but the
     * provider's own list still carries the id.
     */
    public ModelEntry withoutCustom() {
        if (!custom && reasoning == null) return this;
        return new ModelEntry(
            id, title, blurb, speedLine, url, fileName, bytes, sizeText,
            fit, recommended, providerName, contextTokens,
            supportsThinking, supportsTools, supportsImages, rateLine,
            providerId, remoteModelId, companionUrl, companionFileName,
            companionBytes, senses, supportsAudio, false, null);
    }

    /** True when this entry names a companion file. */
    public boolean hasCompanion() {
        return !companionFileName.isEmpty();
    }

    /** The companion file size in the catalog's size text shape. */
    public String companionSizeText() {
        return formatBytes(companionBytes);
    }

    /** Size text in the same shape the catalog rows carry. */
    public static String formatBytes(long bytes) {
        if (bytes < 1_000_000_000L) {
            return Math.round(bytes / 1_000_000.0) + " MB";
        }
        return String.format(java.util.Locale.US, "%.2f",
            bytes / 1_000_000_000.0) + " GB";
    }

    /** True when a configured remote provider serves this model. */
    public boolean isRemote() {
        return !providerId.isEmpty();
    }

    /** Separator between the clean name and the run word in
     *  the pill label: David's example format (2026-12-27) is
     *  "Qwen3.5-Local" and "Qwen3.5-API". */
    private static final String PILL_SEPARATOR = "-";
    /** Pill run word for an on-device model. */
    private static final String PILL_LOCAL_WORD = "Local";
    /** Pill run word for a remote provider model. */
    private static final String PILL_API_WORD = "API";

    /**
     * The top bar pill label (David's order, 2026-12-27): the
     * clean model name and where the model runs, joined by a
     * hyphen, and nothing else: "Qwen3.5-Local" for an
     * on-device model, "Qwen3.5-API" for a remote one. The
     * quant and the size never appear on the pill; they stay
     * on the model's card in the picker the pill opens. This
     * is the one shared rule for every pill: the chat header
     * and the home header both render it, and no screen
     * composes its own variant.
     *
     * The clean name is the model's display name with its
     * trailing quant and size segments cut (see cleanName).
     * A local model's display name comes from the model
     * file's own identity: the download address's file name
     * for a catalog model (the on-disk name of a bundled
     * tier is generic, model-0.8b-q4_k_m.gguf, and names no
     * model), the file name itself for a model the user
     * imported, because the catalog titles are tier words,
     * not model names. A remote model's display name is its
     * title, which for a remote entry is the provider model
     * id itself. Local or API is decided by isRemote, the
     * same fact the pill has always used.
     */
    public String pillLabel() {
        if (isRemote()) {
            String name = title == null || title.isEmpty()
                ? remoteModelId : title;
            return cleanName(name) + PILL_SEPARATOR + PILL_API_WORD;
        }
        String ident = fileName == null ? "" : fileName;
        if (url != null && !url.isEmpty()) {
            int slash = url.lastIndexOf('/');
            if (slash >= 0 && slash + 1 < url.length()) {
                ident = url.substring(slash + 1);
            }
        }
        String name = cleanName(ident);
        if (name.isEmpty()) name = cleanName(title == null ? "" : title);
        return name + PILL_SEPARATOR + PILL_LOCAL_WORD;
    }

    /**
     * A model's clean display name: the raw name with its
     * ".gguf" ending and every trailing quant or size
     * "-segment" cut, so "Qwen3.5-0.8B-Q4_K_M" cleans to
     * "Qwen3.5" and "LFM3-Omni-2B" to "LFM3-Omni". Segments
     * are cut from the end only, repeatedly, while the last
     * segment has a quant shape (isQuantSegment) or a size
     * shape (isSizeSegment); the first segment that is
     * neither stops the cut, so a variant word in the name
     * is never eaten. A name that is nothing but quant and
     * size segments cleans to the raw name unchanged, so the
     * pill never reads as a bare run word.
     */
    static String cleanName(String raw) {
        String base = raw == null ? "" : raw.trim();
        if (base.toLowerCase(java.util.Locale.US).endsWith(".gguf")) {
            base = base.substring(0, base.length() - ".gguf".length());
        }
        String name = base;
        while (true) {
            int dash = name.lastIndexOf('-');
            if (dash <= 0 || dash + 1 >= name.length()) break;
            String seg = name.substring(dash + 1);
            if (!isQuantSegment(seg) && !isSizeSegment(seg)) break;
            name = name.substring(0, dash);
        }
        return name.isEmpty() ? base : name;
    }

    /** Whether a name segment has the shape of a model size:
     *  a number, whole or decimal, ending in B or M (0.8B,
     *  2B, 35B, 270M), with an optional leading A for a
     *  mixture-of-experts active size (A3B). */
    private static boolean isSizeSegment(String seg) {
        String s = seg.toUpperCase(java.util.Locale.US);
        if (s.startsWith("A") && s.length() > 2) {
            s = s.substring(1);
        }
        if (s.length() < 2) return false;
        char unit = s.charAt(s.length() - 1);
        if (unit != 'B' && unit != 'M') return false;
        String num = s.substring(0, s.length() - 1);
        boolean digit = false;
        boolean dot = false;
        for (int i = 0; i < num.length(); i++) {
            char c = num.charAt(i);
            if (Character.isDigit(c)) {
                digit = true;
            } else if (c == '.' && !dot) {
                dot = true;
            } else {
                return false;
            }
        }
        return digit;
    }

    /** Whether a file name's final segment has the shape of a
     *  GGUF quant name: Q or IQ followed by a digit (Q4_K_M,
     *  Q8_0, IQ4_XS), or one of the full-precision names. */
    private static boolean isQuantSegment(String seg) {
        String s = seg.toUpperCase(java.util.Locale.US);
        if (s.equals("F16") || s.equals("F32") || s.equals("BF16")) {
            return true;
        }
        if (s.startsWith("IQ")) {
            return s.length() > 2 && Character.isDigit(s.charAt(2));
        }
        return s.length() > 1 && s.charAt(0) == 'Q'
            && Character.isDigit(s.charAt(1));
    }

    /**
     * A local reply's stamp: the model file's own name and
     * quant, then " \u00B7 Local" (the per-reply stamp keeps
     * the quant; only the top bar pill is the clean form).
     */
    private String localStampLine() {
        String ident = fileName == null ? "" : fileName;
        if (url != null && !url.isEmpty()) {
            int slash = url.lastIndexOf('/');
            if (slash >= 0 && slash + 1 < url.length()) {
                ident = url.substring(slash + 1);
            }
        }
        String base = ident;
        if (base.toLowerCase(java.util.Locale.US).endsWith(".gguf")) {
            base = base.substring(0, base.length() - ".gguf".length());
        }
        String name = base;
        String quant = "";
        int dash = base.lastIndexOf('-');
        if (dash > 0 && dash + 1 < base.length()) {
            String seg = base.substring(dash + 1);
            if (isQuantSegment(seg)) {
                quant = seg.toUpperCase(java.util.Locale.US);
                name = base.substring(0, dash);
            }
        }
        if (name.isEmpty()) name = title == null ? "" : title;
        StringBuilder sb = new StringBuilder(name);
        if (!quant.isEmpty()) sb.append(' ').append(quant);
        sb.append(" \u00B7 Local");
        return sb.toString();
    }

    /**
     * The per-reply stamp line naming this entry as the model
     * that produced a reply (ServedStamp is the binding that
     * captures it at generation time). A remote entry reads
     * "name, provider", the same name the model pill shows,
     * with the serving provider beside it. A local entry reads
     * its pill label, which names the actual model from its
     * file identity plus where it ran: the tier title alone
     * ("Lightweight") is a shelf nickname, not a model name,
     * and is never a stamp.
     */
    public String stampLine() {
        if (isRemote()) {
            String name = title == null || title.isEmpty()
                ? remoteModelId : title;
            if (name == null) name = "";
            if (providerName == null || providerName.isEmpty()) {
                return name;
            }
            return name + " \u00B7 " + providerName;
        }
        return localStampLine();
    }

    /** Context label in the reference shape, for example "4K ctx". */
    public String contextLabel() {
        if (contextTokens <= 0) return "";
        if (contextTokens >= 1024 && contextTokens % 1024 == 0) {
            return (contextTokens / 1024) + "K ctx";
        }
        return contextTokens + " ctx";
    }

    /** True when any capability chip should render for this model. */
    public boolean hasCapabilities() {
        return supportsThinking || supportsTools || supportsImages;
    }

    /** True when a real provider rate line exists for this model. */
    public boolean hasRateLine() {
        return !rateLine.isEmpty();
    }
}

package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.net.URL;
import java.util.List;
import java.util.Locale;

/**
 * Lane D's catalog presentation helpers for the model picker,
 * the chat meta row, and the Local models Explore tab: provider
 * key resolution, token and price formatting, capability chips
 * in the picker's own chip style, catalog hit rows, the
 * tap-to-select provider mapping, the meta-row cost estimate
 * suffix, and the read-only Free shelf. All new catalog logic
 * lives here so ModelPickerSheet stays its current size; this
 * class only reads Catalog, ProviderStore, and ProviderPresets
 * and never invents a fact: a value the catalog does not know
 * renders as nothing, never as a placeholder.
 */
public final class CatalogRows {
    private CatalogRows() {}

    /** Catalog hits shown in the picker search section. */
    public static final int SEARCH_SECTION_LIMIT = 20;
    /** Minimum search length before the catalog section appears. */
    public static final int SEARCH_MIN_CHARS = 2;

    // Chip and tile sizes, matching ModelPickerSheet's own.
    private static final int CHIP_GLYPH = 14;
    private static final int CHIP_GAP = 12;
    private static final int ROW_GAP = 4;
    private static final int TILE_RADIUS = 8;
    private static final int PROVIDER_TILE = 26;

    private static final String SEPARATOR = " \u00B7 ";

    /**
     * The known free shelf doors, as {provider key, model id}
     * pairs read back through Catalog.lookup for the Explore
     * tab's Free shelf. An entry the catalog does not carry is
     * skipped, never rendered from this list alone.
     */
    public static final String[][] FREE_SHELF = {
        {"kilo", "kilo-auto/free"},
        {"openrouter", "openrouter/free"},
        {"openrouter", "nvidia/nemotron-3-ultra-550b-a55b:free"},
        {"openrouter", "nvidia/nemotron-3.5-super-vl:free"},
        {"openrouter", "z-ai/glm-5.3"},
    };

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    // ----------------------------------------------------------
    // Provider keys and fact lookup
    // ----------------------------------------------------------

    /**
     * The catalog provider key for a configured provider: its
     * preset id when it has one, else its provider record id.
     * This matches how ProviderStore records carry presetId and
     * how ProviderPresets identifies a preset.
     */
    public static String providerKey(ProviderStore.Record rec) {
        if (rec == null) return "";
        if (rec.presetId != null && !rec.presetId.isEmpty()) {
            return rec.presetId;
        }
        return rec.id == null ? "" : rec.id;
    }

    /** The catalog provider key behind a remote entry, resolved
     *  through its provider record; the record id when the
     *  record itself is gone. */
    public static String providerKeyForEntry(Context ctx, ModelEntry e) {
        if (e == null) return "";
        ProviderStore.Record rec = ProviderStore.get(ctx, e.providerId);
        if (rec != null) return providerKey(rec);
        return e.providerId == null ? "" : e.providerId;
    }

    /** The catalog facts for a remote entry, or null when the
     *  catalog does not carry the model. Never throws. */
    public static Catalog.Facts factsFor(Context ctx, ModelEntry e) {
        if (e == null || !e.isRemote()) return null;
        try {
            return Catalog.lookup(providerKeyForEntry(ctx, e),
                e.remoteModelId);
        } catch (Throwable t) {
            diag("catalog rows: lookup failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /** The catalog facts for one provider key and model id, or
     *  null when the catalog does not carry it. Never throws. */
    public static Catalog.Facts factsFor(String providerKey,
                                           String modelId) {
        try {
            return Catalog.lookup(providerKey, modelId);
        } catch (Throwable t) {
            diag("catalog rows: lookup failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }

    /**
     * The Thinking-only filter's verdict for one entry. Local
     * on-device rows always pass: the local models do think and
     * the app filters their think blocks. A provider row fails
     * only when the catalog carries it and says reasoning is
     * false; a row with no catalog entry passes, because unknown
     * is not a no.
     */
    public static boolean passesThinking(Context ctx, ModelEntry e) {
        if (e == null || !e.isRemote()) return true;
        Catalog.Facts facts = factsFor(ctx, e);
        return facts == null || facts.reasoning;
    }

    // ----------------------------------------------------------
    // Formatting
    // ----------------------------------------------------------

    /**
     * Token counts in the reference's short shape: 256000 reads
     * "256K", 32768 reads "32K", 1048576 reads "1M". Decimal
     * steps win when the count divides by them exactly, binary
     * steps next, and anything else rounds to the nearest K.
     * Zero or negative counts are unknown and read "".
     */
    public static String formatTokens(long tokens) {
        if (tokens <= 0) return "";
        if (tokens >= 1_000_000L) {
            if (tokens % 1_000_000L == 0) {
                return (tokens / 1_000_000L) + "M";
            }
            if (tokens % 1_048_576L == 0) {
                return (tokens / 1_048_576L) + "M";
            }
            return trimDecimal(tokens / 1_000_000.0) + "M";
        }
        if (tokens % 1000L == 0) return (tokens / 1000L) + "K";
        if (tokens % 1024L == 0) return (tokens / 1024L) + "K";
        return ((tokens + 500L) / 1000L) + "K";
    }

    private static String trimDecimal(double v) {
        String s = String.format(Locale.US, "%.1f", v);
        return s.endsWith(".0") ? s.substring(0, s.length() - 2) : s;
    }

    /**
     * The facts line for a picker row, in the reference shape:
     * "256K window \u00B7 32K max reply". A side the catalog
     * does not know is omitted; both unknown reads "".
     */
    public static String factsLine(Catalog.Facts facts) {
        if (facts == null) return "";
        StringBuilder sb = new StringBuilder();
        String window = formatTokens(facts.window);
        if (!window.isEmpty()) sb.append(window).append(" window");
        String max = formatTokens(facts.maxOutput);
        if (!max.isEmpty()) {
            if (sb.length() > 0) sb.append(SEPARATOR);
            sb.append(max).append(" max reply");
        }
        return sb.toString();
    }

    /**
     * The price part of a catalog line: "$1.40 / $4.40 per 1M",
     * or "Free" when both prices are 0. Null when either price
     * is unknown, so the caller omits the price part entirely
     * instead of printing a guess.
     */
    public static String priceLabel(Catalog.Facts facts) {
        if (facts == null) return null;
        if (facts.inputPrice == null || facts.outputPrice == null) {
            return null;
        }
        double in = facts.inputPrice.doubleValue();
        double out = facts.outputPrice.doubleValue();
        if (in == 0.0 && out == 0.0) return "Free";
        return String.format(Locale.US, "$%.2f / $%.2f per 1M", in, out);
    }

    /** A catalog hit's subline: "<providerName> \u00B7 <window>
     *  window \u00B7 <price or Free>", each part present only
     *  when the catalog knows it. */
    public static String hitSubline(Catalog.Hit hit) {
        if (hit == null) return "";
        StringBuilder sb = new StringBuilder();
        if (hit.providerName != null && !hit.providerName.isEmpty()) {
            sb.append(hit.providerName);
        }
        if (hit.facts != null) {
            String window = formatTokens(hit.facts.window);
            if (!window.isEmpty()) {
                if (sb.length() > 0) sb.append(SEPARATOR);
                sb.append(window).append(" window");
            }
            String price = priceLabel(hit.facts);
            if (price != null) {
                if (sb.length() > 0) sb.append(SEPARATOR);
                sb.append(price);
            }
        }
        return sb.toString();
    }

    // ----------------------------------------------------------
    // Chips, in the picker's existing chip style
    // ----------------------------------------------------------

    /**
     * The capability chips line for catalog facts: one chip per
     * flag that is true, with the picker's own icons, labels,
     * and sizes. Null when no flag is true, so a row with no
     * known capability renders no chips line at all.
     */
    public static View chipsRow(Activity act, Catalog.Facts facts) {
        if (facts == null) return null;
        if (!facts.reasoning && !facts.toolCall && !facts.vision) {
            return null;
        }
        LinearLayout chips = new LinearLayout(act);
        chips.setOrientation(LinearLayout.HORIZONTAL);
        chips.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, ROW_GAP);
        chips.setLayoutParams(lp);
        boolean first = true;
        if (facts.reasoning) {
            chips.addView(chip(act, R.drawable.ic_brain, "Thinking",
                "Thinking: Listed in the catalog", !first));
            first = false;
        }
        if (facts.toolCall) {
            chips.addView(chip(act, R.drawable.ic_sliders, "Tools",
                "Tools: Listed in the catalog", !first));
            first = false;
        }
        if (facts.vision) {
            chips.addView(chip(act, R.drawable.ic_image, "Images",
                "Images: Listed in the catalog", !first));
        }
        return chips;
    }

    private static View chip(Activity act, int iconRes, String label,
                             String description, boolean withGap) {
        LinearLayout chip = new LinearLayout(act);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setContentDescription(description);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        if (withGap) lp.leftMargin = UiTheme.dp(act, CHIP_GAP);
        chip.setLayoutParams(lp);
        chip.addView(UiTheme.iconView(act, iconRes, CHIP_GLYPH,
            UiTheme.COLOR_MUTED));
        TextView text = UiTheme.text(act, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        text.setText(label);
        LinearLayout.LayoutParams tLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tLp.leftMargin = UiTheme.dp(act, ROW_GAP);
        text.setLayoutParams(tLp);
        chip.addView(text);
        return chip;
    }

    // ----------------------------------------------------------
    // Catalog hit rows and the tap-to-select mapping
    // ----------------------------------------------------------

    /**
     * One catalog search hit as a picker-style card row: model
     * name title, provider / window / price subline, capability
     * chips, and a provider initial tile, matching modelRow's
     * card shape. The caller owns the tap.
     */
    public static View hitRow(Activity act, Catalog.Hit hit,
                              View.OnClickListener onTap) {
        LinearLayout card = new LinearLayout(act);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.ROW_PAD_V);
        card.setPadding(hp, vp, hp, vp);
        card.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardLp.topMargin = UiTheme.dp(act, ROW_GAP);
        cardLp.bottomMargin = UiTheme.dp(act, ROW_GAP);
        card.setLayoutParams(cardLp);
        card.addView(providerTile(act, hit.providerName));

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams colLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        colLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        col.setLayoutParams(colLp);
        TextView title = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(hit.modelName == null || hit.modelName.isEmpty()
            ? hit.modelId : hit.modelName);
        col.addView(title);
        String sub = hitSubline(hit);
        if (!sub.isEmpty()) {
            TextView subView = UiTheme.text(act, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            subView.setText(sub);
            col.addView(subView);
        }
        View chips = chipsRow(act, hit.facts);
        if (chips != null) col.addView(chips);
        card.addView(col);
        if (onTap != null) card.setOnClickListener(onTap);
        return card;
    }

    /** The small provider tile: rounded square, provider initial. */
    private static View providerTile(Activity act, String providerName) {
        LinearLayout tile = new LinearLayout(act);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            TILE_RADIUS));
        int tileSize = UiTheme.dp(act, PROVIDER_TILE);
        tile.setLayoutParams(
            new LinearLayout.LayoutParams(tileSize, tileSize));
        TextView letter = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, true);
        letter.setText(providerName == null || providerName.isEmpty()
            ? "?" : providerName.substring(0, 1).toUpperCase());
        tile.addView(letter);
        return tile;
    }

    /**
     * The configured provider a catalog hit selects through, or
     * null when none is configured. First pass: a record whose
     * catalog provider key (preset id, else record id) equals
     * the hit's catalog provider id. Second pass: a record whose
     * base URL host equals the host of that catalog provider's
     * preset base URL or alt base URL, for records added by hand
     * against the same door.
     */
    public static ProviderStore.Record matchProvider(
            List<ProviderStore.Record> configured, Catalog.Hit hit) {
        if (configured == null || hit == null
                || hit.providerId == null || hit.providerId.isEmpty()) {
            return null;
        }
        for (ProviderStore.Record rec : configured) {
            if (hit.providerId.equals(providerKey(rec))) return rec;
        }
        ProviderPresets.Preset preset =
            ProviderPresets.byId(hit.providerId);
        if (preset != null) {
            String presetHost = hostOf(preset.baseUrl);
            String altHost = hostOf(preset.altBaseUrl);
            for (ProviderStore.Record rec : configured) {
                String host = hostOf(rec.baseUrl);
                if (host.isEmpty()) continue;
                if (host.equals(presetHost) || host.equals(altHost)) {
                    return rec;
                }
            }
        }
        return null;
    }

    private static String hostOf(String baseUrl) {
        if (baseUrl == null || baseUrl.isEmpty()) return "";
        try {
            String h = new URL(baseUrl).getHost();
            return h == null ? "" : h;
        } catch (Exception ignored) {
            return "";
        }
    }

    // ----------------------------------------------------------
    // Meta-row cost estimate
    // ----------------------------------------------------------

    /**
     * The meta-row cost suffix for one finished provider turn:
     * " \u00B7 est. $0.0045" at four decimals, or "" when any
     * part of the chain is missing. The estimate is asked only
     * when the stream reported both token counts; it renders
     * only when Catalog.estimate returns a value at or above 0
     * and the value itself is above 0, so free models and
     * unpriced models show nothing. The word "est." is part of
     * the suffix: this is a list-price estimate, never a bill.
     */
    public static String estimateSuffix(String providerKey,
                                        String modelId,
                                        long inTok, long outTok) {
        if (providerKey == null || providerKey.isEmpty()
                || modelId == null || modelId.isEmpty()) {
            return "";
        }
        if (inTok < 0 || outTok < 0) return "";
        double est;
        try {
            est = Catalog.estimate(providerKey, modelId, inTok, outTok);
        } catch (Throwable t) {
            diag("catalog rows: estimate failed ("
                + t.getClass().getSimpleName() + ")");
            return "";
        }
        if (est < 0 || est == 0.0) return "";
        return SEPARATOR + "est. $"
            + String.format(Locale.US, "%.4f", est);
    }

    // ----------------------------------------------------------
    // Free shelf (Local models screen, Explore tab)
    // ----------------------------------------------------------

    /**
     * The read-only Free shelf section for the Explore tab: a
     * heading and one plain row per FREE_SHELF entry the catalog
     * actually carries, each with its window and a Free label.
     * Entries the catalog does not know are skipped, and the
     * whole section is null when none are known, so the shelf
     * never shows a model the catalog cannot back.
     */
    public static View freeShelfSection(Activity act) {
        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        int shown = 0;
        for (String[] pair : FREE_SHELF) {
            Catalog.Facts facts = factsFor(pair[0], pair[1]);
            if (facts == null) continue;
            if (shown == 0) {
                TextView heading = UiTheme.text(act, UiTheme.TEXT_TITLE,
                    UiTheme.COLOR_TEXT, true);
                heading.setText("Free shelf");
                heading.setPadding(0, UiTheme.dp(act, 16), 0, 0);
                col.addView(heading);
                TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                sub.setText("Free models from the catalog, on the "
                    + "free doors. Add the provider in Providers "
                    + "to use one.");
                col.addView(sub);
            }
            shown++;
            col.addView(shelfRow(act, pair[0], pair[1], facts));
        }
        if (shown == 0) {
            diag("catalog rows: free shelf empty, no known entries");
            return null;
        }
        diag("catalog rows: free shelf rows=" + shown);
        return col;
    }

    private static View shelfRow(Activity act, String providerKey,
                                 String modelId, Catalog.Facts facts) {
        LinearLayout card = new LinearLayout(act);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setGravity(Gravity.CENTER_VERTICAL);
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.ROW_PAD_V);
        card.setPadding(hp, vp, hp, vp);
        card.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_CARD));
        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        cardLp.topMargin = UiTheme.dp(act, ROW_GAP);
        cardLp.bottomMargin = UiTheme.dp(act, ROW_GAP);
        card.setLayoutParams(cardLp);

        String providerName = providerKey;
        ProviderPresets.Preset preset = ProviderPresets.byId(providerKey);
        if (preset != null && preset.name != null
                && !preset.name.isEmpty()) {
            providerName = preset.name;
        }
        card.addView(providerTile(act, providerName));

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams colLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        colLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        col.setLayoutParams(colLp);
        TextView title = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        title.setText(modelId);
        col.addView(title);
        StringBuilder sb = new StringBuilder(providerName);
        String window = formatTokens(facts.window);
        if (!window.isEmpty()) {
            sb.append(SEPARATOR).append(window).append(" window");
        }
        String price = priceLabel(facts);
        if (price != null) sb.append(SEPARATOR).append(price);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(sb.toString());
        col.addView(sub);
        View chips = chipsRow(act, facts);
        if (chips != null) col.addView(chips);
        card.addView(col);
        return card;
    }
}

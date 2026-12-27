package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import java.util.Locale;

/**
 * The Providers list screen: title and subtitle, the Global proxy
 * and Select providers link row, the Add provider button opening
 * the Add provider sheet, the provider search field, the Show
 * disabled chip and Search all models link, the helper text, and
 * the built-in Alpha83 card backed by its real serving record
 * (U7, through HarnessStore), plus a Your providers section
 * listing the other saved records from ProviderStore; tapping
 * one opens the edit form. The built-in card's counts come
 * from the core card decision over the live serving pool,
 * switch and chip states from ProviderSettings. Proxy support, bulk selection,
 * and cross provider model search are not built yet, so those
 * links open slot pages that say so plainly; local model
 * downloads live on their own screen and are not provider rows.
 * All colors and sizes come from UiTheme.
 */
public class ProvidersActivity extends Activity {

    private static final int TRANSPARENT = 0x00000000;
    private static final int TILE_RADIUS = 12;

    private LinearLayout harnessCard;
    private TextView harnessStatusView;
    private android.widget.Switch harnessToggle;
    private LinearLayout yourBox;
    private TextView showDisabledChip;
    private String query = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("providers list opened");
        // U7: the built-in card is backed by a real serving
        // record. Ensure it on open so the card, the active
        // selection, and the serving path all name the same
        // provider from the first paint.
        HarnessStore.ensureServingRecord(this);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(topBar());
        root.addView(withGap(linkRow()));
        Button add = UiTheme.primaryButton(this, "+ Add provider");
        add.setOnClickListener(v -> AddProviderSheet.show(this,
            this::rebuildYourProviders));
        root.addView(withGap(add));
        root.addView(withGap(searchField()));
        root.addView(withGap(filterRow()));

        TextView helper = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        helper.setText("Disabled providers stay searchable. Existing "
            + "chats keep their model.");
        helper.setLineSpacing(0, 1.3f);
        root.addView(withGap(helper));

        harnessCard = harnessCard();
        root.addView(withGap(harnessCard));

        TextView yourHeader = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        yourHeader.setText("Your providers");
        root.addView(withGap(yourHeader));
        yourBox = new LinearLayout(this);
        yourBox.setOrientation(LinearLayout.VERTICAL);
        root.addView(yourBox);
        rebuildYourProviders();
        applyFilters();

        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshHarnessCard();
        rebuildYourProviders();
    }

    // The saved providers, read live from ProviderStore. Each row
    // shows the name, the host only, an Active badge when it is
    // the active provider, and its key state; a tap opens the
    // edit form and the list rebuilds when the form finishes.
    private void rebuildYourProviders() {
        if (yourBox == null) return;
        yourBox.removeAllViews();
        String q = query.trim().toLowerCase(Locale.US);
        String activeId = ProviderStore.activeId(this);
        int shown = 0;
        for (final ProviderStore.Record rec : ProviderStore.list(this)) {
            // The built-in serving record has its own card
            // above (U7); it is not also a Your providers row.
            if (HarnessStore.isHarness(rec)) continue;
            if (!q.isEmpty()
                    && !rec.name.toLowerCase(Locale.US).contains(q)
                    && !ProviderForm.hostOnly(rec.baseUrl)
                        .toLowerCase(Locale.US).contains(q)) {
                continue;
            }
            if (!rec.enabled && !ProviderSettings.showDisabled(this)) {
                continue;
            }
            yourBox.addView(yourProviderCard(rec,
                rec.id != null && rec.id.equals(activeId)));
            shown++;
        }
        if (shown == 0) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            empty.setText(q.isEmpty()
                ? "No providers added yet. Use Add provider to "
                    + "connect one."
                : "No saved providers match your search.");
            empty.setLineSpacing(0, 1.3f);
            yourBox.addView(empty);
        }
    }

    private LinearLayout yourProviderCard(
            final ProviderStore.Record rec, boolean active) {
        LinearLayout card = UiTheme.rowCard(this);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.setMargins(0, 0, 0, UiTheme.dp(this, UiTheme.GAP));
        card.setLayoutParams(clp);

        LinearLayout nameRow = new LinearLayout(this);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        nameRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(rec.name);
        nameRow.addView(name);
        if (active) {
            TextView badge = UiTheme.badge(this, "Active");
            LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            blp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
            badge.setLayoutParams(blp);
            nameRow.addView(badge);
        }
        // When the router has moved the conversation to a door
        // that is not the active provider, that door's row says
        // so with a Serving now badge in the same style.
        String servingId = RouterSettings.servingId(this);
        if (!active && servingId != null && !servingId.isEmpty()
                && rec.id != null && rec.id.equals(servingId)) {
            TextView serving = UiTheme.badge(this, "Serving now");
            LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            slp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
            serving.setLayoutParams(slp);
            nameRow.addView(serving);
        }
        card.addView(nameRow);

        TextView host = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        host.setText(ProviderForm.hostOnly(rec.baseUrl));
        card.addView(host);

        TextView keyState = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        keyState.setText(rec.hasKey ? "Key saved" : "No key");
        card.addView(keyState);

        card.setOnClickListener(v -> AddProviderSheet.showEdit(this,
            rec, this::rebuildYourProviders));
        return card;
    }

    // Header: drawn back arrow, title, and the subtitle under it.
    private LinearLayout topBar() {
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.TOP);
        BackArrowView back = new BackArrowView(this);
        int backSize = UiTheme.dp(this, UiTheme.ICON_BTN);
        back.setLayoutParams(new LinearLayout.LayoutParams(
            backSize, backSize));
        back.setOnClickListener(v -> finish());
        top.addView(back);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView title = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Providers");
        col.addView(title);
        TextView subtitle = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subtitle.setText("Connect models and choose what powers "
            + "your chats");
        col.addView(subtitle);
        top.addView(col);
        return top;
    }

    // First row under the header: two slot links for controls
    // that are not built yet.
    private LinearLayout linkRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView proxy = link("Global proxy");
        proxy.setOnClickListener(v -> SlotActivity.open(this,
            "Global proxy", "Not built yet",
            "Proxy support is not built yet. Provider connections "
                + "go direct today; a single proxy for every "
                + "connection arrives in a later phase."));
        row.addView(proxy, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView select = link("Select providers");
        select.setOnClickListener(v -> SlotActivity.open(this,
            "Select providers", "Not built yet",
            "Bulk actions on the provider list are not built yet. "
                + "Providers are added and edited one at a time "
                + "today; multi select arrives in a later phase."));
        row.addView(select);
        return row;
    }

    private TextView link(String label) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_BADGE_TEXT, false);
        t.setText(label);
        int v = UiTheme.dp(this, UiTheme.ROW_PAD_V);
        t.setPadding(0, v, 0, v);
        return t;
    }

    private LinearLayout searchField() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        row.setPadding(h, v, h, v);
        EditText input = new EditText(this);
        input.setBackgroundColor(TRANSPARENT);
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint("Search providers or models");
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setPadding(0, 0, 0, 0);
        input.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        input.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                query = s == null ? "" : s.toString();
                applyFilters();
            }
        });
        row.addView(input);
        return row;
    }

    // Show disabled chip (state is a named setting) and the Search
    // all models slot link (cross provider search is not built).
    private LinearLayout filterRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        showDisabledChip = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_TEXT, false);
        showDisabledChip.setText("Show disabled");
        showDisabledChip.setGravity(Gravity.CENTER);
        int h = UiTheme.dp(this, 14);
        int v = UiTheme.dp(this, 8);
        showDisabledChip.setPadding(h, v, h, v);
        showDisabledChip.setOnClickListener(x -> {
            boolean on = !ProviderSettings.showDisabled(this);
            ProviderSettings.setShowDisabled(this, on);
            Core.nativeDiag("providers: show disabled set to " + on);
            styleChip();
            applyFilters();
        });
        row.addView(showDisabledChip);
        styleChip();

        TextView all = link("Search all models");
        LinearLayout.LayoutParams alp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        alp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        all.setLayoutParams(alp);
        all.setOnClickListener(x -> SlotActivity.open(this,
            "Search all models", "Not built yet",
            "Searching every model across providers is not built "
                + "yet. Today each provider is tested on its own "
                + "form, which lists the models it offers."));
        row.addView(all);
        return row;
    }

    private void styleChip() {
        if (showDisabledChip == null) return;
        boolean on = ProviderSettings.showDisabled(this);
        showDisabledChip.setBackground(on
            ? UiTheme.pill(this, UiTheme.COLOR_ACCENT)
            : UiTheme.roundedEdge(this, UiTheme.COLOR_SURFACE,
                UiTheme.COLOR_EDGE, 999, false));
        showDisabledChip.setTextColor(on
            ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_TEXT);
    }

    private void applyFilters() {
        if (harnessCard == null) return;
        boolean matches = query.trim().isEmpty()
            || ProviderCatalog.HARNESS_NAME.toLowerCase(Locale.US)
                .contains(query.trim().toLowerCase(Locale.US));
        boolean visible = matches
            && (ProviderSettings.harnessEnabled(this)
                || ProviderSettings.showDisabled(this));
        harnessCard.setVisibility(visible ? View.VISIBLE : View.GONE);
        rebuildYourProviders();
    }

    // Recompute the built-in card status line from the core
    // card decision over the live serving pool (U7). Falls
    // back to the pool size itself when the core gives no
    // answer, never to a stored count.
    private void refreshHarnessCard() {
        if (harnessStatusView == null) return;
        ProviderStore.Record rec = HarnessStore.servingRecord(this);
        boolean active = rec != null
            && rec.id != null
            && rec.id.equals(ProviderStore.activeId(this));
        String line = "";
        try {
            String json = HarnessStore.cardJson(this, active);
            if (!json.isEmpty()) {
                line = new org.json.JSONObject(json)
                    .optString("statusLine", "");
            }
        } catch (Exception e) {
            Core.nativeDiag("providers: harness card status "
                + "parse failed (" + e.getClass().getSimpleName()
                + ")");
        }
        if (line.isEmpty()) {
            int total = HarnessStore.poolIds(this).size();
            int enabled = ProviderSettings.harnessEnabled(this)
                ? total : 0;
            line = ProviderCatalog.harnessStatus(enabled, total,
                active);
        }
        harnessStatusView.setText(line);
    }

    // The built-in provider card: identity row with overflow, then
    // the Enabled switch and Manage models footer. The card is
    // the serving record's row (U7): tapping its name area
    // selects that record as the active provider, its counts
    // and status line come from the core card decision over
    // the live pool, and its overflow and Manage models open
    // the serving record's real edit form.
    private LinearLayout harnessCard() {
        LinearLayout card = UiTheme.rowCard(this);

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout tile = new LinearLayout(this);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_TILE_BG, TILE_RADIUS));
        int tileSize = UiTheme.dp(this, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        tile.addView(UiTheme.iconView(this, R.drawable.ic_chip,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_ON_ACCENT));
        row.addView(tile);

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        col.setContentDescription("Select "
            + ProviderCatalog.HARNESS_NAME);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(ProviderCatalog.HARNESS_NAME);
        col.addView(name);
        harnessStatusView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        col.addView(harnessStatusView);
        refreshHarnessCard();
        col.setOnClickListener(v -> {
            HarnessStore.selectServing(this);
            Core.nativeDiag("providers: harness card selected "
                + "the serving provider");
            refreshHarnessCard();
            rebuildYourProviders();
        });
        row.addView(col);

        LinearLayout overflow = new LinearLayout(this);
        overflow.setGravity(Gravity.CENTER);
        int box = UiTheme.dp(this, UiTheme.ICON_BTN);
        overflow.setLayoutParams(new LinearLayout.LayoutParams(box, box));
        overflow.setContentDescription("Actions for "
            + ProviderCatalog.HARNESS_NAME);
        overflow.addView(UiTheme.iconView(this, R.drawable.ic_dots_v,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        overflow.setOnClickListener(v -> {
            ProviderStore.Record rec =
                HarnessStore.ensureServingRecord(this);
            if (rec != null) {
                AddProviderSheet.showEdit(this, rec,
                    this::rebuildYourProviders);
            }
        });
        row.addView(overflow);
        card.addView(row);

        LinearLayout footer = new LinearLayout(this);
        footer.setOrientation(LinearLayout.HORIZONTAL);
        footer.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams flp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        flp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        footer.setLayoutParams(flp);

        Switch toggle = new Switch(this);
        harnessToggle = toggle;
        toggle.setText("Enabled");
        toggle.setTextColor(UiTheme.COLOR_TEXT);
        toggle.setTextSize(UiTheme.TEXT_SMALL);
        toggle.setContentDescription("Enable "
            + ProviderCatalog.HARNESS_NAME);
        toggle.setChecked(ProviderSettings.harnessEnabled(this));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            ProviderSettings.setHarnessEnabled(this, on);
            Core.nativeDiag("providers: harness enabled set to " + on);
            // The toggle governs the serving record too (U7):
            // its enabled flag follows, and switching it off
            // while it is the active provider clears the
            // active selection so nothing points at a provider
            // that will not serve.
            ProviderStore.Record rec =
                HarnessStore.ensureServingRecord(this);
            if (rec != null) {
                rec.enabled = on;
                ProviderStore.save(this, rec);
                if (!on && rec.id != null
                        && rec.id.equals(ProviderStore.activeId(this))) {
                    ProviderStore.clearActive(this);
                }
            }
            refreshHarnessCard();
            applyFilters();
        });
        footer.addView(toggle, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        TextView manage = link("Manage models");
        manage.setOnClickListener(v -> {
            ProviderStore.Record rec =
                HarnessStore.ensureServingRecord(this);
            if (rec != null) {
                AddProviderSheet.showEdit(this, rec,
                    this::rebuildYourProviders);
            }
        });
        footer.addView(manage);
        card.addView(footer);

        TextView phase = UiTheme.badge(this, "Phase 1 providers");
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        plp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        phase.setLayoutParams(plp);
        card.addView(phase);
        return card;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(this, UiTheme.GAP), 0, 0);
        v.setLayoutParams(lp);
        return v;
    }
}

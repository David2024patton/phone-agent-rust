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
 * one card per provider from ProviderCatalog (today the built-in
 * Harness card). Provider counts come from the catalog, switch and
 * chip states from ProviderSettings. Connecting providers is
 * Phase 1, so the links and card actions open labeled slot pages
 * naming that phase; local model downloads live on their own
 * screen and are not provider rows. All colors and sizes come
 * from UiTheme.
 */
public class ProvidersActivity extends Activity {

    private static final int TRANSPARENT = 0x00000000;
    private static final int TILE_RADIUS = 12;

    private LinearLayout harnessCard;
    private TextView showDisabledChip;
    private String query = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        Core.nativeDiag("providers list opened");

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
        add.setOnClickListener(v -> AddProviderSheet.show(this));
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
        applyFilters();

        setContentView(scroll);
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

    // First row under the header: two Phase 1 slot links.
    private LinearLayout linkRow() {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView proxy = link("Global proxy");
        proxy.setOnClickListener(v -> SlotActivity.open(this,
            "Global proxy", "Phase 1",
            "One proxy for every provider connection arrives with "
                + "the provider system in Phase 1."));
        row.addView(proxy, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        TextView select = link("Select providers");
        select.setOnClickListener(v -> SlotActivity.open(this,
            "Select providers", "Phase 1",
            "Multi select for the provider list arrives with the "
                + "provider system in Phase 1."));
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
    // all models Phase 1 slot link.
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
            "Search all models", "Phase 1",
            "Searching every model across providers arrives with "
                + "the provider system in Phase 1."));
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
    }

    // The built-in provider card: identity row with overflow, then
    // the Enabled switch and Manage models footer. Counts and the
    // status line come from ProviderCatalog data.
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
        TextView status = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        status.setText(ProviderCatalog.harnessStatus());
        col.addView(status);
        row.addView(col);

        LinearLayout overflow = new LinearLayout(this);
        overflow.setGravity(Gravity.CENTER);
        int box = UiTheme.dp(this, UiTheme.ICON_BTN);
        overflow.setLayoutParams(new LinearLayout.LayoutParams(box, box));
        overflow.setContentDescription("Actions for "
            + ProviderCatalog.HARNESS_NAME);
        overflow.addView(UiTheme.iconView(this, R.drawable.ic_dots_v,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        overflow.setOnClickListener(v -> SlotActivity.open(this,
            ProviderCatalog.HARNESS_NAME, "Phase 1",
            "Provider actions arrive with the provider system in "
                + "Phase 1."));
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
        toggle.setText("Enabled");
        toggle.setTextColor(UiTheme.COLOR_TEXT);
        toggle.setTextSize(UiTheme.TEXT_SMALL);
        toggle.setContentDescription("Enable "
            + ProviderCatalog.HARNESS_NAME);
        toggle.setChecked(ProviderSettings.harnessEnabled(this));
        toggle.setOnCheckedChangeListener((btn, on) -> {
            ProviderSettings.setHarnessEnabled(this, on);
            Core.nativeDiag("providers: harness enabled set to " + on);
            applyFilters();
        });
        footer.addView(toggle, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        TextView manage = link("Manage models");
        manage.setOnClickListener(v -> SlotActivity.open(this,
            "Manage models", "Phase 1",
            "Choosing which of a provider's models are on arrives "
                + "with the provider system in Phase 1."));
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

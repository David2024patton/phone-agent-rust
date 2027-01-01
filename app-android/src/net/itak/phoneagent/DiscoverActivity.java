package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.content.Intent;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;

/**
 * The Discover surface (0.36.150): connectors and
 * skills in the reference's shape, generated from the
 * app's real registries by DiscoverCatalog over
 * DiscoverState's reads. Three tabs:
 *
 * - Discover: the category scroll. Each category
 *   heading opens the full alphabetical list page
 *   (DiscoverListActivity), as does the closing All
 *   heading.
 * - Connectors: the plain title and subtitle, then
 *   Installed (N) with overflow menus, then All (N)
 *   with plus buttons on the unconnected rows.
 * - Skills: the same page shape for skills, plus the
 *   create door at the top right (create with the
 *   assistant, create manually), both routing to the
 *   creation roads that already exist.
 *
 * Doors in, until the nav rebuild carries this
 * surface: the chat details sheet and the Providers
 * screen (recorded in DRIFT-0.36.150.md).
 *
 * State is re-read on every resume, so a sign-in or
 * install finished on a routed screen shows its new
 * state when the user comes back. The marketplace
 * listings load once per opening (and after an
 * install or remove), on a worker thread.
 */
public class DiscoverActivity extends Activity {

    private static final int TAB_DISCOVER = 0;
    private static final int TAB_CONNECTORS = 1;
    private static final int TAB_SKILLS = 2;

    private int tab = TAB_DISCOVER;
    private String query = "";
    private boolean searchOpen;

    private DiscoverState.ForgeRoutes routes;
    private DiscoverCatalog.Catalog catalog;
    private DiscoverSkillStore.MarketplaceRead marketplace;
    private boolean marketplaceLoading;

    private LinearLayout tabRow;
    private EditText searchField;
    private LinearLayout content;

    private final Runnable refresh = this::reload;

    /** Store actions change what the marketplace read
     *  would say (a listing's installed flag, a removed
     *  skill), so they drop the cached read and let the
     *  reload fetch it again. */
    private final Runnable refreshSkills = () -> {
        marketplace = null;
        reload();
    };

    private final DiscoverRows.Listener rowListener =
        new DiscoverRows.Listener() {
            @Override public void onRowTap(DiscoverCatalog.Entry e) {
                if (e.kind == DiscoverCatalog.KIND_LISTING) {
                    DiscoverActions.openListingDetail(
                        DiscoverActivity.this, e, refreshSkills);
                } else {
                    DiscoverActions.onRowTap(
                        DiscoverActivity.this, e, routes, refresh);
                }
            }
            @Override public void onPlus(DiscoverCatalog.Entry e) {
                DiscoverActions.onPlus(DiscoverActivity.this, e, routes,
                    e.kind == DiscoverCatalog.KIND_LISTING
                        ? refreshSkills : refresh);
            }
            @Override public void onOverflow(DiscoverCatalog.Entry e) {
                if (e.kind == DiscoverCatalog.KIND_SKILL) {
                    DiscoverActions.onSkillOverflow(
                        DiscoverActivity.this, e, refreshSkills);
                } else {
                    DiscoverActions.onConnectorOverflow(
                        DiscoverActivity.this, e, routes, refresh);
                }
            }
        };

    /** Open the surface, optionally on a named tab
     *  ("connectors" or "skills"; anything else is the
     *  Discover tab). */
    public static void open(Activity act, String tabName) {
        Intent i = new Intent(act, DiscoverActivity.class);
        if (tabName != null) i.putExtra("tab", tabName);
        act.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        try { Core.nativePulse("discover_opened"); }
        catch (Throwable ignored) { }
        routes = DiscoverState.forgeRoutes();
        String t = getIntent() == null
            ? null : getIntent().getStringExtra("tab");
        if ("connectors".equals(t)) tab = TAB_CONNECTORS;
        else if ("skills".equals(t)) tab = TAB_SKILLS;

        // The chrome shape the app's full screens use:
        // a ScrollView root holding one padded column.
        // (A weighted ScrollView inside a LinearLayout
        // root let the header bar swallow the screen on
        // the proof emulator; the column-in-scroll shape
        // every other screen uses does not.)
        ScrollView scrollRoot = new ScrollView(this);
        scrollRoot.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scrollRoot.addView(root);

        root.addView(headerRow());

        tabRow = new LinearLayout(this);
        tabRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        tabRow.setLayoutParams(tlp);
        root.addView(tabRow);

        searchField = new EditText(this);
        searchField.setHint(DiscoverConfig.SEARCH_HINT);
        searchField.setSingleLine(true);
        searchField.setTextColor(UiTheme.COLOR_TEXT);
        searchField.setHintTextColor(UiTheme.COLOR_MUTED);
        searchField.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int hp = UiTheme.dp(this, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(this, 8);
        searchField.setPadding(hp, vp, hp, vp);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        searchField.setLayoutParams(slp);
        searchField.setVisibility(View.GONE);
        searchField.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(
                    CharSequence s, int a, int b, int c) { }
            @Override public void onTextChanged(
                    CharSequence s, int a, int b, int c) { }
            @Override public void afterTextChanged(Editable s) {
                query = s == null ? "" : s.toString();
                render();
            }
        });
        root.addView(searchField);

        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        content.setLayoutParams(clp);
        root.addView(content);

        setContentView(scrollRoot);
        renderTabs();
    }

    @Override
    protected void onResume() {
        super.onResume();
        reload();
    }

    /** The header: the shared back bar and title, with
     *  the search door at the right. */
    private LinearLayout headerRow() {
        LinearLayout bar = BackBar.build(this,
            DiscoverConfig.SURFACE_TITLE, UiTheme.COLOR_TEXT);
        View spacer = new View(this);
        spacer.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        bar.addView(spacer);
        LinearLayout search = new LinearLayout(this);
        search.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(this, UiTheme.MENU_BTN);
        search.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        search.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        search.setContentDescription("Search");
        search.addView(UiTheme.iconView(this, R.drawable.ic_search,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        search.setOnClickListener(v -> toggleSearch());
        bar.addView(search);
        return bar;
    }

    private void toggleSearch() {
        searchOpen = !searchOpen;
        searchField.setVisibility(searchOpen ? View.VISIBLE : View.GONE);
        if (searchOpen) {
            searchField.requestFocus();
        } else {
            searchField.setText("");
            query = "";
            render();
        }
    }

    private void renderTabs() {
        tabRow.removeAllViews();
        String[] labels = {DiscoverConfig.TAB_DISCOVER,
            DiscoverConfig.TAB_CONNECTORS, DiscoverConfig.TAB_SKILLS};
        for (int i = 0; i < labels.length; i++) {
            final int which = i;
            TextView b = UiTheme.segButton(this, labels[i], tab == i);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) lp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
            b.setLayoutParams(lp);
            b.setOnClickListener(v -> {
                tab = which;
                renderTabs();
                render();
                if (tab == TAB_SKILLS) loadMarketplace();
            });
            tabRow.addView(b);
        }
    }

    /** Re-read every store, then render. The reads are
     *  local and JNI; they still run off the main
     *  thread so a cold core never stalls the surface. */
    private void reload() {
        new Thread(() -> {
            final DiscoverCatalog.Inputs inputs =
                DiscoverState.readInputs(this);
            runOnUiThread(() -> {
                if (marketplace != null) {
                    inputs.listings.addAll(marketplace.listings);
                }
                catalog = DiscoverCatalog.build(inputs);
                render();
                if (tab == TAB_SKILLS) loadMarketplace();
            });
        }).start();
    }

    /** The marketplace read, once per opening and
     *  after store actions (the refresh runnable the
     *  store calls is reload, which re-reads it when
     *  the flag below is reset by an install). */
    private void loadMarketplace() {
        if (marketplaceLoading) return;
        if (marketplace != null && catalog != null) return;
        marketplaceLoading = true;
        render();
        new Thread(() -> {
            final DiscoverSkillStore.MarketplaceRead read =
                DiscoverSkillStore.readMarketplace(this);
            runOnUiThread(() -> {
                marketplaceLoading = false;
                marketplace = read;
                reload();
            });
        }).start();
    }

    // ---- Rendering ----

    private void render() {
        if (content == null) return;
        content.removeAllViews();
        if (catalog == null) {
            content.addView(noteLine(DiscoverConfig.LOADING));
            return;
        }
        switch (tab) {
            case TAB_CONNECTORS: renderConnectors(); break;
            case TAB_SKILLS: renderSkills(); break;
            default: renderDiscover(); break;
        }
    }

    private void addRow(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        if (content.getChildCount() > 0) {
            lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        }
        v.setLayoutParams(lp);
        content.addView(v);
    }

    private TextView noteLine(String text) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        t.setText(text);
        t.setLineSpacing(0, 1.3f);
        return t;
    }

    private TextView pageTitle(String text) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        t.setText(text);
        return t;
    }

    private void renderDiscover() {
        boolean searching = query != null && !query.trim().isEmpty();
        if (searching) {
            List<DiscoverCatalog.Entry> hits =
                DiscoverCatalog.filter(catalog.connectorsAll, query);
            if (hits.isEmpty()) {
                addRow(noteLine(DiscoverConfig.NO_MATCHES));
            }
            for (DiscoverCatalog.Entry e : hits) {
                addRow(DiscoverRows.row(this, e, routes, false, rowListener));
            }
            return;
        }
        for (final DiscoverCatalog.CategoryBlock block : catalog.categories) {
            addRow(DiscoverRows.categoryHeading(this, block.label,
                v -> DiscoverListActivity.open(
                    this, block.id, block.label)));
            List<DiscoverCatalog.Entry> entries =
                DiscoverCatalog.filter(block.entries, query);
            for (DiscoverCatalog.Entry e : entries) {
                addRow(DiscoverRows.row(this, e, routes, false, rowListener));
            }
        }
        addRow(DiscoverRows.categoryHeading(this, DiscoverConfig.ALL_TITLE,
            v -> DiscoverListActivity.open(this, null,
                DiscoverConfig.ALL_TITLE)));
    }

    private void renderConnectors() {
        addRow(pageTitle(DiscoverConfig.CONNECTORS_TITLE));
        addRow(noteLine(DiscoverConfig.CONNECTORS_SUBTITLE));
        addRow(DiscoverRows.sectionHeading(this,
            DiscoverConfig.INSTALLED_HEADING + " ("
                + catalog.connectorsInstalled.size() + ")"));
        List<DiscoverCatalog.Entry> installed =
            DiscoverCatalog.filter(catalog.connectorsInstalled, query);
        if (installed.isEmpty()) {
            addRow(noteLine(DiscoverConfig.NO_MATCHES));
        }
        for (DiscoverCatalog.Entry e : installed) {
            addRow(DiscoverRows.row(this, e, routes, true, rowListener));
        }
        addRow(DiscoverRows.sectionHeading(this,
            DiscoverConfig.ALL_HEADING + " ("
                + catalog.connectorsAll.size() + ")"));
        List<DiscoverCatalog.Entry> all =
            DiscoverCatalog.filter(catalog.connectorsAll, query);
        if (all.isEmpty()) {
            addRow(noteLine(DiscoverConfig.NO_MATCHES));
        }
        for (DiscoverCatalog.Entry e : all) {
            addRow(DiscoverRows.row(this, e, routes, false, rowListener));
        }
    }

    private void renderSkills() {
        // Title row with the create door at its right.
        LinearLayout titleRow = new LinearLayout(this);
        titleRow.setOrientation(LinearLayout.HORIZONTAL);
        titleRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = pageTitle(DiscoverConfig.SKILLS_TITLE);
        title.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        titleRow.addView(title);
        LinearLayout create = new LinearLayout(this);
        create.setGravity(Gravity.CENTER);
        int s = UiTheme.dp(this, UiTheme.MENU_BTN);
        create.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        create.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        create.setContentDescription("Create a skill");
        create.addView(UiTheme.iconView(this, R.drawable.ic_plus,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        create.setOnClickListener(v -> showCreateMenu());
        titleRow.addView(create);
        addRow(titleRow);

        addRow(noteLine(DiscoverConfig.SKILLS_SUBTITLE));
        addRow(DiscoverRows.sectionHeading(this,
            DiscoverConfig.INSTALLED_HEADING + " ("
                + catalog.skillsInstalled.size() + ")"));
        List<DiscoverCatalog.Entry> installed =
            DiscoverCatalog.filter(catalog.skillsInstalled, query);
        if (installed.isEmpty()) {
            addRow(noteLine(DiscoverConfig.NO_MATCHES));
        }
        for (DiscoverCatalog.Entry e : installed) {
            addRow(DiscoverRows.row(this, e, routes, true, rowListener));
        }
        addRow(DiscoverRows.sectionHeading(this,
            DiscoverConfig.ALL_HEADING + " ("
                + catalog.skillsAll.size() + ")"));
        if (marketplace == null) {
            addRow(noteLine(marketplaceLoading
                ? DiscoverConfig.LOADING
                : DiscoverConfig.SKILLS_CATALOG_FAILED));
        } else if (!marketplace.configured) {
            addRow(noteLine(DiscoverConfig.SKILLS_NO_CATALOG));
        } else if (marketplace.failed) {
            addRow(noteLine(DiscoverConfig.SKILLS_CATALOG_FAILED));
        } else {
            List<DiscoverCatalog.Entry> all =
                DiscoverCatalog.filter(catalog.skillsAll, query);
            if (all.isEmpty()) {
                addRow(noteLine(DiscoverConfig.NO_MATCHES));
            }
            for (DiscoverCatalog.Entry e : all) {
                addRow(DiscoverRows.row(this, e, routes, false, rowListener));
            }
        }
    }

    /** The create door's two-row menu: create with the
     *  assistant, or create manually. Each row carries
     *  its one-line sub, in the reference's shape. */
    private void showCreateMenu() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(this, UiTheme.PAD_CARD);
        box.setPadding(pad, pad, pad, pad);
        final Dialog[] sheet = new Dialog[1];
        box.addView(createMenuRow(
            DiscoverConfig.CREATE_WITH_ASSISTANT,
            DiscoverConfig.CREATE_WITH_ASSISTANT_SUB,
            v -> {
                if (sheet[0] != null) sheet[0].dismiss();
                DiscoverActions.createSkillWithAssistant(this);
            }));
        box.addView(createMenuRow(
            DiscoverConfig.CREATE_MANUALLY,
            DiscoverConfig.CREATE_MANUALLY_SUB,
            v -> {
                if (sheet[0] != null) sheet[0].dismiss();
                DiscoverActions.createSkillManually(this);
            }));
        sheet[0] = SheetUi.bottomSheet(this, box);
        sheet[0].show();
    }

    private LinearLayout createMenuRow(String label, String sub,
                                       View.OnClickListener onClick) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        int vp = UiTheme.dp(this, UiTheme.ROW_PAD_V);
        row.setPadding(0, vp, 0, vp);
        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(label);
        row.addView(name);
        TextView subView = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subView.setText(sub);
        row.addView(subView);
        row.setOnClickListener(onClick);
        return row;
    }
}

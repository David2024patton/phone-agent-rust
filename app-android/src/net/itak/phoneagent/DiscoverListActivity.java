package net.itak.phoneagent;

import android.app.Activity;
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
 * The Discover surface's full list page (0.36.150):
 * one category's entries, or every connector, in
 * alphabetical order. The shape is the reference's
 * All page: a back arrow and the category or All as
 * the title, the search door at the top right, and
 * the same rows the Discover tab shows, with the
 * same plus and state behavior (DiscoverActions).
 * Opened from the Discover tab's category headings.
 */
public class DiscoverListActivity extends Activity {

    public static final String EXTRA_CATEGORY = "category";
    public static final String EXTRA_TITLE = "title";

    private String categoryId = "";
    private String title = "";
    private String query = "";
    private boolean searchOpen;

    private DiscoverState.ForgeRoutes routes;
    private DiscoverCatalog.Catalog catalog;

    private EditText searchField;
    private LinearLayout content;

    private final Runnable refresh = this::reload;

    private final DiscoverRows.Listener rowListener =
        new DiscoverRows.Listener() {
            @Override public void onRowTap(DiscoverCatalog.Entry e) {
                DiscoverActions.onRowTap(
                    DiscoverListActivity.this, e, routes, refresh);
            }
            @Override public void onPlus(DiscoverCatalog.Entry e) {
                DiscoverActions.onPlus(
                    DiscoverListActivity.this, e, routes, refresh);
            }
            @Override public void onOverflow(DiscoverCatalog.Entry e) {
                DiscoverActions.onConnectorOverflow(
                    DiscoverListActivity.this, e, routes, refresh);
            }
        };

    /** Open the list page. A null category id is the
     *  All page. */
    public static void open(Activity act, String categoryId, String title) {
        Intent i = new Intent(act, DiscoverListActivity.class);
        if (categoryId != null) i.putExtra(EXTRA_CATEGORY, categoryId);
        i.putExtra(EXTRA_TITLE, title == null ? "" : title);
        act.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        routes = DiscoverState.forgeRoutes();
        Intent intent = getIntent();
        categoryId = intent == null
            ? "" : intent.getStringExtra(EXTRA_CATEGORY);
        if (categoryId == null) categoryId = "";
        title = intent == null ? "" : intent.getStringExtra(EXTRA_TITLE);
        if (title == null || title.isEmpty()) {
            title = DiscoverConfig.ALL_TITLE;
        }

        // ScrollView root holding one padded column,
        // the chrome shape the app's full screens use.
        ScrollView scrollRoot = new ScrollView(this);
        scrollRoot.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scrollRoot.addView(root);

        LinearLayout bar = BackBar.build(this, title, UiTheme.COLOR_TEXT);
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
        root.addView(bar);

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
    }

    @Override
    protected void onResume() {
        super.onResume();
        reload();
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

    private void reload() {
        new Thread(() -> {
            final DiscoverCatalog.Catalog built =
                DiscoverCatalog.build(DiscoverState.readInputs(this));
            runOnUiThread(() -> {
                catalog = built;
                render();
            });
        }).start();
    }

    private void render() {
        if (content == null) return;
        content.removeAllViews();
        if (catalog == null) {
            TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            t.setText(DiscoverConfig.LOADING);
            content.addView(t);
            return;
        }
        List<DiscoverCatalog.Entry> base;
        if (categoryId.isEmpty()) {
            base = catalog.connectorsAll;
        } else {
            base = new java.util.ArrayList<>();
            for (DiscoverCatalog.CategoryBlock block : catalog.categories) {
                if (categoryId.equals(block.id)) {
                    base = block.entries;
                    break;
                }
            }
        }
        List<DiscoverCatalog.Entry> rows = DiscoverCatalog.alphabetical(
            DiscoverCatalog.filter(base, query));
        if (rows.isEmpty()) {
            TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            t.setText(DiscoverConfig.NO_MATCHES);
            content.addView(t);
            return;
        }
        for (DiscoverCatalog.Entry e : rows) {
            LinearLayout row =
                DiscoverRows.row(this, e, routes, false, rowListener);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            if (content.getChildCount() > 0) {
                lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
            }
            row.setLayoutParams(lp);
            content.addView(row);
        }
    }
}

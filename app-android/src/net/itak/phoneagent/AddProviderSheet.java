package net.itak.phoneagent;

import android.app.Activity;
import android.app.Dialog;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;
import java.util.Locale;

/**
 * The Add provider bottom sheet, step 1 of 3 only: a picker over
 * the provider catalog. Chrome comes from SheetUi (scrim tap to
 * close, drag handle, surface), this file adds the Close button,
 * the title block, the catalog search field, and the rows. Rows
 * are data from ProviderCatalog, in three blocks: featured,
 * Popular, and All providers. Picking a row is the only action
 * step 1 offers: it opens the labeled slot page naming the phase
 * that brings the real connection flow. No key field, URL field,
 * or Save, Connect, Continue, or Next button exists here, because
 * step 1 of the reference has none.
 */
public final class AddProviderSheet {
    private AddProviderSheet() {}

    private static final int TRANSPARENT = 0x00000000;
    private static final int TILE_RADIUS = 12;
    private static final int SEARCH_GLYPH = 20;
    private static final int LIST_H = 420;
    private static final int STEP_GAP = 8;

    private static final class State {
        Activity act;
        Dialog dialog;
        LinearLayout listBox;
        String query = "";
    }

    public static void show(final Activity act) {
        final State st = new State();
        st.act = act;

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, 0, pad, pad);

        root.addView(headerRow(st));
        TextView subtitle = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        subtitle.setText("Pick a service or connect your own endpoint");
        root.addView(subtitle);
        root.addView(searchRow(st), gapTop(act));

        st.listBox = new LinearLayout(act);
        st.listBox.setOrientation(LinearLayout.VERTICAL);
        ScrollView scroll = new ScrollView(act);
        scroll.addView(st.listBox);
        LinearLayout.LayoutParams scrollLp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                UiTheme.dp(act, LIST_H));
        scrollLp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        root.addView(scroll, scrollLp);

        st.dialog = SheetUi.bottomSheet(act, root);
        rebuild(st);
    }

    private static LinearLayout.LayoutParams gapTop(Activity act) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, UiTheme.GAP);
        return lp;
    }

    // Title, step indicator on the same line, Close at the right.
    private static View headerRow(final State st) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);

        TextView title = UiTheme.text(act, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText("Add provider");
        row.addView(title);

        TextView step = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        step.setText("1 of 3");
        LinearLayout.LayoutParams stepLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        stepLp.leftMargin = UiTheme.dp(act, STEP_GAP);
        step.setLayoutParams(stepLp);
        row.addView(step);

        View spacer = new View(act);
        row.addView(spacer, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        LinearLayout closeBox = new LinearLayout(act);
        closeBox.setGravity(Gravity.CENTER);
        int btn = UiTheme.dp(act, UiTheme.ICON_BTN);
        closeBox.setLayoutParams(new LinearLayout.LayoutParams(btn, btn));
        closeBox.setContentDescription("Close");
        closeBox.addView(UiTheme.iconView(act, R.drawable.ic_close,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        closeBox.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
        });
        row.addView(closeBox);
        return row;
    }

    // Search field with a leading icon. The hint count is the live
    // catalog size from ProviderCatalog, never a literal.
    private static View searchRow(final State st) {
        Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(UiTheme.roundedEdge(act, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_INPUT, false));
        int h = UiTheme.dp(act, UiTheme.PAD_CARD);
        int v = UiTheme.dp(act, UiTheme.GAP);
        row.setPadding(h, v, h, v);

        row.addView(UiTheme.iconView(act, R.drawable.ic_search,
            SEARCH_GLYPH, UiTheme.COLOR_MUTED));

        EditText input = new EditText(act);
        input.setBackgroundColor(TRANSPARENT);
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint("Search " + ProviderCatalog.totalCount()
            + " providers");
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setPadding(0, 0, 0, 0);
        LinearLayout.LayoutParams inLp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        inLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        input.setLayoutParams(inLp);
        input.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s,
                    int a, int b, int c) {}
            @Override public void afterTextChanged(Editable s) {
                st.query = s == null ? "" : s.toString();
                rebuild(st);
            }
        });
        row.addView(input);
        return row;
    }

    private static void rebuild(State st) {
        st.listBox.removeAllViews();
        String q = st.query.trim().toLowerCase(Locale.US);
        if (!q.isEmpty()) {
            for (ProviderCatalog.Entry e : ProviderCatalog.allEntries()) {
                if (e.name.toLowerCase(Locale.US).contains(q)) {
                    st.listBox.addView(catalogRow(st, e));
                }
            }
            return;
        }
        for (ProviderCatalog.Entry e : ProviderCatalog.featured()) {
            st.listBox.addView(catalogRow(st, e));
        }
        st.listBox.addView(sectionHeader(st.act, "Popular"));
        for (ProviderCatalog.Entry e : ProviderCatalog.popular()) {
            st.listBox.addView(catalogRow(st, e));
        }
        st.listBox.addView(sectionHeader(st.act, "All providers"));
        for (ProviderCatalog.Entry e : ProviderCatalog.allProviders()) {
            st.listBox.addView(catalogRow(st, e));
        }
    }

    private static TextView sectionHeader(Activity act, String label) {
        TextView header = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_BADGE_TEXT, true);
        header.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, UiTheme.dp(act, UiTheme.GAP + 6),
            0, UiTheme.dp(act, UiTheme.GAP));
        header.setLayoutParams(lp);
        return header;
    }

    private static View catalogRow(final State st,
                                   final ProviderCatalog.Entry e) {
        final Activity act = st.act;
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int hp = UiTheme.dp(act, UiTheme.PAD_CARD);
        int vp = UiTheme.dp(act, UiTheme.ROW_PAD_V);
        row.setPadding(hp, vp, hp, vp);

        LinearLayout tile = new LinearLayout(act);
        tile.setGravity(Gravity.CENTER);
        tile.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            TILE_RADIUS));
        int tileSize = UiTheme.dp(act, UiTheme.ICON_TILE);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            tileSize, tileSize);
        tlp.setMargins(0, 0, UiTheme.dp(act, UiTheme.GAP), 0);
        tile.setLayoutParams(tlp);
        if (e.kind == ProviderCatalog.KIND_CUSTOM) {
            // Custom endpoint carries an icon tile, not a letter.
            tile.addView(UiTheme.iconView(act, R.drawable.ic_globe,
                UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
        } else {
            TextView letter = UiTheme.text(act, UiTheme.TEXT_GLYPH,
                UiTheme.COLOR_TEXT, true);
            letter.setText(e.initials);
            tile.addView(letter);
        }
        row.addView(tile);

        LinearLayout col = new LinearLayout(act);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        LinearLayout nameRow = new LinearLayout(act);
        nameRow.setOrientation(LinearLayout.HORIZONTAL);
        nameRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        name.setText(e.name);
        nameRow.addView(name);
        if (e.isNew) {
            TextView badge = UiTheme.badge(act, "New");
            LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            blp.leftMargin = UiTheme.dp(act, STEP_GAP);
            badge.setLayoutParams(blp);
            nameRow.addView(badge);
        }
        col.addView(nameRow);
        TextView sub = UiTheme.text(act, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        sub.setText(e.subline());
        col.addView(sub);
        row.addView(col);

        row.setOnClickListener(v -> {
            if (st.dialog != null) st.dialog.dismiss();
            if (e.kind == ProviderCatalog.KIND_CUSTOM) {
                SlotActivity.open(act, "Custom endpoint", "Phase 14",
                    "Point AlphaAide at your own server: the endpoint, "
                        + "host, and port are named settings, never "
                        + "wired in. The server door arrives in "
                        + "Phase 14.");
            } else {
                SlotActivity.open(act, e.name, "Phase 1",
                    "Connecting " + e.name + " arrives with the "
                        + "provider system in Phase 1. This sheet is "
                        + "step 1, the picker; key entry is a later "
                        + "step and is not built yet.");
            }
        });
        return row;
    }
}
